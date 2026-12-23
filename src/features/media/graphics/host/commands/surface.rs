use super::*;

impl GraphicsHost {
    pub(super) fn surface_command(
        &self,
        function: &str,
        arguments: &[HostValue],
    ) -> Result<Option<HostValue>, String> {
        match function {
            "limpar" => {
                self.clear_surface()?;
                Ok(Some(HostValue::Null))
            }
            "renderizar" => {
                present_frame(&mut self.state.borrow_mut())?;
                self.queue_draw();
                Ok(Some(HostValue::Null))
            }
            "desenhar_linhas" => self.surface_shapes_command(function, arguments),
            "desenhar_ponto" | "desenhar_linha" | "desenhar_retangulo" | "desenhar_elipse"
            | "desenhar_poligono" => self.surface_shapes_command(function, arguments),
            "desenhar_texto" | "jerimum_desenhar_texto" | "largura_texto" | "altura_texto" => {
                self.surface_text_command(function, arguments)
            }
            _ => Ok(None),
        }
    }
}

mod shapes;
mod text;
