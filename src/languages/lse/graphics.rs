use std::collections::{HashMap, HashSet};

use potoo_lse_interpreter::{GraphicType, GraphicValue, GraphicsArgument, GraphicsResult};

mod geometry;
use geometry::{Form, Point, Viewport};

// Handles and geometry are local to a single execution.
const MAX_OBJECTS: usize = 65_536;
const MAX_MOTIFS: usize = 4_096;
const MAX_SEGMENTS: usize = 4_096;
const MAX_PAGE_SEGMENTS: usize = 16_384;

enum Object {
    Form(Form),
    Page(Page),
}

#[derive(Default)]
struct Page {
    form: Form,
    colors: Vec<i64>,
    viewport: Viewport,
}

#[derive(Default)]
pub(super) struct Graphics {
    objects: Vec<Object>,
    motifs: HashMap<String, GraphicValue>,
    margins: HashMap<u8, Viewport>,
    devices: HashMap<u8, Frame>,
    switched_off: HashSet<u8>,
    retained_segments: usize,
    trace_color: i64,
}

impl Graphics {
    fn allocate(&mut self, object: Object, kind: GraphicType) -> Result<GraphicValue, String> {
        if self.objects.len() >= MAX_OBJECTS {
            return Err("LSE: limite de objetos gráficos atingido.".into());
        }
        let count = match &object {
            Object::Form(form) => form.segments.len(),
            Object::Page(page) => page.form.segments.len(),
        };
        if self.retained_segments.saturating_add(count) > 262_144 {
            return Err("LSE: limite de memória gráfica atingido.".into());
        }
        self.retained_segments += count;
        self.objects.push(object);
        Ok(GraphicValue::new(self.objects.len() as u64, kind))
    }

    pub(super) fn declare(
        &mut self,
        _name: &str,
        kind: GraphicType,
    ) -> Result<GraphicValue, String> {
        let object = match kind {
            GraphicType::Form => Object::Form(Form::default()),
            GraphicType::Page => Object::Page(Page::default()),
        };
        self.allocate(object, kind)
    }

    fn index(&self, value: &GraphicValue, kind: GraphicType) -> Result<usize, String> {
        let index = value
            .handle
            .and_then(|n| n.checked_sub(1))
            .and_then(|n| usize::try_from(n).ok());
        if value.kind == kind
            && index.is_some_and(|i| {
                matches!(
                    (self.objects.get(i), kind),
                    (Some(Object::Form(_)), GraphicType::Form)
                        | (Some(Object::Page(_)), GraphicType::Page)
                )
            })
        {
            Ok(index.unwrap())
        } else {
            Err("LSE: objeto gráfico inválido.".into())
        }
    }

    fn form(&self, value: &GraphicValue) -> Result<&Form, String> {
        let index = self.index(value, GraphicType::Form)?;
        let Object::Form(form) = &self.objects[index] else {
            unreachable!()
        };
        Ok(form)
    }

    fn page(&self, value: &GraphicValue) -> Result<&Page, String> {
        let index = self.index(value, GraphicType::Page)?;
        let Object::Page(page) = &self.objects[index] else {
            unreachable!()
        };
        Ok(page)
    }

    fn page_mut(&mut self, value: &GraphicValue) -> Result<&mut Page, String> {
        let index = self.index(value, GraphicType::Page)?;
        let Object::Page(page) = &mut self.objects[index] else {
            unreachable!()
        };
        Ok(page)
    }

    fn new_form(&mut self, form: Form) -> Result<GraphicsResult, String> {
        self.allocate(Object::Form(form), GraphicType::Form)
            .map(GraphicsResult::Object)
    }

    pub(super) fn define_motif(&mut self, code: &str, form: &GraphicValue) -> Result<(), String> {
        self.form(form)?;
        if code.len() > 1024 || (!self.motifs.contains_key(code) && self.motifs.len() >= MAX_MOTIFS)
        {
            return Err("LSE: limite de motivos gráficos atingido.".into());
        }
        self.motifs.insert(code.to_owned(), form.clone());
        Ok(())
    }

    pub(super) fn function(
        &mut self,
        name: &str,
        args: &[GraphicsArgument],
    ) -> Result<GraphicsResult, String> {
        use GraphicsArgument::{Number as N, Object as O, Text as T};
        match (name, args) {
            ("MTF", [T(code)]) => {
                let value = self
                    .motifs
                    .get(code)
                    .cloned()
                    .ok_or_else(|| format!("LSE: motivo gráfico não definido: {code}"))?;
                Ok(GraphicsResult::Object(value))
            }
            ("VEC", [T(code), N(x), N(y)]) => {
                let form = Form::vector(code, Point::new(*x, *y)?)?;
                self.new_form(form)
            }
            ("VEQ" | "VEX" | "VEY", [O(value)]) => {
                let end = self.form(value)?.end;
                let number = match name {
                    "VEX" => end.x,
                    "VEY" => end.y,
                    _ => end.x * end.x + end.y * end.y,
                };
                if !number.is_finite() {
                    return Err("LSE: vetor fora dos limites.".into());
                }
                Ok(GraphicsResult::Number(number))
            }
            ("REF", [O(value)]) => {
                let form = self.form(value)?.clone();
                self.new_form(form)
            }
            ("ROT" | "HOM" | "AFX" | "AFY", [O(value), N(n)]) => {
                let matrix = match name {
                    "ROT" => {
                        let (s, c) = n.sin_cos();
                        [c, -s, s, c, 0.0, 0.0]
                    }
                    "HOM" => [*n, 0.0, 0.0, *n, 0.0, 0.0],
                    "AFX" => [*n, 0.0, 0.0, 1.0, 0.0, 0.0],
                    _ => [1.0, 0.0, 0.0, *n, 0.0, 0.0],
                };
                let form = self.form(value)?.transform(matrix)?;
                self.new_form(form)
            }
            ("SMX" | "SMY" | "SMO", [O(value)]) => {
                let (x, y) = match name {
                    "SMX" => (1.0, -1.0),
                    "SMY" => (-1.0, 1.0),
                    _ => (-1.0, -1.0),
                };
                let form = self.form(value)?.transform([x, 0.0, 0.0, y, 0.0, 0.0])?;
                self.new_form(form)
            }
            ("TRN", [O(value), N(x), N(y)]) => {
                let form = self.form(value)?.transform([1.0, 0.0, 0.0, 1.0, *x, *y])?;
                self.new_form(form)
            }
            ("MAT", [O(value), N(a), N(b), N(c), N(d)]) => {
                let form = self.form(value)?.transform([*a, *b, *c, *d, 0.0, 0.0])?;
                self.new_form(form)
            }
            _ => Err(format!("LSE: argumentos inválidos para {name}.")),
        }
    }

    pub(super) fn operator(
        &mut self,
        op: char,
        left: &GraphicValue,
        right: &GraphicValue,
    ) -> Result<GraphicValue, String> {
        let left = self.form(left)?.clone();
        let right = self.form(right)?;
        let form = left.combine(right, op == ':', MAX_SEGMENTS)?;
        self.allocate(Object::Form(form), GraphicType::Form)
    }

    // A returned frame is a snapshot. Rendering never mutates the stored page.
    pub(super) fn command(
        &mut self,
        name: &str,
        args: &[GraphicsArgument],
    ) -> Result<Option<Frame>, String> {
        use GraphicsArgument::{Number as N, Object as O, Text as T};
        match (name, args) {
            ("CIBLE", [T(_), T(_)]) => Err(
                "LSE: CIBLE requer acesso aos identificadores e valores atuais do interpretador."
                    .into(),
            ),
            ("INSERER", [O(page), O(form)]) => {
                let form = self.form(form)?.clone();
                let previous = self.page(page)?.form.segments.len();
                let next = self
                    .page(page)?
                    .form
                    .combine(&form, false, MAX_PAGE_SEGMENTS)?;
                let total = self.retained_segments - previous + next.segments.len();
                if total > 262_144 {
                    return Err("LSE: limite de memória gráfica atingido.".into());
                }
                self.retained_segments = total;
                let color = self.trace_color;
                let page = self.page_mut(page)?;
                page.colors
                    .extend(std::iter::repeat_n(color, form.segments.len()));
                page.form = next;
                Ok(None)
            }
            ("CADRER", [O(page), N(x1), N(y1), N(x2), N(y2)]) => {
                let viewport = Viewport::new(*x1, *y1, *x2, *y2)?;
                self.page_mut(page)?.viewport = viewport;
                Ok(None)
            }
            ("TRANSFERER", [O(page), N(device)]) => {
                let device = device_number(*device)?;
                let frame = self.frame(page, device)?;
                let retained: usize = self
                    .devices
                    .iter()
                    .filter(|(id, _)| **id != device)
                    .map(|(_, frame)| frame.segments.len())
                    .sum();
                if retained + frame.segments.len() > 262_144 {
                    return Err("LSE: limite de memória dos dispositivos atingido.".into());
                }
                self.devices.insert(device, frame.clone());
                Ok((!self.switched_off.contains(&device)).then_some(frame))
            }
            ("TRACE", [T(style)]) => {
                // The documented examples use RGB channel letters followed by 1.
                let style = style.to_ascii_uppercase();
                let channels = style
                    .strip_suffix('1')
                    .ok_or("LSE: estilo TRACE não suportado.")?;
                let mut color = 0;
                for channel in channels.chars() {
                    let bit = match channel {
                        'R' => 0xff0000,
                        'V' => 0x00ff00,
                        'B' => 0x0000ff,
                        _ => return Err("LSE: estilo TRACE não suportado.".into()),
                    };
                    if color & bit != 0 {
                        return Err("LSE: estilo TRACE inválido.".into());
                    }
                    color |= bit;
                }
                if color == 0 {
                    return Err("LSE: estilo TRACE inválido.".into());
                }
                self.trace_color = color;
                Ok(None)
            }
            ("ALLUMER", [N(device)]) => {
                let device = device_number(*device)?;
                self.switched_off.remove(&device);
                Ok(Some(self.devices.get(&device).cloned().unwrap_or_default()))
            }
            ("NETTOYER", [N(device)]) => {
                self.devices.remove(&device_number(*device)?);
                Ok(Some(Frame::default()))
            }
            ("ETEINDRE", [N(device)]) => {
                self.switched_off.insert(device_number(*device)?);
                Ok(Some(Frame::default()))
            }
            ("MARGER", [N(device), N(x1), N(y1), N(x2), N(y2)]) => {
                let device = device_number(*device)?;
                if *x1 < 0.0 || *y1 < 0.0 || *x2 > 100.0 || *y2 > 100.0 {
                    return Err("LSE: margens devem estar entre 0 e 100.".into());
                }
                self.margins
                    .insert(device, Viewport::new(*x1, *y1, *x2, *y2)?);
                Ok(None)
            }
            _ => Err(format!("LSE: argumentos inválidos para {name}.")),
        }
    }

    fn frame(&self, value: &GraphicValue, device: u8) -> Result<Frame, String> {
        let page = self.page(value)?;
        Ok(Frame {
            segments: page.form.segments.clone(),
            colors: page.colors.clone(),
            viewport: page.viewport,
            margins: self
                .margins
                .get(&device)
                .copied()
                .unwrap_or_else(Viewport::percent),
        })
    }
}

#[derive(Clone, Default)]
pub(super) struct Frame {
    segments: Vec<(Point, Point)>,
    colors: Vec<i64>,
    viewport: Viewport,
    margins: Viewport,
}

fn device_number(value: f64) -> Result<u8, String> {
    if value.is_finite() && value.fract() == 0.0 && (0.0..=255.0).contains(&value) {
        Ok(value as u8)
    } else {
        Err("LSE: dispositivo gráfico inválido.".into())
    }
}

impl Frame {
    pub(super) fn colored_pixel_lines(
        &self,
        width: f64,
        height: f64,
    ) -> impl Iterator<Item = (i64, (f64, f64, f64, f64))> + '_ {
        let valid = width.is_finite() && height.is_finite() && width >= 1.0 && height >= 1.0;
        self.segments
            .iter()
            .zip(&self.colors)
            .filter_map(move |(&(a, b), &color)| {
                if !valid {
                    return None;
                }
                self.viewport
                    .pixel_line(a, b, width, height, self.margins)
                    .map(|line| (color, line))
            })
    }

    #[cfg(test)]
    pub(super) fn pixel_lines(&self, width: f64, height: f64) -> Vec<(f64, f64, f64, f64)> {
        self.colored_pixel_lines(width, height)
            .map(|(_, line)| line)
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn object(result: GraphicsResult) -> GraphicValue {
        let GraphicsResult::Object(value) = result else {
            panic!("forma esperada")
        };
        value
    }

    #[test]
    fn curve_trace_uses_relative_vectors_and_clips_to_the_frame() {
        use GraphicsArgument::{Number as N, Object as O, Text as T};
        // The published LSE curve example positions with E, then joins A deltas.
        let mut graphics = Graphics::default();
        let start = object(
            graphics
                .function("VEC", &[T("E".into()), N(2.0), N(3.0)])
                .unwrap(),
        );
        let first = object(
            graphics
                .function("VEC", &[T("A".into()), N(4.0), N(-1.0)])
                .unwrap(),
        );
        let second = object(
            graphics
                .function("VEC", &[T("A".into()), N(-8.0), N(5.0)])
                .unwrap(),
        );
        let partial = graphics.operator(':', &start, &first).unwrap();
        let curve = graphics.operator(':', &partial, &second).unwrap();
        let page = graphics.declare("P", GraphicType::Page).unwrap();
        graphics
            .command("INSERER", &[O(page.clone()), O(curve)])
            .unwrap();
        graphics
            .command(
                "CADRER",
                &[O(page.clone()), N(0.0), N(0.0), N(10.0), N(10.0)],
            )
            .unwrap();
        let frame = graphics
            .command("TRANSFERER", &[O(page), N(0.0)])
            .unwrap()
            .unwrap();
        let lines = frame.pixel_lines(101.0, 101.0);
        assert_eq!(lines.len(), 2);
        for (line, expected) in lines
            .iter()
            .zip([(20.0, 70.0, 60.0, 80.0), (60.0, 80.0, 0.0, 42.5)])
        {
            for (actual, expected) in [line.0, line.1, line.2, line.3]
                .into_iter()
                .zip([expected.0, expected.1, expected.2, expected.3])
            {
                assert!((actual - expected).abs() < 1e-9);
            }
        }
        assert!(frame.pixel_lines(0.0, 100.0).is_empty());
        assert!(frame.pixel_lines(100.0, f64::NAN).is_empty());
    }

    #[test]
    fn trace_colors_are_captured_per_inserted_form() {
        use GraphicsArgument::{Number as N, Object as O, Text as T};
        let mut graphics = Graphics::default();
        let page = graphics.declare("P", GraphicType::Page).unwrap();
        let vector = object(
            graphics
                .function("VEC", &[T("A".into()), N(10.0), N(20.0)])
                .unwrap(),
        );
        for style in ["R1", "RV1", "B1"] {
            graphics.command("TRACE", &[T(style.into())]).unwrap();
            graphics
                .command("INSERER", &[O(page.clone()), O(vector.clone())])
                .unwrap();
        }
        for invalid in ["", "R", "RR1", "R2", "R1S", "X1"] {
            assert!(graphics.command("TRACE", &[T(invalid.into())]).is_err());
        }
        let frame = graphics
            .command("TRANSFERER", &[O(page), N(0.0)])
            .unwrap()
            .unwrap();
        let colors: Vec<_> = frame
            .colored_pixel_lines(101.0, 101.0)
            .map(|(color, _)| color)
            .collect();
        assert_eq!(colors, [0xff0000, 0xffff00, 0x0000ff]);
    }

    #[test]
    fn transformations_composition_and_clipping_preserve_geometry() {
        use GraphicsArgument::{Number as N, Object as O, Text as T};
        let mut graphics = Graphics::default();
        let vector = object(
            graphics
                .function("VEC", &[T("A".into()), N(2.0), N(3.0)])
                .unwrap(),
        );
        assert_eq!(
            graphics.function("VEQ", &[O(vector.clone())]).unwrap(),
            GraphicsResult::Number(13.0)
        );
        let translated = object(
            graphics
                .function("TRN", &[O(vector.clone()), N(4.0), N(5.0)])
                .unwrap(),
        );
        assert_eq!(
            graphics.function("VEX", &[O(translated)]).unwrap(),
            GraphicsResult::Number(6.0)
        );
        let combined = graphics.operator(':', &vector, &vector).unwrap();
        assert_eq!(
            graphics.function("VEY", &[O(combined.clone())]).unwrap(),
            GraphicsResult::Number(6.0)
        );
        let page = graphics.declare("P", GraphicType::Page).unwrap();
        graphics
            .command("INSERER", &[O(page.clone()), O(combined)])
            .unwrap();
        graphics
            .command("CADRER", &[O(page.clone()), N(1.0), N(1.0), N(3.0), N(4.0)])
            .unwrap();
        let frame = graphics
            .command("TRANSFERER", &[O(page), N(0.0)])
            .unwrap()
            .unwrap();
        let lines = frame.pixel_lines(640.0, 480.0);
        assert_eq!(lines.len(), 2);
        assert!(
            lines
                .iter()
                .flat_map(|&(a, b, c, d)| [a, b, c, d])
                .all(f64::is_finite)
        );
    }

    #[test]
    fn rejects_invalid_objects_bounds_and_limits() {
        use GraphicsArgument::{Number as N, Object as O, Text as T};
        let mut graphics = Graphics::default();
        let page = graphics.declare("P", GraphicType::Page).unwrap();
        assert!(
            graphics
                .function("VEC", &[T("Z".into()), N(1.0), N(2.0)])
                .is_err()
        );
        assert!(
            graphics
                .function("VEC", &[T("A".into()), N(f64::NAN), N(2.0)])
                .is_err()
        );
        assert!(graphics.function("VEX", &[O(page.clone())]).is_err());
        assert!(
            graphics
                .command("CADRER", &[O(page), N(2.0), N(0.0), N(1.0), N(1.0)])
                .is_err()
        );
        assert!(
            graphics
                .command("MARGER", &[N(0.0), N(-1.0), N(0.0), N(100.0), N(100.0)])
                .is_err()
        );
    }

    #[test]
    fn transforms_motifs_and_superposition_are_independent() {
        use GraphicsArgument::{Number as N, Object as O, Text as T};
        let mut graphics = Graphics::default();
        let original = object(
            graphics
                .function("VEC", &[T("A".into()), N(2.0), N(3.0)])
                .unwrap(),
        );
        graphics.define_motif("M", &original).unwrap();
        assert_eq!(
            object(graphics.function("MTF", &[T("M".into())]).unwrap()),
            original
        );
        for (name, args, expected) in [
            ("SMX", vec![], (2.0, -3.0)),
            ("SMY", vec![], (-2.0, 3.0)),
            ("SMO", vec![], (-2.0, -3.0)),
            ("HOM", vec![N(2.0)], (4.0, 6.0)),
            ("AFX", vec![N(2.0)], (4.0, 3.0)),
            ("AFY", vec![N(2.0)], (2.0, 6.0)),
            ("MAT", vec![N(1.0), N(2.0), N(3.0), N(4.0)], (8.0, 18.0)),
            ("ROT", vec![N(std::f64::consts::FRAC_PI_2)], (-3.0, 2.0)),
        ] {
            let mut arguments = vec![O(original.clone())];
            arguments.extend(args);
            let result = object(graphics.function(name, &arguments).unwrap());
            let end = graphics.form(&result).unwrap().end;
            assert!((end.x - expected.0).abs() < 1e-9, "{name}");
            assert!((end.y - expected.1).abs() < 1e-9, "{name}");
        }
        let overlay = graphics.operator('%', &original, &original).unwrap();
        assert_eq!(graphics.form(&overlay).unwrap().segments.len(), 2);
        assert_eq!(
            graphics.form(&original).unwrap().end,
            Point { x: 2.0, y: 3.0 }
        );
        assert!(graphics.function("MTF", &[T("missing".into())]).is_err());
    }

    #[test]
    fn device_margins_and_empty_frames_are_bounded() {
        use GraphicsArgument::{Number as N, Object as O, Text as T};
        let mut graphics = Graphics::default();
        let page = graphics.declare("P", GraphicType::Page).unwrap();
        let vector = object(
            graphics
                .function("VEC", &[T("A".into()), N(100.0), N(100.0)])
                .unwrap(),
        );
        graphics
            .command("INSERER", &[O(page.clone()), O(vector)])
            .unwrap();
        graphics
            .command("MARGER", &[N(2.0), N(10.0), N(20.0), N(90.0), N(80.0)])
            .unwrap();
        let lines = graphics
            .command("TRANSFERER", &[O(page), N(2.0)])
            .unwrap()
            .unwrap()
            .pixel_lines(101.0, 101.0);
        assert_eq!(lines.len(), 1);
        let (x1, y1, x2, y2) = lines[0];
        for (actual, expected) in [(x1, 10.0), (y1, 80.0), (x2, 90.0), (y2, 20.0)] {
            assert!((actual - expected).abs() < 1e-9);
        }
        assert!(graphics.command("ALLUMER", &[N(256.0)]).is_err());
        assert!(
            graphics
                .command("NETTOYER", &[N(2.0)])
                .unwrap()
                .unwrap()
                .pixel_lines(101.0, 101.0)
                .is_empty()
        );
    }

    #[test]
    fn interpreter_graphics_reach_the_display_host() {
        use crate::features::execution::{ExecutionEvent, HostRequest, HostValue, start};
        use crate::languages::model::Language;
        use std::time::Duration;
        let source = "10 FORME F\n20 PAGE P\n30 F <- VEC('A', 10, 20)\n35 TRACE 'R1'\n40 INSERER P,F\n50 CADRER P,0,0,100,100\n60 TRANSFERER P,0\n70 AFFICHER 'ok'";
        let program = start(source.into(), Language::Lse, None, None, false);
        let mut drawn = false;
        let mut output = String::new();
        loop {
            match program.events.recv_timeout(Duration::from_secs(5)).unwrap() {
                ExecutionEvent::HostRequest {
                    request:
                        HostRequest::Graphics {
                            function,
                            arguments,
                        },
                    response,
                } => {
                    if function == "desenhar_linhas" {
                        assert!(
                            matches!(arguments.as_slice(), [HostValue::Array(lines)] if matches!(lines.as_slice(), [HostValue::Array(line)] if line.len() == 5 && matches!(line[4], HostValue::Integer(0xff0000))))
                        );
                        drawn = true;
                    }
                    response.send(Ok(HostValue::Null)).unwrap();
                }
                ExecutionEvent::Output(text) => output.push_str(&text),
                ExecutionEvent::Finished { result, stopped } => {
                    result.unwrap();
                    assert!(!stopped);
                    break;
                }
                event => panic!("evento inesperado: {event:?}"),
            }
        }
        assert!(drawn);
        assert!(output.contains("ok"));
    }
}
