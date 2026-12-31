use super::*;

impl MainWindow {
    pub(super) fn handle_host_request(
        &mut self,
        request: execution::HostRequest,
        response: Sender<Result<execution::HostValue, String>>,
    ) {
        let result = match request {
            execution::HostRequest::GraphicsWindowIsOpen => Ok(Some(
                execution::HostValue::Logical(self.graphics_host.is_open()),
            )),
            execution::HostRequest::JerimumPreviewStart => {
                self.graphics_host.start_jerimum_preview().map(|value| {
                    self.right_panel_section = RightPanelSection::GamePreview;
                    self.right_panel_collapsed = false;
                    self.game_preview_active = true;
                    Some(value)
                })
            }
            execution::HostRequest::Graphics {
                function,
                arguments,
            } => {
                let root = self.execution_project_root.clone();
                self.graphics_host
                    .graphics(root.as_deref(), &function, &arguments)
                    .map(Some)
            }
            request => self
                .graphics_host
                .handle_input_request(request, response.clone()),
        };
        match result {
            Ok(Some(value)) => {
                let _ = response.send(Ok(value));
            }
            Ok(None) => {}
            Err(error) => {
                let _ = response.send(Err(error));
            }
        }
    }
}
