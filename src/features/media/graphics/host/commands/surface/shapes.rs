use super::*;

impl GraphicsHost {
    pub(super) fn surface_shapes_command(
        &self,
        function: &str,
        arguments: &[HostValue],
    ) -> Result<Option<HostValue>, String> {
        match function {
            "desenhar_linhas" => {
                let [HostValue::Array(lines)] = arguments else {
                    return Err("as linhas devem formar uma matriz".into());
                };
                if lines.len() > 16_384 {
                    return Err("limite de linhas atingido".into());
                }
                let mut segments = Vec::with_capacity(lines.len());
                for line in lines {
                    let HostValue::Array(values) = line else {
                        return Err("cada linha deve conter quatro coordenadas".into());
                    };
                    if !matches!(values.len(), 4 | 5) {
                        return Err(
                            "cada linha deve conter quatro coordenadas e uma cor opcional".into(),
                        );
                    }
                    let mut coordinates = [0.0; 4];
                    for (index, coordinate) in coordinates.iter_mut().enumerate() {
                        *coordinate = real_argument(values, index)?;
                        if !coordinate.is_finite() || coordinate.abs() > 1e12 {
                            return Err("coordenada de linha inválida".into());
                        }
                    }
                    let color = if values.len() == 5 {
                        let color = integer_argument(values, 4)?;
                        if !(0..=0xffffff).contains(&color) {
                            return Err("cor de linha inválida".into());
                        }
                        Some(color)
                    } else {
                        None
                    };
                    segments.push((coordinates, color));
                }
                self.with_draw_context(|context, state| {
                    let mut previous = None;
                    for ([x1, y1, x2, y2], color) in segments {
                        if previous != Some(color) {
                            if previous.is_some() {
                                context.stroke().map_err(|error| error.to_string())?;
                            }
                            if let Some(color) = color {
                                let (r, g, b, a) = rgba(color, state.opacity as f64 / 255.0);
                                context.set_source_rgba(r, g, b, a);
                            } else {
                                set_graphics_source(
                                    context,
                                    state,
                                    (0.0, 0.0, f64::from(state.width), f64::from(state.height)),
                                )?;
                            }
                            previous = Some(color);
                        }
                        context.move_to(x1, y1);
                        context.line_to(x2, y2);
                    }
                    context.stroke().map_err(|error| error.to_string())
                })?;
                Ok(Some(HostValue::Null))
            }
            "desenhar_ponto" => {
                let x = real_argument(arguments, 0)?;
                let y = real_argument(arguments, 1)?;
                self.with_draw_context(|context, state| {
                    set_graphics_source(context, state, (x, y, 1.0, 1.0))?;
                    context.rectangle(x, y, 1.0, 1.0);
                    context.fill().map_err(|error| error.to_string())
                })?;
                Ok(Some(HostValue::Null))
            }
            "desenhar_linha" => {
                let x1 = real_argument(arguments, 0)?;
                let y1 = real_argument(arguments, 1)?;
                let x2 = real_argument(arguments, 2)?;
                let y2 = real_argument(arguments, 3)?;
                self.with_draw_context(|context, state| {
                    let bounds = bounds_from_points(&[(x1, y1), (x2, y2)]);
                    draw_rotated_shape(
                        context,
                        state,
                        bounds,
                        ((x1 + x2) / 2.0, (y1 + y2) / 2.0),
                        || {
                            context.move_to(x1, y1);
                            context.line_to(x2, y2);
                            context.stroke().map_err(|error| error.to_string())
                        },
                    )
                })?;
                Ok(Some(HostValue::Null))
            }
            "desenhar_retangulo" => {
                let x = real_argument(arguments, 0)?;
                let y = real_argument(arguments, 1)?;
                let width = real_argument(arguments, 2)?;
                let height = real_argument(arguments, 3)?;
                let rounded = logical_argument(arguments, 4)?;
                let filled = logical_argument(arguments, 5)?;
                self.with_draw_context(|context, state| {
                    draw_rotated_shape(
                        context,
                        state,
                        (x, y, width, height),
                        (x + width / 2.0, y + height / 2.0),
                        || {
                            if rounded {
                                rounded_rectangle(context, x, y, width, height, 8.0);
                            } else {
                                context.rectangle(x, y, width, height);
                            }
                            if filled {
                                context.fill().map_err(|error| error.to_string())
                            } else {
                                context.stroke().map_err(|error| error.to_string())
                            }
                        },
                    )
                })?;
                Ok(Some(HostValue::Null))
            }
            "desenhar_elipse" => {
                let x = real_argument(arguments, 0)?;
                let y = real_argument(arguments, 1)?;
                let width = real_argument(arguments, 2)?;
                let height = real_argument(arguments, 3)?;
                let filled = logical_argument(arguments, 4)?;
                self.with_draw_context(|context, state| {
                    draw_rotated_shape(
                        context,
                        state,
                        (x, y, width, height),
                        (x + width / 2.0, y + height / 2.0),
                        || draw_ellipse(context, x, y, width, height, filled),
                    )
                })?;
                Ok(Some(HostValue::Null))
            }
            "desenhar_poligono" => {
                let points = point_array_argument(arguments, 0)?;
                let filled = logical_argument(arguments, 1)?;
                if points.len() < 2 {
                    return Err("um polígono precisa de pelo menos dois pontos".to_owned());
                }
                self.with_draw_context(|context, state| {
                    let bounds = bounds_from_points(&points);
                    draw_rotated_shape(
                        context,
                        state,
                        bounds,
                        (bounds.0 + bounds.2 / 2.0, bounds.1 + bounds.3 / 2.0),
                        || draw_polygon(context, &points, filled),
                    )
                })?;
                Ok(Some(HostValue::Null))
            }
            _ => Ok(None),
        }
    }
}

fn draw_rotated_shape(
    context: &gtk::cairo::Context,
    state: &GraphicsState,
    bounds: (f64, f64, f64, f64),
    center: (f64, f64),
    draw: impl FnOnce() -> Result<(), String>,
) -> Result<(), String> {
    set_graphics_source(context, state, bounds)?;
    rotate_about(context, state.rotation, center.0, center.1)?;
    let result = draw();
    context.restore().map_err(|error| error.to_string())?;
    result
}
