use std::io::Read;
use std::path::PathBuf;
use std::sync::mpsc::{self, Receiver, RecvTimeoutError, Sender, SyncSender};
use std::time::{Duration, Instant};

use crate::features::media::audio::{AudioCommand, AudioResponse};
use gtk::gio::prelude::*;

use super::{
    ControlAction, DebugPauseReason, DebuggerSnapshot, ExecutionEvent, HostRequest, InputPrompt,
    MAX_FILE_BYTES, STOP_SENTINEL,
};
use crate::features::robot::RobotWorld;

const MAX_OUTPUT_BYTES: usize = 1024 * 1024;
const OUTPUT_LIMIT_MESSAGE: &str = "\n[saída truncada: limite de 1 MiB]\n";
const OUTPUT_BATCH_BYTES: usize = 4096;

pub(crate) struct WorkerIo {
    pub(crate) events: SyncSender<ExecutionEvent>,
    pub(crate) input: Receiver<String>,
    pub(crate) control: Receiver<ControlAction>,
    pub(crate) pending_action: Option<ControlAction>,
    pub(crate) debugging: bool,
    pub(crate) project_root: Option<PathBuf>,
    pub(crate) document_path: Option<PathBuf>,
    pub(crate) robot_world: RobotWorld,
    pub(crate) cancellable: gtk::gio::Cancellable,
    pub(crate) output_bytes: usize,
    pub(crate) output_pending: String,
    pub(crate) output_truncated: bool,
    pub(crate) stopped: bool,
}

impl WorkerIo {
    pub(crate) fn flush_output(&mut self) {
        if !self.output_pending.is_empty() {
            let output = std::mem::take(&mut self.output_pending);
            let _ = self.events.send(ExecutionEvent::Output(output));
        }
    }

    pub(crate) fn request_host(
        &mut self,
        request: HostRequest,
    ) -> Result<super::HostValue, String> {
        self.request_host_response(|response| ExecutionEvent::HostRequest { request, response })
    }

    pub(crate) fn request_audio_host(
        &mut self,
        command: AudioCommand,
    ) -> Result<AudioResponse, String> {
        self.request_host_response(|response| ExecutionEvent::AudioRequest { command, response })
    }

    pub(crate) fn request_host_response<T>(
        &mut self,
        create_event: impl FnOnce(Sender<Result<T, String>>) -> ExecutionEvent,
    ) -> Result<T, String> {
        self.flush_output();
        let (sender, response) = mpsc::channel();
        self.events
            .send(create_event(sender))
            .map_err(|_| "a janela da IDE foi fechada".to_owned())?;
        loop {
            match response.recv_timeout(Duration::from_millis(40)) {
                Ok(result) => return result,
                Err(RecvTimeoutError::Disconnected) => {
                    return Err("a solicitação para a janela foi cancelada".to_owned());
                }
                Err(RecvTimeoutError::Timeout) => {
                    if self.poll_stop() {
                        self.stopped = true;
                        return Err(STOP_SENTINEL.to_owned());
                    }
                }
            }
        }
    }

    pub(crate) fn send_input_prompt(&mut self, prompt: InputPrompt) -> Result<String, String> {
        self.send_input_prompt_with_timeout(prompt, None)
    }

    pub(crate) fn send_input_prompt_with_timeout(
        &mut self,
        prompt: InputPrompt,
        timeout: Option<Duration>,
    ) -> Result<String, String> {
        self.flush_output();
        self.events
            .send(ExecutionEvent::InputRequested(prompt))
            .map_err(|_| "a janela da IDE foi fechada".to_owned())?;
        let started = Instant::now();
        loop {
            let poll_interval = Duration::from_millis(40);
            let wait = timeout.map_or(poll_interval, |limit| {
                limit.saturating_sub(started.elapsed()).min(poll_interval)
            });
            match self.input.recv_timeout(wait) {
                Ok(input) => return Ok(input),
                Err(RecvTimeoutError::Disconnected) => {
                    return Err("a entrada do programa foi cancelada".to_owned());
                }
                Err(RecvTimeoutError::Timeout) => {
                    if self.poll_stop() {
                        self.stopped = true;
                        return Err(STOP_SENTINEL.to_owned());
                    }
                    if timeout.is_some_and(|limit| started.elapsed() >= limit) {
                        let _ = self.events.send(ExecutionEvent::InputPromptCancelled);
                        return Err("tempo limite de entrada excedido".to_owned());
                    }
                }
            }
        }
    }

    pub(crate) fn poll_stop(&mut self) -> bool {
        if self.cancellable.is_cancelled() {
            return true;
        }
        loop {
            match self.control.try_recv() {
                Ok(ControlAction::Stop) => return true,
                Ok(action) => self.pending_action = Some(action),
                Err(_) => return false,
            }
        }
    }

    pub(crate) fn await_action(
        &mut self,
        snapshot: DebuggerSnapshot,
    ) -> Result<ControlAction, String> {
        self.flush_output();
        self.events
            .send(ExecutionEvent::Debugger(snapshot))
            .map_err(|_| "a janela da IDE foi fechada".to_owned())?;
        if let Some(action) = self.pending_action.take() {
            if action == ControlAction::Stop {
                self.stopped = true;
            }
            return Ok(action);
        }
        loop {
            match self.control.recv_timeout(Duration::from_millis(40)) {
                Ok(action) => {
                    if action == ControlAction::Stop {
                        self.stopped = true;
                    }
                    return Ok(action);
                }
                Err(RecvTimeoutError::Disconnected) => {
                    self.stopped = true;
                    return Ok(ControlAction::Stop);
                }
                Err(RecvTimeoutError::Timeout) => {
                    if self.cancellable.is_cancelled() {
                        self.stopped = true;
                        return Ok(ControlAction::Stop);
                    }
                }
            }
        }
    }

    pub(crate) fn write_limited<'a>(&mut self, text: &'a str) -> &'a str {
        let (accepted, truncated) = self.accept_output_limited(text);
        if !accepted.is_empty() {
            self.output_pending.push_str(accepted);
            if self.output_pending.len() >= OUTPUT_BATCH_BYTES {
                self.flush_output();
            }
        }
        if truncated {
            self.output_pending.push_str(OUTPUT_LIMIT_MESSAGE);
            self.flush_output();
        }
        accepted
    }

    pub(crate) fn write_limited_for_screen<'a>(&mut self, text: &'a str) -> (&'a str, bool) {
        self.accept_output_limited(text)
    }

    fn accept_output_limited<'a>(&mut self, text: &'a str) -> (&'a str, bool) {
        if self.output_truncated {
            return (&text[..0], false);
        }
        let remaining = MAX_OUTPUT_BYTES.saturating_sub(self.output_bytes);
        let mut end = text.len().min(remaining);
        while !text.is_char_boundary(end) {
            end -= 1;
        }
        self.output_bytes += end;
        let truncated = end < text.len();
        if truncated {
            self.output_truncated = true;
        }
        (&text[..end], truncated)
    }

    pub(crate) fn replace_output(&mut self, text: &str) {
        let was_truncated = self.output_truncated;
        self.output_pending.clear();
        let mut end = text.len().min(MAX_OUTPUT_BYTES);
        while !text.is_char_boundary(end) {
            end -= 1;
        }
        let suffix = if end < text.len() || was_truncated {
            OUTPUT_LIMIT_MESSAGE
        } else {
            ""
        };
        let mut output = String::with_capacity(end + suffix.len());
        output.push_str(&text[..end]);
        output.push_str(suffix);
        self.output_bytes = self.output_bytes.max(end);
        self.output_truncated = was_truncated || end < text.len();
        let _ = self.events.send(ExecutionEvent::ReplaceOutput(output));
    }

    pub(crate) fn clear_output(&mut self) {
        self.output_pending.clear();
        self.output_bytes = 0;
        self.output_truncated = false;
        let _ = self.events.send(ExecutionEvent::ClearOutput);
    }

    pub(crate) fn publish_robot_world(&mut self, world: RobotWorld) {
        self.flush_output();
        let _ = self.events.send(ExecutionEvent::RobotWorldChanged(world));
    }

    pub(crate) fn system_beep(&mut self) {
        let _ = self.events.send(ExecutionEvent::SystemBeep);
    }

    pub(crate) fn execution_snapshot(
        line: usize,
        column: usize,
        variables: impl IntoIterator<Item = (String, String)>,
        pause_reason: Option<DebugPauseReason>,
    ) -> DebuggerSnapshot {
        DebuggerSnapshot {
            line,
            column,
            variables: variables.into_iter().collect(),
            pause_reason,
            source: None,
        }
    }

    pub(crate) fn read_data_file(&mut self, path: &str) -> Result<Option<Vec<String>>, String> {
        let path = self.safe_data_path(path)?;
        let file = match super::open_regular_read(&path) {
            Ok(file) => file,
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(None),
            Err(error) => return Err(format!("não foi possível abrir o arquivo: {error}")),
        };
        let metadata = file
            .metadata()
            .map_err(|error| format!("não foi possível consultar o arquivo: {error}"))?;
        if metadata.len() > MAX_FILE_BYTES {
            return Err("arquivo de dados excede o limite de 1 MiB".to_owned());
        }
        let mut contents = String::with_capacity(metadata.len() as usize);
        file.take(MAX_FILE_BYTES + 1)
            .read_to_string(&mut contents)
            .map_err(|error| format!("não foi possível ler o arquivo: {error}"))?;
        if contents.len() as u64 > MAX_FILE_BYTES {
            return Err("arquivo de dados excede o limite de 1 MiB".to_owned());
        }
        Ok(Some(contents.lines().map(str::to_owned).collect()))
    }

    pub(crate) fn safe_data_path(&self, relative: &str) -> Result<PathBuf, String> {
        use crate::features::project_paths::{PathError, PathPolicy, resolve};
        resolve(self.project_root.as_deref(), relative, PathPolicy::Data)
            .map(|path| path.expect("data paths may be created"))
            .map_err(|error| match error {
                PathError::NoRoot => "abra um projeto para usar arquivos de dados".to_owned(),
                PathError::Outside => {
                    "o caminho do arquivo de dados sai da pasta do projeto".to_owned()
                }
                PathError::Io(error) => format!("caminho do arquivo inválido: {error}"),
                PathError::Invalid | PathError::Missing => "caminho do arquivo inválido".to_owned(),
            })
    }
}

#[cfg(test)]
mod tests {
    use super::{MAX_OUTPUT_BYTES, OUTPUT_LIMIT_MESSAGE, WorkerIo};
    use crate::features::execution::{ControlAction, ExecutionEvent};
    use std::sync::mpsc;

    fn worker_io() -> (WorkerIo, mpsc::Receiver<ExecutionEvent>) {
        let (events, receiver) = mpsc::sync_channel(8);
        let (_, input) = mpsc::channel();
        let (_, control) = mpsc::channel::<ControlAction>();
        (
            WorkerIo {
                events,
                input,
                control,
                pending_action: None,
                debugging: false,
                project_root: None,
                document_path: None,
                robot_world: crate::features::robot::RobotWorld::default(),
                cancellable: gtk::gio::Cancellable::new(),
                output_bytes: 0,
                output_pending: String::new(),
                output_truncated: false,
                stopped: false,
            },
            receiver,
        )
    }

    #[test]
    fn screen_replacement_does_not_reset_the_output_budget() {
        let (mut io, events) = worker_io();
        let large = "x".repeat(MAX_OUTPUT_BYTES + 1);

        assert_eq!(io.write_limited(&large).len(), MAX_OUTPUT_BYTES);
        assert!(io.output_truncated);
        io.replace_output("cursor update");
        assert!(io.output_truncated);
        assert!(io.write_limited("must stay truncated").is_empty());

        io.clear_output();

        assert!(!io.output_truncated);
        assert_eq!(io.write_limited("new output"), "new output");
        io.flush_output();
        assert!(matches!(events.try_recv(), Ok(ExecutionEvent::Output(_))));
        assert!(matches!(events.try_recv(), Ok(ExecutionEvent::Output(_))));
        assert!(matches!(
            events.try_recv(),
            Ok(ExecutionEvent::ReplaceOutput(_))
        ));
        assert!(matches!(events.try_recv(), Ok(ExecutionEvent::ClearOutput)));
        assert!(matches!(events.try_recv(), Ok(ExecutionEvent::Output(_))));
    }

    #[test]
    fn screen_output_is_limited_without_emitting_incremental_events() {
        let (mut io, events) = worker_io();
        let (accepted, truncated) = io.write_limited_for_screen("screen text");

        assert_eq!(accepted, "screen text");
        assert!(!truncated);
        assert!(events.try_recv().is_err());

        let large = "x".repeat(MAX_OUTPUT_BYTES);
        let (accepted, truncated) = io.write_limited_for_screen(&large);

        assert_eq!(accepted.len(), MAX_OUTPUT_BYTES - "screen text".len());
        assert!(truncated);
        assert!(io.output_truncated);
        assert!(events.try_recv().is_err());

        io.replace_output(accepted);

        match events.try_recv() {
            Ok(ExecutionEvent::ReplaceOutput(output)) => {
                assert!(output.ends_with(OUTPUT_LIMIT_MESSAGE));
            }
            event => panic!("expected screen replacement, got {event:?}"),
        }
    }

    #[test]
    fn replacements_keep_the_truncation_notice_after_a_partial_utf8_character() {
        let (mut io, events) = worker_io();
        let text = format!("{}é", "x".repeat(MAX_OUTPUT_BYTES - 1));

        io.replace_output(&text);
        assert_eq!(io.output_bytes, MAX_OUTPUT_BYTES - 1);
        assert!(io.output_truncated);
        assert!(matches!(
            events.try_recv(),
            Ok(ExecutionEvent::ReplaceOutput(output))
                if output.len() == MAX_OUTPUT_BYTES - 1 + OUTPUT_LIMIT_MESSAGE.len()
                    && output.ends_with(OUTPUT_LIMIT_MESSAGE)
        ));

        io.replace_output("ação");
        assert!(matches!(
            events.try_recv(),
            Ok(ExecutionEvent::ReplaceOutput(output))
                if output == format!("ação{OUTPUT_LIMIT_MESSAGE}")
        ));
    }
}
