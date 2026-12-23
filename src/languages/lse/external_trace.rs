use std::path::PathBuf;
use std::sync::Arc;

use potoo_lse_interpreter::StoredValue;

use crate::features::execution::WorkerIo;

use super::debug_trace::Trace;

#[derive(Default)]
pub(super) struct ExternalTraces {
    sources: Vec<(Trace, Arc<str>)>,
    active: Option<usize>,
    main_source: String,
    used_prefixes: Vec<String>,
}

impl ExternalTraces {
    pub(super) fn new(main_source: &str) -> Self {
        Self {
            main_source: main_source.to_owned(),
            ..Self::default()
        }
    }

    pub(super) fn instrument(&mut self, path: PathBuf, source: String) -> Result<String, String> {
        // Bound retained snapshots and prevent user text from impersonating
        // a trace marker from another source.
        if self.sources.len() >= 128 || source.len() > 256 * 1024 {
            return Err("O programa excede o limite da depuração LSE.".to_owned());
        }
        if source.contains("__potoo_lse_trace_")
            || self
                .used_prefixes
                .iter()
                .any(|prefix| source.contains(prefix))
        {
            return Err("Não foi possível preparar a depuração LSE.".to_owned());
        }
        let prefix = (0..1024)
            .map(|index| format!("__potoo_lse_external_{index}_"))
            .find(|prefix| {
                !source.contains(prefix)
                    && !self.main_source.contains(prefix)
                    && self.sources.iter().all(|(_, text)| !text.contains(prefix))
                    && !self.used_prefixes.iter().any(|used| used == prefix)
            })
            .ok_or("Não foi possível preparar a depuração LSE.")?;
        let (program, trace) = Trace::instrument_with_prefix(&source, &prefix)?;
        let text: Arc<str> = Arc::from(source);
        self.used_prefixes.push(prefix);
        self.sources
            .push((trace.with_source(path, Arc::clone(&text)), text));
        Ok(program)
    }

    pub(super) fn output(&mut self, text: &str, io: &mut WorkerIo) -> Result<bool, String> {
        for (index, (trace, _)) in self.sources.iter_mut().enumerate() {
            if trace.matches_prefix(text) {
                self.active = Some(index);
                return trace.output(text, io);
            }
        }
        self.active = None;
        Ok(false)
    }

    pub(super) fn take_newline(&mut self) -> bool {
        self.active
            .is_some_and(|index| std::mem::take(&mut self.sources[index].0.skip_newline))
    }

    pub(super) fn store(
        &mut self,
        file: &str,
        key: f64,
        value: &StoredValue,
    ) -> Result<bool, String> {
        for (trace, _) in &mut self.sources {
            if trace.store(file, key, value)? {
                return Ok(true);
            }
        }
        Ok(false)
    }
}

#[cfg(test)]
mod tests {
    use std::fs;
    use std::path::PathBuf;
    use std::sync::atomic::{AtomicUsize, Ordering};
    use std::time::Duration;

    use crate::features::execution::{ControlAction, ExecutionEvent, start};
    use crate::languages::model::Language;

    struct Project(PathBuf);

    impl Project {
        fn new() -> Self {
            static NEXT: AtomicUsize = AtomicUsize::new(0);
            let path = std::env::temp_dir().join(format!(
                "potoo-lse-external-{}-{}",
                std::process::id(),
                NEXT.fetch_add(1, Ordering::Relaxed)
            ));
            fs::create_dir(&path).unwrap();
            fs::write(
                path.join("fact.lse"),
                "* Factorial\n\n100 PROCEDURE &FACT(N) LOCAL N\n110 SI N = 0 ALORS RESULTAT 1 SINON RESULTAT N * &FACT(N - 1)\n120 RETOUR\n",
            ).unwrap();
            Self(path)
        }
    }

    impl Drop for Project {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    #[test]
    fn external_recursion_preserves_source_lines_and_output() {
        let project = Project::new();
        let source = "10 X <- &FACT(4)\n20 AFFICHER X\n30 TERMINER";
        let mut outputs = Vec::new();
        for debugging in [false, true] {
            let program = start(
                source.to_owned(),
                Language::Lse,
                None,
                Some(project.0.clone()),
                debugging,
            );
            let mut output = String::new();
            let mut external_steps = 0;
            loop {
                match program
                    .events
                    .recv_timeout(Duration::from_secs(10))
                    .unwrap()
                {
                    ExecutionEvent::Output(text) => output.push_str(&text),
                    ExecutionEvent::Debugger(snapshot) => {
                        if let Some(source) = snapshot.source {
                            assert_eq!(
                                source.path,
                                fs::canonicalize(project.0.join("fact.lse")).unwrap()
                            );
                            assert!(source.text.lines().nth(snapshot.line - 1).is_some());
                            assert_eq!(snapshot.line, 4);
                            external_steps += 1;
                        }
                        program.control.send(ControlAction::Step).unwrap();
                    }
                    ExecutionEvent::Finished { result, stopped } => {
                        result.unwrap();
                        assert!(!stopped);
                        break;
                    }
                    event => panic!("evento inesperado: {event:?}"),
                }
            }
            assert_eq!(external_steps, if debugging { 5 } else { 0 });
            outputs.push(output);
        }
        assert_eq!(outputs[0], outputs[1]);
        assert_eq!(outputs[0].trim(), "24");
    }

    #[test]
    fn stop_in_external_procedure() {
        let project = Project::new();
        let program = start(
            "10 X <- &FACT(4)\n20 AFFICHER X".to_owned(),
            Language::Lse,
            None,
            Some(project.0.clone()),
            true,
        );
        loop {
            match program
                .events
                .recv_timeout(Duration::from_secs(10))
                .unwrap()
            {
                ExecutionEvent::Debugger(snapshot) if snapshot.source.is_some() => {
                    program.control.send(ControlAction::Stop).unwrap();
                }
                ExecutionEvent::Debugger(_) => program.control.send(ControlAction::Step).unwrap(),
                ExecutionEvent::Finished { result, stopped } => {
                    assert!(result.is_ok());
                    assert!(stopped);
                    break;
                }
                event => panic!("evento inesperado: {event:?}"),
            }
        }
    }
}
