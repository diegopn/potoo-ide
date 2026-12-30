use std::sync::Arc;
use std::time::Duration;

use crate::features::execution::{
    ControlAction, DebugPauseReason, DebuggerSnapshot, DiagnosticKind, ExecutionDiagnostic,
    InputPrompt, WorkerIo,
};
use potoo_gportugol_interpreter as gportugol;

impl gportugol::RuntimeIo for WorkerIo {
    fn write(&mut self, text: &str) {
        self.write_limited(text);
    }

    fn read_line(&mut self, prompt: &gportugol::InputPrompt) -> Result<String, String> {
        self.send_input_prompt(gportugol_input_prompt(prompt))
    }

    fn read_line_with_timeout(
        &mut self,
        prompt: &gportugol::InputPrompt,
        timeout: Duration,
    ) -> Result<String, String> {
        self.send_input_prompt_with_timeout(gportugol_input_prompt(prompt), Some(timeout))
    }

    fn wait(&mut self, duration: Duration) -> Result<(), String> {
        let started = std::time::Instant::now();
        loop {
            if gportugol::RuntimeIo::should_stop(self) {
                return Err(crate::features::execution::STOP_SENTINEL.to_owned());
            }
            let remaining = duration.saturating_sub(started.elapsed());
            if remaining.is_zero() {
                return Ok(());
            }
            std::thread::sleep(remaining.min(Duration::from_millis(40)));
        }
    }

    fn should_stop(&mut self) -> bool {
        if self.poll_stop() {
            self.stopped = true;
            true
        } else {
            false
        }
    }

    fn is_debugging(&self) -> bool {
        self.debugging
    }

    fn on_execution_event(
        &mut self,
        event: &gportugol::ExecutionEvent,
    ) -> Result<gportugol::ControlAction, String> {
        let action = self.await_action(snapshot(event))?;
        Ok(control_action(self, action))
    }
}

fn snapshot(event: &gportugol::ExecutionEvent) -> DebuggerSnapshot {
    let reason = event.pause_reason.map(|reason| match reason {
        gportugol::PauseReason::Debugger => DebugPauseReason::Debug,
        gportugol::PauseReason::Step => DebugPauseReason::Step,
    });
    WorkerIo::execution_snapshot(
        event.location.line,
        event.location.column,
        event
            .variables
            .iter()
            .map(|variable| (variable.name.clone(), variable.value.clone())),
        reason,
    )
}

fn control_action(io: &mut WorkerIo, action: ControlAction) -> gportugol::ControlAction {
    match action {
        ControlAction::Continue => {
            io.debugging = false;
            gportugol::ControlAction::Continue
        }
        ControlAction::Step => gportugol::ControlAction::Step,
        ControlAction::Stop => gportugol::ControlAction::Stop,
    }
}

// Events carry source-local offsets. The map translates them to a combined
// index for coordinate validation, preserving BOM byte lengths.
struct SourceMap<'a> {
    ranges: Vec<SourceRange<'a>>,
}

struct SourceRange<'a> {
    start: usize,
    text: &'a str,
    line_starts: Vec<usize>,
    external: Option<(&'a std::path::Path, Arc<str>)>,
}

impl<'a> SourceMap<'a> {
    fn new(main: &'a str, sources: &'a [super::project_sources::FunctionSource]) -> Self {
        let mut ranges = Vec::with_capacity(sources.len() + 1);
        let mut start = 0;
        for (text, external) in std::iter::once((main, None)).chain(sources.iter().map(|file| {
            (
                file.text.as_str(),
                Some((file.path.as_path(), Arc::<str>::from(file.text.as_str()))),
            )
        })) {
            let mut line_starts = vec![0];
            let mut bytes = text.bytes().enumerate().peekable();
            while let Some((offset, byte)) = bytes.next() {
                if byte == b'\r' {
                    let end = if bytes.peek().is_some_and(|(_, next)| *next == b'\n') {
                        bytes.next().unwrap().0 + 1
                    } else {
                        offset + 1
                    };
                    line_starts.push(end);
                } else if byte == b'\n' {
                    line_starts.push(offset + 1);
                }
            }
            ranges.push(SourceRange {
                start,
                text,
                line_starts,
                external,
            });
            start += text.len() + 1;
        }
        Self { ranges }
    }

    fn locate(&self, location: gportugol::SourceLocation) -> Option<&SourceRange<'a>> {
        let index = self
            .ranges
            .partition_point(|range| range.start <= location.byte_offset);
        let range = self.ranges.get(index.checked_sub(1)?)?;
        let offset = location.byte_offset.checked_sub(range.start)?;
        // Separators and end positions do not identify a statement.
        if offset >= range.text.len() || !range.text.is_char_boundary(offset) {
            return None;
        }
        let line = range.line_starts.partition_point(|start| *start <= offset);
        let start = *range.line_starts.get(line.checked_sub(1)?)?;
        let content_start = if start == 0 && range.text.starts_with('\u{feff}') {
            3
        } else {
            start
        };
        let column = range.text.get(content_start..offset)?.chars().count() + 1;
        (line == location.line && column == location.column).then_some(range)
    }
}

struct ComposedIo<'a, 'b> {
    io: &'a mut WorkerIo,
    sources: SourceMap<'b>,
}

impl gportugol::RuntimeIo for ComposedIo<'_, '_> {
    fn write(&mut self, text: &str) {
        gportugol::RuntimeIo::write(self.io, text);
    }

    fn read_line(&mut self, prompt: &gportugol::InputPrompt) -> Result<String, String> {
        gportugol::RuntimeIo::read_line(self.io, prompt)
    }

    fn read_line_with_timeout(
        &mut self,
        prompt: &gportugol::InputPrompt,
        timeout: Duration,
    ) -> Result<String, String> {
        gportugol::RuntimeIo::read_line_with_timeout(self.io, prompt, timeout)
    }

    fn wait(&mut self, duration: Duration) -> Result<(), String> {
        gportugol::RuntimeIo::wait(self.io, duration)
    }

    fn should_stop(&mut self) -> bool {
        gportugol::RuntimeIo::should_stop(self.io)
    }

    fn is_debugging(&self) -> bool {
        self.io.debugging
    }

    fn on_execution_event_with_source(
        &mut self,
        source_index: usize,
        event: &gportugol::ExecutionEvent,
    ) -> Result<gportugol::ControlAction, String> {
        let range = self
            .sources
            .ranges
            .get(source_index)
            .filter(|range| event.location.byte_offset < range.text.len())
            .and_then(|range| {
                let location = gportugol::SourceLocation {
                    byte_offset: range.start.checked_add(event.location.byte_offset)?,
                    ..event.location
                };
                self.sources.locate(location)
            })
            .ok_or_else(|| "origem da instrução de depuração indisponível".to_owned())?;
        let mut snapshot = snapshot(event);
        if let Some((path, text)) = &range.external {
            snapshot = snapshot.with_source(path.to_path_buf(), Arc::clone(text));
        }
        let action = self.io.await_action(snapshot)?;
        Ok(control_action(self.io, action))
    }
}

fn gportugol_input_prompt(prompt: &gportugol::InputPrompt) -> InputPrompt {
    InputPrompt {
        variable_name: None,
        data_type: Some(
            match prompt.data_type {
                gportugol::DataType::Integer => "inteiro",
                gportugol::DataType::Real => "real",
                gportugol::DataType::Character => "caractere",
                gportugol::DataType::Literal => "literal",
                gportugol::DataType::Logical => "lógico",
            }
            .to_owned(),
        ),
        immediate_character: false,
    }
}

fn convert_gportugol_diagnostics(
    diagnostics: Vec<gportugol::Diagnostic>,
) -> Vec<ExecutionDiagnostic> {
    diagnostics
        .into_iter()
        .map(|diagnostic| ExecutionDiagnostic {
            kind: match diagnostic.kind {
                gportugol::DiagnosticKind::Lexical => DiagnosticKind::Lexical,
                gportugol::DiagnosticKind::Syntax => DiagnosticKind::Syntax,
                gportugol::DiagnosticKind::Type => DiagnosticKind::Type,
                gportugol::DiagnosticKind::Runtime => DiagnosticKind::Runtime,
            },
            message: diagnostic.message,
            location: Some((diagnostic.span.start.line, diagnostic.span.start.column)),
        })
        .collect()
}

pub(crate) fn execute(source: &str, io: &mut WorkerIo) -> Result<(), Vec<ExecutionDiagnostic>> {
    let root = io.project_root.clone();
    let document = io.document_path.clone();
    let sources =
        super::project_sources::load(root.as_deref(), document.as_deref(), &mut || io.poll_stop())
            .map_err(|message| {
                vec![ExecutionDiagnostic {
                    kind: DiagnosticKind::Runtime,
                    message,
                    location: None,
                }]
            })?;
    if sources.is_empty() {
        return gportugol::execute(source, io)
            .map(|_| ())
            .map_err(convert_gportugol_diagnostics);
    }

    let modules = sources
        .iter()
        .map(|file| file.text.as_str())
        .collect::<Vec<_>>();
    let result = if io.debugging {
        let sources = SourceMap::new(source, &sources);
        gportugol::execute_with_sources(source, &modules, &mut ComposedIo { io, sources })
    } else {
        gportugol::execute_with_sources(source, &modules, io)
    };
    result.map(|_| ()).map_err(|diagnostics| {
        diagnostics
            .into_iter()
            .map(|diagnostic| super::project_sources::source_diagnostic(diagnostic, &sources))
            .collect()
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;

    #[test]
    fn external_debug_events_use_local_offsets_with_bom_and_unicode() {
        #[derive(Default)]
        struct Events(Vec<(usize, usize, usize, usize)>);

        impl gportugol::RuntimeIo for Events {
            fn write(&mut self, _: &str) {}

            fn read_line(&mut self, _: &gportugol::InputPrompt) -> Result<String, String> {
                Err("Entrada indisponível.".to_owned())
            }

            fn is_debugging(&self) -> bool {
                true
            }

            fn on_execution_event_with_source(
                &mut self,
                source_index: usize,
                event: &gportugol::ExecutionEvent,
            ) -> Result<gportugol::ControlAction, String> {
                self.0.push((
                    source_index,
                    event.location.byte_offset,
                    event.location.line,
                    event.location.column,
                ));
                Ok(gportugol::ControlAction::Step)
            }
        }

        let main = "algoritmo principal; início imprima(valor()); fim";
        let external = "\u{feff}// ação\r\nfunção valor(): inteiro início\r\n  retorne 7;\r\nfim";
        let mut events = Events::default();
        gportugol::execute_with_sources(main, &[external], &mut events).unwrap();
        let offset = external.find("retorne").unwrap();
        assert!(events.0.contains(&(1, offset, 3, 3)), "{:?}", events.0);
    }

    #[test]
    fn source_map_rejects_separators_invalid_offsets_and_inconsistent_coordinates() {
        let main = "á\r\nx";
        let sources = vec![
            super::super::project_sources::FunctionSource {
                path: PathBuf::from("a.gpt"),
                text: "\u{feff}é\r\nx".to_owned(),
            },
            super::super::project_sources::FunctionSource {
                path: PathBuf::from("b.gpt"),
                text: "é\r\nx".to_owned(),
            },
        ];
        let map = SourceMap::new(main, &sources);
        let location = |byte_offset, line, column| gportugol::SourceLocation {
            byte_offset,
            line,
            column,
        };
        assert!(map.locate(location(0, 1, 1)).unwrap().external.is_none());
        assert!(map.locate(location(1, 1, 1)).is_none());
        assert!(map.locate(location(main.len(), 2, 2)).is_none());
        let start_a = main.len() + 1;
        let start_b = start_a + sources[0].text.len() + 1;
        assert!(map.locate(location(start_a + 4, 1, 1)).is_none());
        assert_eq!(
            map.locate(location(start_a + 3, 1, 1))
                .unwrap()
                .external
                .as_ref()
                .unwrap()
                .0,
            PathBuf::from("a.gpt")
        );
        assert_eq!(
            map.locate(location(start_b + 4, 2, 1))
                .unwrap()
                .external
                .as_ref()
                .unwrap()
                .0,
            PathBuf::from("b.gpt")
        );
        assert!(map.locate(location(start_b + 4, 1, 1)).is_none());
        assert!(map.locate(location(usize::MAX, 1, 1)).is_none());
    }
}
