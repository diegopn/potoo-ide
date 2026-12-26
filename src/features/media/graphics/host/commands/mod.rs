mod style;
mod surface;
mod window;

use super::*;

impl GraphicsHost {
    pub(crate) fn graphics(
        &mut self,
        root: Option<&Path>,
        function: &str,
        arguments: &[HostValue],
    ) -> Result<HostValue, String> {
        ensure_graphics_initialized(function, &self.state.borrow())?;

        if let Some(value) = self.window_command(function, arguments)? {
            return Ok(value);
        }
        if let Some(value) = self.surface_command(function, arguments)? {
            return Ok(value);
        }
        if let Some(value) = self.style_command(root, function, arguments)? {
            return Ok(value);
        }

        self.image_operation(root, function, arguments)
    }
}

fn ensure_graphics_initialized(function: &str, state: &GraphicsState) -> Result<(), String> {
    if requires_initialized_graphics(function) && !graphics_is_open(state) {
        Err("inicie o modo gráfico antes de usar esta função".to_owned())
    } else {
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn graphics_commands_require_an_open_window_only_for_existing_commands() {
        let mut state = GraphicsState::default();
        assert_eq!(
            ensure_graphics_initialized("desenhar_ponto", &state),
            Err("inicie o modo gráfico antes de usar esta função".to_owned())
        );
        assert_eq!(
            ensure_graphics_initialized("carregar_imagem", &state),
            Ok(())
        );

        state.preview_active = true;
        assert_eq!(
            ensure_graphics_initialized("desenhar_ponto", &state),
            Ok(())
        );
    }

    #[test]
    #[ignore = "requires a GTK display"]
    fn batched_lines_are_visible_in_the_presented_surface() {
        gtk::init().expect("GTK should initialize under Xvfb");
        let mut host = GraphicsHost::new(gtk::ApplicationWindow::builder().build(), || {});
        host.state.borrow_mut().preview_active = true;
        let mut command = |name: &str, arguments: &[HostValue]| {
            host.graphics(None, name, arguments).unwrap();
        };
        command("definir_cor", &[HostValue::Integer(0xFFFFFF)]);
        command("limpar", &[]);
        command("definir_cor", &[HostValue::Integer(0)]);
        command(
            "desenhar_linhas",
            &[HostValue::Array(vec![
                HostValue::Array(vec![
                    HostValue::Real(10.0),
                    HostValue::Real(10.5),
                    HostValue::Real(30.0),
                    HostValue::Real(10.5),
                ]),
                HostValue::Array(vec![
                    HostValue::Real(10.0),
                    HostValue::Real(20.5),
                    HostValue::Real(30.0),
                    HostValue::Real(20.5),
                    HostValue::Integer(0xff0000),
                ]),
                HostValue::Array(vec![
                    HostValue::Real(10.0),
                    HostValue::Real(30.5),
                    HostValue::Real(30.0),
                    HostValue::Real(30.5),
                    HostValue::Integer(0x0000ff),
                ]),
            ])],
        );
        command("renderizar", &[]);
        let state = host.state.borrow();
        let surface = state.presented_surface.as_ref().unwrap();
        let stride = surface.stride() as usize;
        surface
            .with_data(|data| {
                let line = 10 * stride + 20 * 4;
                let background = 5 * stride + 5 * 4;
                assert_ne!(&data[line..line + 4], &data[background..background + 4]);
                for (row, expected) in [(20, 0xff0000), (30, 0x0000ff)] {
                    let offset = row * stride + 20 * 4;
                    let pixel = u32::from_ne_bytes(data[offset..offset + 4].try_into().unwrap());
                    assert_eq!(pixel & 0xffffff, expected);
                }
            })
            .unwrap();
    }
}
