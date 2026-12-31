use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use crate::features::execution::{
    ControlAction, DebugPauseReason, DiagnosticKind, ExecutionDiagnostic, InputPrompt,
    STOP_SENTINEL, WorkerIo,
};
use crate::features::robot::{RelativeDirection, RobotWorld};
use potoo_ap_csp_pseudocode_interpreter as ap_csp;

const ROBOT_UI_UPDATE_INTERVAL: Duration = Duration::from_millis(16);
const ROBOT_UI_UPDATE_COMMAND_LIMIT: usize = 512;

fn debug_value(value: &ap_csp::Value) -> String {
    match value {
        ap_csp::Value::String(text) => format!("{text:?}"),
        ap_csp::Value::List(items) => {
            let items = items.iter().map(debug_value).collect::<Vec<_>>().join(", ");
            format!("[{items}]")
        }
        _ => value.to_string(),
    }
}

struct ApCspHost<'a> {
    io: &'a mut WorkerIo,
    random_state: u64,
    next_pause_reason: Option<DebugPauseReason>,
    last_location: (usize, usize),
    robot_world: RobotWorld,
    last_robot_world_update: Option<Instant>,
    robot_updates_since_publish: usize,
    last_published_robot_world: RobotWorld,
}

impl ApCspHost<'_> {
    fn publish_robot_world(&mut self) {
        self.robot_updates_since_publish = self.robot_updates_since_publish.saturating_add(1);
        let now = Instant::now();
        let should_publish = self.io.debugging
            || self.robot_updates_since_publish >= ROBOT_UI_UPDATE_COMMAND_LIMIT
            || self
                .last_robot_world_update
                .is_none_or(|last| now.duration_since(last) >= ROBOT_UI_UPDATE_INTERVAL);
        if should_publish {
            self.io.publish_robot_world(self.robot_world);
            self.last_robot_world_update = Some(now);
            self.robot_updates_since_publish = 0;
            self.last_published_robot_world = self.robot_world;
        }
    }
}

impl ap_csp::RobotGrid for ApCspHost<'_> {
    fn can_move(&self, direction: ap_csp::Direction) -> bool {
        self.robot_world.can_move(match direction {
            ap_csp::Direction::Left => RelativeDirection::Left,
            ap_csp::Direction::Right => RelativeDirection::Right,
            ap_csp::Direction::Forward => RelativeDirection::Forward,
            ap_csp::Direction::Backward => RelativeDirection::Backward,
        })
    }

    fn move_forward(&mut self) -> bool {
        let moved = self.robot_world.move_forward();
        if moved {
            self.publish_robot_world();
        }
        moved
    }

    fn rotate_left(&mut self) {
        self.robot_world.rotate_left();
        self.publish_robot_world();
    }

    fn rotate_right(&mut self) {
        self.robot_world.rotate_right();
        self.publish_robot_world();
    }
}

impl ap_csp::Host for ApCspHost<'_> {
    fn on_line(
        &mut self,
        line: usize,
        column: usize,
        variables: &std::collections::HashMap<String, ap_csp::Value>,
    ) -> Result<(), String> {
        self.last_location = (line, column);
        if self.io.poll_stop() {
            self.io.stopped = true;
            return Err(STOP_SENTINEL.to_owned());
        }
        if !self.io.debugging {
            return Ok(());
        }
        let reason = self
            .next_pause_reason
            .take()
            .unwrap_or(DebugPauseReason::Debug);
        let snapshot = WorkerIo::execution_snapshot(
            line,
            column,
            variables
                .iter()
                .map(|(name, value)| (name.clone(), debug_value(value))),
            Some(reason),
        );
        match self.io.await_action(snapshot)? {
            ControlAction::Continue => self.io.debugging = false,
            ControlAction::Step => self.next_pause_reason = Some(DebugPauseReason::Step),
            ControlAction::Stop => {
                self.io.stopped = true;
                return Err(STOP_SENTINEL.to_owned());
            }
        }
        Ok(())
    }

    fn input(&mut self) -> Result<ap_csp::Value, String> {
        if self.io.poll_stop() {
            self.io.stopped = true;
            return Err(STOP_SENTINEL.to_owned());
        }
        let input = self.io.send_input_prompt(InputPrompt {
            variable_name: None,
            data_type: None,
            immediate_character: false,
        })?;
        let input = input.trim_end_matches(['\r', '\n']);
        if let Ok(number) = input.parse::<f64>() {
            return Ok(ap_csp::Value::Number(number));
        }
        match input.to_ascii_lowercase().as_str() {
            "true" => Ok(ap_csp::Value::Boolean(true)),
            "false" => Ok(ap_csp::Value::Boolean(false)),
            _ => Ok(ap_csp::Value::String(input.to_owned())),
        }
    }

    fn display(&mut self, value: &ap_csp::Value) -> Result<(), String> {
        if self.io.poll_stop() {
            self.io.stopped = true;
            return Err(STOP_SENTINEL.to_owned());
        }
        self.io.write_limited(&format!("{value} "));
        Ok(())
    }

    fn random_integer(&mut self, lower: i64, upper: i64) -> Result<i64, String> {
        let span = (upper as i128 - lower as i128 + 1) as u128;
        let threshold = (u64::MAX as u128 + 1) % span;
        let offset = loop {
            self.random_state ^= self.random_state << 13;
            self.random_state ^= self.random_state >> 7;
            self.random_state ^= self.random_state << 17;
            if (self.random_state as u128) >= threshold {
                break (self.random_state as u128) % span;
            }
        };
        Ok((lower as i128 + offset as i128) as i64)
    }

    fn robot(&mut self) -> Option<&mut dyn ap_csp::RobotGrid> {
        Some(self)
    }
}

pub(crate) fn execute(source: &str, io: &mut WorkerIo) -> Result<(), Vec<ExecutionDiagnostic>> {
    let program = ap_csp::parse(source)
        .map_err(|diagnostics| convert_diagnostics(diagnostics, DiagnosticKind::Syntax))?;
    let checked = ap_csp::check(program)
        .map_err(|diagnostics| convert_diagnostics(diagnostics, DiagnosticKind::Type))?;
    let seed = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|duration| duration.as_nanos() as u64)
        .unwrap_or(0x9e37_79b9_7f4a_7c15)
        | 1;
    let mut robot_world = io.robot_world;
    robot_world.reset();
    let mut interpreter = ap_csp::Interpreter::new(ApCspHost {
        io,
        random_state: seed,
        next_pause_reason: None,
        last_location: (1, 1),
        robot_world,
        last_robot_world_update: None,
        robot_updates_since_publish: 0,
        last_published_robot_world: robot_world,
    });
    let result = interpreter.run(&checked).map(|_| ());
    let (location, final_world, final_world_needs_publish) = {
        let host = interpreter.host();
        (
            host.last_location,
            host.robot_world,
            host.last_published_robot_world != host.robot_world,
        )
    };
    drop(interpreter);
    if final_world_needs_publish {
        io.publish_robot_world(final_world);
    }
    result.map_err(|error| {
        if error.message == STOP_SENTINEL {
            io.stopped = true;
        }
        let message = if error.message == "no robot grid was provided by the host" {
            "Este programa usa comandos de robô, mas o Potoo ainda não oferece uma grade para executá-los."
                .to_owned()
        } else {
            error.message
        };
        vec![ExecutionDiagnostic {
            kind: DiagnosticKind::Runtime,
            message,
            location: Some((location.0, location.1)),
        }]
    })
}

fn convert_diagnostics(
    diagnostics: Vec<ap_csp::Diagnostic>,
    kind: DiagnosticKind,
) -> Vec<ExecutionDiagnostic> {
    diagnostics
        .into_iter()
        .map(|diagnostic| ExecutionDiagnostic {
            kind,
            message: diagnostic.message,
            location: Some((diagnostic.span.line, diagnostic.span.column)),
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use std::{sync::Arc, time::Duration};

    use crate::features::execution::{ControlAction, ExecutionEvent, start_shared};
    use crate::features::robot::{RobotFacing, RobotWorld};
    use crate::languages::model::Language;

    #[test]
    fn debug_values_distinguish_strings_from_list_separators_and_control_characters() {
        let source = "values ← [\"a, b\", \"line\\nnext\"]\nflag ← true\nDISPLAY(values)";
        let program = start_shared(
            Arc::new(source.to_owned()),
            Language::ApCsp,
            None,
            None,
            true,
            RobotWorld::default(),
        );
        let mut snapshots = Vec::new();
        loop {
            match program.events.recv_timeout(Duration::from_secs(5)).unwrap() {
                ExecutionEvent::Debugger(snapshot) => {
                    snapshots.push(snapshot);
                    program.control.send(ControlAction::Step).unwrap();
                }
                ExecutionEvent::Finished { result, stopped } => {
                    result.unwrap();
                    assert!(!stopped);
                    break;
                }
                _ => {}
            }
        }
        let variables = &snapshots.last().unwrap().variables;
        let value = |name: &str| {
            variables
                .iter()
                .find(|(key, _)| key == name)
                .unwrap()
                .1
                .as_str()
        };
        assert_eq!(value("values"), "[\"a, b\", \"line\\nnext\"]");
        assert_eq!(value("flag"), "true");
    }

    #[test]
    fn selection_loop_and_procedure_steps_match_normal_execution() {
        let source = r#"// comentário
PROCEDURE add(amount) {
  RETURN amount + 1
}
values ← [1, 2]
copy ← values
values[1] ← add(4)
REPEAT 2 TIMES {
  IF (values[1] > 0) {
    DISPLAY(values[1])
  }
}
DISPLAY(copy)"#;
        let run = |debugging| {
            let program = start_shared(
                Arc::new(source.to_owned()),
                Language::ApCsp,
                None,
                None,
                debugging,
                RobotWorld::default(),
            );
            let mut snapshots = Vec::new();
            let mut output = String::new();
            loop {
                match program.events.recv_timeout(Duration::from_secs(5)).unwrap() {
                    ExecutionEvent::Debugger(snapshot) => {
                        snapshots.push(snapshot);
                        program.control.send(ControlAction::Step).unwrap();
                    }
                    ExecutionEvent::Output(text) => output.push_str(&text),
                    ExecutionEvent::Finished { result, stopped } => {
                        result.unwrap();
                        assert!(!stopped);
                        break;
                    }
                    _ => {}
                }
            }
            (output, snapshots)
        };
        let normal = run(false);
        let debug = run(true);
        assert!(normal.1.is_empty());
        assert_eq!(normal.0, debug.0);
        assert_eq!(debug.0, "5 5 [1, 2] ");
        let at = |line| {
            debug
                .1
                .iter()
                .find(|snapshot| snapshot.line == line)
                .unwrap()
        };
        assert_eq!(at(7).column, 1);
        assert_eq!(at(3).column, 3);
        assert!(
            at(3)
                .variables
                .iter()
                .any(|(name, value)| name == "amount" && value == "4")
        );
        assert!(
            at(7)
                .variables
                .iter()
                .any(|(name, value)| name == "values" && value == "[1, 2]")
        );
        assert!(
            at(10)
                .variables
                .iter()
                .any(|(name, value)| name == "values" && value == "[5, 2]")
        );
        assert_eq!(
            debug
                .1
                .iter()
                .filter(|snapshot| snapshot.line == 10)
                .count(),
            2
        );
    }

    #[test]
    fn continue_releases_steps_and_stop_cancels_input() {
        for stop in [false, true] {
            let program = start_shared(
                Arc::new("value ← INPUT()\nDISPLAY(value)".to_owned()),
                Language::ApCsp,
                None,
                None,
                true,
                RobotWorld::default(),
            );
            let mut pauses = 0;
            let mut output = String::new();
            loop {
                match program.events.recv_timeout(Duration::from_secs(5)).unwrap() {
                    ExecutionEvent::Debugger(_) => {
                        pauses += 1;
                        program.control.send(ControlAction::Continue).unwrap();
                    }
                    ExecutionEvent::InputRequested(_) if stop => {
                        program.control.send(ControlAction::Stop).unwrap();
                    }
                    ExecutionEvent::InputRequested(_) => program.input.send("olá".into()).unwrap(),
                    ExecutionEvent::Output(text) => output.push_str(&text),
                    ExecutionEvent::Finished { result, stopped } => {
                        result.unwrap();
                        assert_eq!(stopped, stop);
                        break;
                    }
                    _ => {}
                }
            }
            assert_eq!(pauses, 1);
            assert_eq!(output, if stop { "" } else { "olá " });
        }
    }

    fn configured_world() -> RobotWorld {
        RobotWorld::new(2, 3, 1, 0, RobotFacing::North, &[(0, 1)]).unwrap()
    }

    #[test]
    fn configured_world_matches_in_normal_and_step_execution() {
        let initial = configured_world();
        let source = "MOVE_FORWARD()\nROTATE_RIGHT()\nDISPLAY(CAN_MOVE(\"forward\"))";
        let run = |debugging| {
            let program = start_shared(
                Arc::new(source.to_owned()),
                Language::ApCsp,
                None,
                None,
                debugging,
                initial,
            );
            let mut world = initial;
            let mut output = String::new();
            let mut steps = 0;
            let mut updates = Vec::new();
            loop {
                match program.events.recv_timeout(Duration::from_secs(5)).unwrap() {
                    ExecutionEvent::Debugger(_) => {
                        steps += 1;
                        program.control.send(ControlAction::Step).unwrap();
                    }
                    ExecutionEvent::RobotWorldChanged(updated) => {
                        world = updated;
                        updates.push(updated);
                    }
                    ExecutionEvent::Output(text) => output.push_str(&text),
                    ExecutionEvent::ReplaceOutput(text) => output = text,
                    ExecutionEvent::Finished { result, stopped } => {
                        result.unwrap();
                        assert!(!stopped);
                        break;
                    }
                    _ => {}
                }
            }
            (world, output, steps, updates)
        };
        let normal = run(false);
        let debug = run(true);
        assert_eq!(normal.0, debug.0);
        assert_eq!(normal.1.trim(), "false");
        assert_eq!(normal.1, debug.1);
        assert_eq!(debug.2, 3);
        assert_eq!(debug.3.len(), 2);
        assert_eq!((debug.3[0].row(), debug.3[0].column()), (0, 0));
        assert_eq!(debug.3[1].facing(), RobotFacing::East);
        assert!(debug.0.is_obstacle(0, 1));
        assert_eq!(initial, configured_world());
    }

    #[test]
    fn blocked_move_ends_execution_without_moving_or_publishing_again() {
        let run = |debugging| {
            let program = start_shared(
                Arc::new("MOVE_FORWARD()\nMOVE_FORWARD()\nDISPLAY(\"unreachable\")".to_owned()),
                Language::ApCsp,
                None,
                None,
                debugging,
                configured_world(),
            );
            let mut updates = Vec::new();
            let mut output = String::new();
            loop {
                match program.events.recv_timeout(Duration::from_secs(5)).unwrap() {
                    ExecutionEvent::Debugger(_) => {
                        program.control.send(ControlAction::Step).unwrap()
                    }
                    ExecutionEvent::RobotWorldChanged(world) => updates.push(world),
                    ExecutionEvent::Output(text) => output.push_str(&text),
                    ExecutionEvent::Finished { result, stopped } => {
                        result.unwrap();
                        assert!(!stopped);
                        break;
                    }
                    _ => {}
                }
            }
            (updates, output)
        };
        let normal = run(false);
        let debug = run(true);
        assert_eq!(normal, debug);
        assert_eq!(debug.0.len(), 1);
        assert_eq!((debug.0[0].row(), debug.0[0].column()), (0, 0));
        assert!(debug.1.is_empty());
    }

    #[test]
    fn stopping_debug_execution_preserves_the_configured_start() {
        let initial = configured_world();
        let program = start_shared(
            Arc::new("MOVE_FORWARD()".to_owned()),
            Language::ApCsp,
            None,
            None,
            true,
            initial,
        );
        loop {
            match program.events.recv_timeout(Duration::from_secs(5)).unwrap() {
                ExecutionEvent::Debugger(_) => {
                    program.control.send(ControlAction::Stop).unwrap();
                }
                ExecutionEvent::RobotWorldChanged(_) => panic!("stopped before the first move"),
                ExecutionEvent::Finished { stopped, .. } => {
                    assert!(stopped);
                    break;
                }
                _ => {}
            }
        }
    }
}
