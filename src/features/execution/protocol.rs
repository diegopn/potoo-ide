use std::sync::mpsc::{Receiver, Sender};
use std::{path::PathBuf, sync::Arc};

use crate::features::media::audio::{AudioCommand, AudioResponse};
use crate::features::robot::RobotWorld;
use crate::language_api::HostValue;

pub(crate) const MAX_FILE_BYTES: u64 = 1024 * 1024;
pub(crate) const STOP_SENTINEL: &str = "__potoo_execution_stopped__";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum DiagnosticKind {
    Lexical,
    Syntax,
    Type,
    Runtime,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct ExecutionDiagnostic {
    pub(crate) kind: DiagnosticKind,
    pub(crate) message: String,
    pub(crate) location: Option<(usize, usize)>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct InputPrompt {
    pub(crate) variable_name: Option<String>,
    pub(crate) data_type: Option<String>,
    pub(crate) immediate_character: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum DebugPauseReason {
    Step,
    Pause,
    Debug,
    StaticErrorNotReached,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct DebuggerSnapshot {
    pub(crate) line: usize,
    pub(crate) column: usize,
    pub(crate) variables: Vec<(String, String)>,
    pub(crate) pause_reason: Option<DebugPauseReason>,
    pub(crate) source: Option<DebugSource>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct DebugSource {
    pub(crate) path: PathBuf,
    pub(crate) text: Arc<str>,
}

#[derive(Default)]
pub(crate) struct DebugSourceExcerpt {
    text: Option<Arc<str>>,
    line: usize,
    offset: usize,
    last_line: bool,
}

impl DebugSourceExcerpt {
    pub(crate) fn clear(&mut self) {
        *self = Self::default();
    }

    pub(crate) fn excerpt(&mut self, source: &DebugSource, line: usize) -> String {
        if !self
            .text
            .as_ref()
            .is_some_and(|text| Arc::ptr_eq(text, &source.text))
        {
            self.clear();
            self.text = Some(Arc::clone(&source.text));
        }
        let start = line.saturating_sub(3);
        while self.line < start {
            if self.last_line {
                return String::new();
            }
            match source.text[self.offset..].find('\n') {
                Some(index) => {
                    self.offset += index + 1;
                    self.line += 1;
                }
                None => {
                    self.last_line = true;
                    return String::new();
                }
            }
        }
        while self.line > start {
            self.last_line = false;
            self.offset = source.text[..self.offset - 1]
                .rfind('\n')
                .map_or(0, |index| index + 1);
            self.line -= 1;
        }
        source.text[self.offset..]
            .lines()
            .enumerate()
            .take(5)
            .map(|(index, text)| {
                let number = start + index + 1;
                let marker = if number == line { '▶' } else { ' ' };
                let text: String = text.chars().take(240).collect();
                format!("{marker} {number}  {text}")
            })
            .collect::<Vec<_>>()
            .join("\n")
    }
}

impl DebuggerSnapshot {
    pub(crate) fn with_source(mut self, path: PathBuf, text: Arc<str>) -> Self {
        self.source = Some(DebugSource { path, text });
        self
    }
}

#[derive(Debug)]
pub(crate) enum HostRequest {
    KeyboardKeyPressed(i64),
    KeyboardAnyKeyPressed,
    KeyboardReadKey,
    MouseButtonPressed(i64),
    MouseAnyButtonPressed,
    MouseReadButton,
    MousePosition,
    MouseSetCursorVisible(bool),
    GraphicsWindowIsOpen,
    JerimumPreviewStart,
    Graphics {
        function: String,
        arguments: Vec<HostValue>,
    },
}

#[derive(Debug)]
pub(crate) enum ExecutionEvent {
    Output(String),
    ReplaceOutput(String),
    ClearOutput,
    InputRequested(InputPrompt),
    InputPromptCancelled,
    FileSelectionRequested {
        extensions: Vec<String>,
        allow_all_files: bool,
    },
    HostRequest {
        request: HostRequest,
        response: Sender<Result<HostValue, String>>,
    },
    AudioRequest {
        command: AudioCommand,
        response: Sender<Result<AudioResponse, String>>,
    },
    SystemBeep,
    Debugger(DebuggerSnapshot),
    RobotWorldChanged(RobotWorld),
    LineChanged(usize),
    Finished {
        result: Result<(), Vec<ExecutionDiagnostic>>,
        stopped: bool,
    },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum ControlAction {
    Continue,
    Step,
    Stop,
}

pub(crate) struct RunningProgram {
    pub(crate) events: Receiver<ExecutionEvent>,
    pub(crate) input: Sender<String>,
    pub(crate) control: Sender<ControlAction>,
    pub(crate) cancellable: gtk::gio::Cancellable,
}

#[cfg(test)]
mod excerpt_tests {
    use super::{DebugSource, DebugSourceExcerpt};
    use std::{path::PathBuf, sync::Arc};

    fn reference(text: &str, line: usize) -> String {
        text.lines()
            .enumerate()
            .skip(line.saturating_sub(3))
            .take(5)
            .map(|(index, text)| {
                let marker = if index + 1 == line { '▶' } else { ' ' };
                let text: String = text.chars().take(240).collect();
                format!("{marker} {}  {text}", index + 1)
            })
            .collect::<Vec<_>>()
            .join("\n")
    }

    #[test]
    fn excerpts_follow_forward_and_backward_steps_and_source_changes() {
        let mut cache = DebugSourceExcerpt::default();
        for text in [
            "",
            "única linha",
            "ação\r\n\r\n🐦\nquarta\nquinta\nsexta\n",
            "x".repeat(300).as_str(),
        ] {
            let source = DebugSource {
                path: PathBuf::from("example"),
                text: Arc::from(text),
            };
            for line in [1, 4, 5, 100, 2, 6, 3, 0, usize::MAX, 4] {
                assert_eq!(cache.excerpt(&source, line), reference(text, line));
            }
        }
        cache.clear();
        assert!(cache.text.is_none());
    }
}
