use crate::languages::integration::{DEFAULT, Integration, WorkspaceTool};
pub(crate) static INTEGRATION: Integration = Integration {
    tool: WorkspaceTool::RobotSimulator,
    ..DEFAULT
};
