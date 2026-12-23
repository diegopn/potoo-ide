// Opt-in measurements of the local profile adapters and execution pipeline.
use gtk::gio::prelude::CancellableExt;
use std::hint::black_box;
use std::time::{Duration, Instant};

use crate::features::execution::{ControlAction, ExecutionEvent, start};
use crate::languages::project_templates::ProjectTemplate;

fn measure(mut operation: impl FnMut(), repetitions: usize) -> (u128, u128) {
    for _ in 0..2 {
        operation();
    }
    let mut samples = Vec::with_capacity(repetitions);
    for _ in 0..repetitions {
        let started = Instant::now();
        operation();
        samples.push(started.elapsed().as_micros());
    }
    samples.sort_unstable();
    (
        samples[samples.len() / 2],
        samples[(samples.len() * 95).div_ceil(100) - 1],
    )
}

fn execute_sample(template: ProjectTemplate, debugging: bool) -> String {
    let started = Instant::now();
    let program = start(
        template.sample().to_owned(),
        template.language(),
        None,
        None,
        debugging,
    );
    let mut first_step = None;
    let mut inputs = 0;
    let mut events = 0;
    loop {
        if started.elapsed() > Duration::from_secs(2) {
            let _ = program.control.send(ControlAction::Stop);
            program.cancellable.cancel();
            return "timeout".to_owned();
        }
        let event = match program.events.recv_timeout(Duration::from_millis(50)) {
            Ok(event) => event,
            Err(std::sync::mpsc::RecvTimeoutError::Timeout) => continue,
            Err(_) => return "disconnected".to_owned(),
        };
        events += 1;
        match event {
            ExecutionEvent::InputRequested(_) if inputs < 32 => {
                inputs += 1;
                let input = if template == ProjectTemplate::ApCsp {
                    "0"
                } else {
                    "-1"
                };
                let _ = program.input.send(input.to_owned());
            }
            ExecutionEvent::Debugger(_) => {
                first_step.get_or_insert(started.elapsed().as_micros());
                let _ = program.control.send(ControlAction::Continue);
            }
            ExecutionEvent::HostRequest { response, .. } => {
                let _ = response.send(Err("serviço visual indisponível na medição".to_owned()));
            }
            ExecutionEvent::AudioRequest { response, .. } => {
                let _ = response.send(Err("áudio indisponível na medição".to_owned()));
            }
            ExecutionEvent::FileSelectionRequested { .. } | ExecutionEvent::InputRequested(_) => {
                let _ = program.control.send(ControlAction::Stop);
                program.cancellable.cancel();
                return "input-limit".to_owned();
            }
            ExecutionEvent::Finished { result, stopped } => {
                let status = if stopped {
                    "stopped"
                } else if result.is_ok() {
                    "ok"
                } else {
                    "error-or-host-required"
                };
                return format!(
                    "{status},total_us={},first_step_us={first_step:?},inputs={inputs},events={events}",
                    started.elapsed().as_micros()
                );
            }
            _ => (),
        }
    }
}

#[test]
fn profile_performance_measurements() {
    if std::env::var_os("POTOO_MEASURE_PROFILES").is_none() {
        return;
    }
    for template in ProjectTemplate::ALL {
        let language = template.language();
        let source = template.sample();
        let line = (source.lines().count() / 2).max(1);
        let cursor = source.chars().count();
        let (diagnostics, diagnostics_p95) = measure(
            || {
                black_box(crate::features::diagnostics::analyze(
                    1,
                    "sample",
                    None,
                    language,
                    black_box(source),
                ));
            },
            9,
        );
        let (learning, learning_p95) = measure(
            || {
                black_box((language.profile().learning.unwrap())(
                    black_box(source),
                    line,
                    &|| false,
                ));
            },
            9,
        );
        let (completion, completion_p95) = measure(
            || {
                black_box(super::suggestions::suggestions(
                    language,
                    black_box(source),
                    cursor,
                    true,
                ));
            },
            9,
        );
        let stress = format!("{source}\n").repeat((64_000 / (source.len() + 1)).max(1));
        let (lexical, lexical_p95) = measure(
            || {
                black_box(crate::features::source::tokenize(
                    black_box(&stress),
                    &language.profile().lexer,
                ));
            },
            9,
        );
        let (large_completion, large_completion_p95) = measure(
            || {
                black_box(super::suggestions::suggestions(
                    language,
                    black_box(&stress),
                    stress.chars().count(),
                    true,
                ));
            },
            9,
        );
        let normal = execute_sample(template, false);
        let debug = execute_sample(template, true);
        eprintln!(
            "PERF|{template:?}|bytes={}|diagnostics_us={diagnostics}/{diagnostics_p95}|learning_us={learning}/{learning_p95}|completion_us={completion}/{completion_p95}|stress_bytes={}|lexical_us={lexical}/{lexical_p95}|stress_completion_us={large_completion}/{large_completion_p95}|run={normal}|debug={debug}",
            source.len(),
            stress.len()
        );
    }
}

#[test]
fn completion_large_symbol_measurements() {
    if std::env::var_os("POTOO_MEASURE_SYMBOLS").is_none() {
        return;
    }
    let language = crate::languages::model::Language::Cambridge;
    for count in [1_000, 5_000, 10_000] {
        let mut source = String::new();
        for index in 0..count {
            use std::fmt::Write;
            writeln!(source, "DECLARE variable{index} : INTEGER").unwrap();
        }
        source.push_str("variable99");
        let cursor = source.chars().count();
        let (median, p95) = measure(
            || {
                black_box(super::suggestions::suggestions(
                    language,
                    black_box(&source),
                    cursor,
                    false,
                ));
            },
            5,
        );
        eprintln!(
            "SYMBOLS|count={count}|bytes={}|median_us={median}|p95_us={p95}",
            source.len()
        );
    }
}

#[test]
fn completion_line_allocation_measurements() {
    if std::env::var_os("POTOO_MEASURE_LINE").is_none() {
        return;
    }
    for bytes in [100_000, 1_000_000, 5_000_000] {
        let line = "    escreva(\"teste\")\n";
        let source = format!("{}valor", line.repeat(bytes / line.len()));
        let cursor = source.chars().count();
        let (old, _) = measure(
            || {
                let chars: Vec<char> = black_box(&source).chars().collect();
                black_box(chars);
            },
            9,
        );
        let (new, _) = measure(
            || {
                black_box(super::suggestions::completion_line(
                    black_box(&source),
                    cursor,
                ));
            },
            9,
        );
        eprintln!(
            "LINE|bytes={}|full_chars_us={old}|line_context_us={new}",
            source.len()
        );
    }
}
