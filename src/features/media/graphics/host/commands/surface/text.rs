use super::*;

impl GraphicsHost {
    pub(super) fn surface_text_command(
        &self,
        function: &str,
        arguments: &[HostValue],
    ) -> Result<Option<HostValue>, String> {
        match function {
            "desenhar_texto" => {
                let x = real_argument(arguments, 0)?;
                let y = real_argument(arguments, 1)?;
                let text = string_argument(arguments, 2)?;
                self.draw_text(x, y, &text)?;
                Ok(Some(HostValue::Null))
            }
            "jerimum_desenhar_texto" => {
                let text = string_argument(arguments, 0)?;
                let mut x = real_argument(arguments, 1)?;
                let mut y = real_argument(arguments, 2)?;
                let size = real_argument(arguments, 3)?;
                let centered = logical_argument(arguments, 4)?;
                if !size.is_finite() || !(1.0..=512.0).contains(&size) {
                    return Err("o tamanho da fonte deve estar entre 1 e 512".to_owned());
                }
                {
                    let mut state = self.state.borrow_mut();
                    state.text_size = size;
                    state.bold = true;
                }
                if centered {
                    let context = self.measure_context()?;
                    x -= text_advance(&context, &text)? / 2.0;
                    y -= text_height(&context)? / 2.0;
                }
                self.draw_text(x, y, &text)?;
                Ok(Some(HostValue::Null))
            }
            "largura_texto" | "altura_texto" => {
                let text = string_argument(arguments, 0)?;
                let context = self.measure_context()?;
                let value = if function == "largura_texto" {
                    text_advance(&context, &text)?
                } else {
                    text_height(&context)?
                };
                Ok(Some(HostValue::Integer(value.round() as i64)))
            }
            _ => Ok(None),
        }
    }
}
