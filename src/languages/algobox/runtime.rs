use std::time::{SystemTime, UNIX_EPOCH};

use crate::features::execution::HostValue;
use crate::features::execution::{
    DiagnosticKind, ExecutionDiagnostic, HostRequest, InputPrompt, STOP_SENTINEL, WorkerIo,
};
use potoo_algobox_interpreter::{self as algobox, Value};

struct AlgoBoxHost<'a> {
    io: &'a mut WorkerIo,
    random_state: u64,
    graphics_started: bool,
    formulas: Result<Option<super::formulas::Formulas>, String>,
    trace: Option<super::debug_trace::Trace>,
}

impl AlgoBoxHost<'_> {
    fn prompt(&mut self, immediate_character: bool) -> Result<String, String> {
        self.io
            .send_input_prompt(InputPrompt {
                variable_name: None,
                data_type: None,
                immediate_character,
            })
            .map(|input| input.trim_end_matches(['\r', '\n']).to_owned())
    }

    fn graphics(&mut self, function: &str, arguments: Vec<HostValue>) -> Result<(), String> {
        self.io
            .request_host(HostRequest::Graphics {
                function: function.to_owned(),
                arguments,
            })
            .map(|_| ())
    }

    fn start_graphics(&mut self) -> Result<(), String> {
        if !self.graphics_started {
            self.graphics("iniciar_modo_grafico", vec![HostValue::Logical(true)])?;
            self.graphics(
                "definir_titulo_janela",
                vec![HostValue::String("AlgoBox".to_owned())],
            )?;
            self.graphics("definir_cor", vec![HostValue::Integer(0)])?;
            self.graphics("limpar", vec![])?;
            self.graphics_started = true;
        }
        Ok(())
    }
}

impl AlgoBoxHost<'_> {
    fn confirm_visible_output(&mut self) -> Result<bool, String> {
        self.io
            .write_limited("\n1 000 affichages produits. Continuer ? [c/N] ");
        let response = self.prompt(false)?;
        Ok(matches!(
            response.trim().to_ascii_lowercase().as_str(),
            "c" | "continuer"
        ))
    }
}

impl algobox::Host for AlgoBoxHost<'_> {
    fn call_local_function(&mut self, name: &str, args: &[Value]) -> Result<Option<Value>, String> {
        if !name.eq_ignore_ascii_case("F1") && !name.eq_ignore_ascii_case("F2") {
            return Ok(None);
        }
        match &self.formulas {
            Ok(Some(formulas)) => formulas.call(name, args, self.io, 0, &std::cell::Cell::new(0)),
            Ok(None) => Ok(None),
            Err(error) => Err(error.clone()),
        }
    }

    fn input(&mut self) -> Result<String, String> {
        self.prompt(false)
    }

    fn display(&mut self, value: &Value, newline: bool) -> Result<(), String> {
        if self.should_stop() {
            return Err(STOP_SENTINEL.to_owned());
        }
        let text = value.to_string();
        if let Some(trace) = &mut self.trace {
            if trace.output(&text, self.io)? {
                return Ok(());
            }
            trace.visible_outputs += 1;
        }
        self.io.write_limited(&text);
        if newline {
            self.io.write_limited("\n");
        }
        if self
            .trace
            .as_ref()
            .is_some_and(|trace| trace.visible_outputs == 1000)
        {
            self.trace.as_mut().unwrap().visible_outputs = 0;
            if !self.confirm_visible_output()? {
                return Err("exécution arrêtée après 1 000 affichages".to_owned());
            }
        }
        Ok(())
    }

    fn confirm_continue_after_output_limit(&mut self) -> Result<bool, String> {
        if self.trace.is_some() {
            return Ok(true);
        }
        self.confirm_visible_output()
    }

    fn pause(&mut self) -> Result<(), String> {
        self.prompt(true).map(|_| ())
    }

    fn should_stop(&mut self) -> bool {
        if self.io.poll_stop() {
            self.io.stopped = true;
            true
        } else {
            false
        }
    }

    fn draw(&mut self, command: &str, args: &[Value]) -> Result<(), String> {
        self.start_graphics()?;
        if command == "EFFACER_GRAPHIQUE" {
            self.graphics("definir_cor", vec![HostValue::Integer(0)])?;
            self.graphics("limpar", vec![])?;
            return self.graphics("renderizar", vec![]);
        }
        let (shape, color) = command
            .split_once('_')
            .and_then(|_| command.rsplit_once('_'))
            .filter(|(_, suffix)| matches!(*suffix, "Rouge" | "Vert" | "Bleu" | "Blanc"))
            .unwrap_or((command, "Blanc"));
        let color = match color {
            "Rouge" => 0xffff0000u32,
            "Vert" => 0xff00ff00,
            "Bleu" => 0xff0000ff,
            _ => 0xffffffff,
        };
        self.graphics(
            "definir_cor",
            vec![HostValue::Integer(i64::from(color as i32))],
        )?;
        let coordinates = args
            .iter()
            .map(|value| match value {
                Value::Number(number) if number.is_finite() => Ok(HostValue::Real(*number)),
                _ => Err("coordenada gráfica inválida".to_owned()),
            })
            .collect::<Result<Vec<_>, _>>()?;
        let function = match (shape, coordinates.len()) {
            ("TRACER_POINT", 2) => "desenhar_ponto",
            ("TRACER_SEGMENT", 4) => "desenhar_linha",
            _ => return Err("comando gráfico AlgoBox desconhecido".to_owned()),
        };
        self.graphics(function, coordinates)?;
        self.graphics("renderizar", vec![])
    }

    fn random_integer(&mut self, lower: i64, upper: i64) -> Result<i64, String> {
        if lower > upper {
            return Err("limites aleatórios inválidos".to_owned());
        }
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
}

pub(crate) fn execute(source: &str, io: &mut WorkerIo) -> Result<(), Vec<ExecutionDiagnostic>> {
    let program = algobox::parse(source).map_err(|diagnostics| {
        diagnostics
            .into_iter()
            .map(|diagnostic| ExecutionDiagnostic {
                kind: DiagnosticKind::Syntax,
                message: diagnostic.message,
                location: Some((diagnostic.span.line, diagnostic.span.column)),
            })
            .collect::<Vec<_>>()
    })?;
    let (program, trace) = if io.debugging {
        let (instrumented, trace) =
            super::debug_trace::Trace::instrument(source).map_err(|message| {
                vec![ExecutionDiagnostic {
                    kind: DiagnosticKind::Runtime,
                    message,
                    location: None,
                }]
            })?;
        let program = algobox::parse(&instrumented).map_err(|diagnostics| {
            let message = diagnostics.first().map_or_else(
                || "Não foi possível preparar a depuração AlgoBox.".to_owned(),
                |diagnostic| trace.preparation_error(&instrumented, diagnostic),
            );
            vec![ExecutionDiagnostic {
                kind: DiagnosticKind::Runtime,
                message,
                location: None,
            }]
        })?;
        (program, Some(trace))
    } else {
        (program, None)
    };
    let seed = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|duration| duration.as_nanos() as u64)
        .unwrap_or(0x9e37_79b9_7f4a_7c15)
        | 1;
    let formulas = super::formulas::Formulas::load(io.project_root.as_deref(), io.debugging);
    let mut interpreter = algobox::Interpreter::new(AlgoBoxHost {
        io,
        random_state: seed,
        graphics_started: false,
        formulas,
        trace,
    });
    let result = interpreter.run(&program).map(|_| ());
    result.map_err(|error| {
        vec![ExecutionDiagnostic {
            kind: DiagnosticKind::Runtime,
            message: error.message,
            // Runtime errors currently have no source location.
            location: None,
        }]
    })
}

#[cfg(test)]
mod tests {
    use std::time::Duration;
    use std::{
        fs,
        path::Path,
        sync::atomic::{AtomicUsize, Ordering},
    };

    use crate::features::execution::{
        ControlAction, DiagnosticKind, ExecutionDiagnostic, ExecutionEvent, start,
    };
    use crate::languages::model::Language;

    #[test]
    fn algobox_numbered_lines_and_strings_step_without_extra_output() {
        let source = "10: VARIABLES\n20: value EST_DU_TYPE NOMBRE\n30: DEBUT_ALGORITHME\n35: // commentaire é\n\n40: value PREND_LA_VALEUR 3\n50: AFFICHER* \"https://example.test/été\"\n60: AFFICHER*value\n70: FIN_ALGORITHME\n";
        let (normal, result, _) = run(source);
        assert_eq!(result, Ok(()));
        let program = start(source.to_owned(), Language::AlgoBox, None, None, true);
        let mut output = String::new();
        let mut lines = Vec::new();
        loop {
            match program.events.recv_timeout(Duration::from_secs(5)).unwrap() {
                ExecutionEvent::Output(text) => output.push_str(&text),
                ExecutionEvent::Debugger(snapshot) => {
                    lines.push(snapshot.line);
                    program.control.send(ControlAction::Step).unwrap();
                }
                ExecutionEvent::Finished { result, stopped } => {
                    assert_eq!(result, Ok(()));
                    assert!(!stopped);
                    break;
                }
                event => panic!("Evento inesperado: {event:?}"),
            }
        }
        assert_eq!(lines, [6, 7, 8]);
        assert_eq!(output, normal);
        assert_eq!(output, "https://example.test/été\n3\n");
    }

    #[test]
    fn algobox_steps_preserve_input_graphics_shadowing_and_list_aliases() {
        use crate::features::execution::HostValue;

        let source = r#"FONCTION change(items)
VARIABLES_FONCTION
value EST_DU_TYPE NOMBRE
DEBUT_FONCTION
value PREND_LA_VALEUR 5
items[1] PREND_LA_VALEUR value
RENVOYER value
FIN_FONCTION
VARIABLES
value EST_DU_TYPE NOMBRE
items EST_DU_TYPE LISTE
counter EST_DU_TYPE NOMBRE
result EST_DU_TYPE NOMBRE
DEBUT_ALGORITHME
value PREND_LA_VALEUR 2
items[1] PREND_LA_VALEUR 1:2:3
LIRE counter
SI counter > 0 ALORS
DEBUT_SI
POUR counter ALLANT_DE 1 A 2
DEBUT_POUR
result PREND_LA_VALEUR change(items)
FIN_POUR
FIN_SI
TANT_QUE counter < 3 FAIRE
DEBUT_TANT_QUE
counter PREND_LA_VALEUR counter + 1
FIN_TANT_QUE
TRACER_POINT (1, 2)
TRACER_SEGMENT_Rouge (1, 2) -> (3, 4)
EFFACER_GRAPHIQUE
PAUSE
AFFICHER* value
AFFICHER* items
AFFICHER* result
FIN_ALGORITHME
"#;
        let mut observations = Vec::new();
        for debugging in [false, true] {
            let program = start(source.to_owned(), Language::AlgoBox, None, None, debugging);
            let mut output = String::new();
            let mut effects = Vec::new();
            let mut local_seen = false;
            let mut global_seen = false;
            loop {
                match program.events.recv_timeout(Duration::from_secs(5)).unwrap() {
                    ExecutionEvent::Output(text) => output.push_str(&text),
                    ExecutionEvent::InputRequested(prompt) => {
                        let input = if prompt.immediate_character { "" } else { "1" };
                        effects.push(format!("input:{}", prompt.immediate_character));
                        program.input.send(input.to_owned()).unwrap();
                    }
                    ExecutionEvent::HostRequest { request, response } => {
                        effects.push(format!("{request:?}"));
                        response.send(Ok(HostValue::Null)).unwrap();
                    }
                    ExecutionEvent::Debugger(snapshot) => {
                        if snapshot.line == 6 {
                            local_seen = snapshot
                                .variables
                                .iter()
                                .any(|(n, v)| n == "value" && v == "5");
                        }
                        if snapshot.line == 33 {
                            global_seen = snapshot
                                .variables
                                .iter()
                                .any(|(n, v)| n == "value" && v == "2");
                        }
                        program.control.send(ControlAction::Step).unwrap();
                    }
                    ExecutionEvent::Finished { result, stopped } => {
                        assert_eq!(result, Ok(()));
                        assert!(!stopped);
                        break;
                    }
                    event => panic!("Evento inesperado: {event:?}"),
                }
            }
            if debugging {
                assert!(local_seen && global_seen);
            }
            observations.push((output, effects));
        }
        assert_eq!(observations[0], observations[1]);
        assert_eq!(observations[0].0, "2\n[5, 2, 3]\n5\n");
    }

    #[test]
    fn algobox_trace_growth_respects_source_limit() {
        let mut source = String::from("VARIABLES\n");
        for i in 0..100 {
            source.push_str(&format!("v{i} EST_DU_TYPE NOMBRE\n"));
        }
        source.push_str("DEBUT_ALGORITHME\n");
        source.push_str(&"v0 PREND_LA_VALEUR 1\n".repeat(100));
        source.push_str("FIN_ALGORITHME\n");
        let (generated, _) = super::super::debug_trace::Trace::instrument(&source).unwrap();
        assert!(generated.len() > source.len());
        assert!(generated.len() <= 4 * 1024 * 1024);
        let large = source.replace(
            "v0 PREND_LA_VALEUR 1\n",
            &"v0 PREND_LA_VALEUR 1\n".repeat(500),
        );
        assert!(super::super::debug_trace::Trace::instrument(&large).is_err());
    }

    #[test]
    fn stepping_preserves_output_and_reports_scalar_values() {
        let source = "VARIABLES\ni EST_DU_TYPE NOMBRE\nsomme EST_DU_TYPE NOMBRE\nDEBUT_ALGORITHME\nsomme PREND_LA_VALEUR 0\nPOUR i ALLANT_DE 1 A 3\nDEBUT_POUR\n  somme PREND_LA_VALEUR somme + i\nFIN_POUR\nAFFICHER* somme\nFIN_ALGORITHME";
        let mut outputs = Vec::new();
        for debugging in [false, true] {
            let program = start(source.to_owned(), Language::AlgoBox, None, None, debugging);
            let mut output = String::new();
            let mut snapshots = Vec::new();
            loop {
                match program.events.recv_timeout(Duration::from_secs(5)).unwrap() {
                    ExecutionEvent::Output(text) => output.push_str(&text),
                    ExecutionEvent::Debugger(snapshot) => {
                        snapshots.push(snapshot);
                        program
                            .control
                            .send(crate::features::execution::ControlAction::Step)
                            .unwrap();
                    }
                    ExecutionEvent::Finished { result, stopped } => {
                        result.unwrap();
                        assert!(!stopped);
                        break;
                    }
                    event => panic!("Evento inesperado: {event:?}"),
                }
            }
            if debugging {
                assert!(
                    snapshots.iter().any(|s| s.line == 10
                        && s.variables.iter().any(|(name, value)| name
                            .eq_ignore_ascii_case("somme")
                            && value == "6")),
                    "{snapshots:?}"
                );
            } else {
                assert!(snapshots.is_empty());
            }
            outputs.push(output);
        }
        assert_eq!(outputs[0], outputs[1]);
        assert_eq!(outputs[0].trim(), "6");
    }

    fn run(source: &str) -> (String, Result<(), Vec<ExecutionDiagnostic>>, bool) {
        run_in_project(source, None)
    }

    fn run_in_project(
        source: &str,
        project: Option<&Path>,
    ) -> (String, Result<(), Vec<ExecutionDiagnostic>>, bool) {
        let program = start(
            source.to_owned(),
            Language::AlgoBox,
            None,
            project.map(Path::to_owned),
            false,
        );
        let mut output = String::new();
        loop {
            match program.events.recv_timeout(Duration::from_secs(5)).unwrap() {
                ExecutionEvent::Output(text) => output.push_str(&text),
                ExecutionEvent::Finished { result, stopped } => return (output, result, stopped),
                event => panic!("evento inesperado: {event:?}"),
            }
        }
    }

    struct Project(std::path::PathBuf);

    impl Project {
        fn new() -> Self {
            static NEXT: AtomicUsize = AtomicUsize::new(0);
            let path = std::env::temp_dir().join(format!(
                "potoo-algobox-formulas-{}-{}",
                std::process::id(),
                NEXT.fetch_add(1, Ordering::Relaxed)
            ));
            fs::create_dir(&path).unwrap();
            Self(path)
        }

        fn configure(&self, source: &str) {
            fs::write(self.0.join("algobox-formulas.algobox"), source).unwrap();
        }
    }

    impl Drop for Project {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    #[test]
    fn algobox_loops_and_local_functions_preserve_output() {
        let source = r#"FONCTION doubler(value)
VARIABLES_FONCTION
local EST_DU_TYPE NOMBRE
DEBUT_FONCTION
local PREND_LA_VALEUR value * 2
RENVOYER local
FIN_FONCTION
VARIABLES
counter EST_DU_TYPE NOMBRE
total EST_DU_TYPE NOMBRE
DEBUT_ALGORITHME
total PREND_LA_VALEUR 0
POUR counter ALLANT_DE 1 A 3
DEBUT_POUR
total PREND_LA_VALEUR total + doubler(counter)
FIN_POUR
AFFICHER* total
FIN_ALGORITHME
"#;
        let (output, result, stopped) = run(source);
        assert_eq!(output, "12\n");
        assert_eq!(result, Ok(()));
        assert!(!stopped);
    }

    #[test]
    fn algobox_reports_syntax_and_runtime_errors() {
        let (_, syntax, _) = run("VARIABLES\nDEBUT_ALGORITHME\nSI 1 = 1 ALORS\n");
        let errors = syntax.unwrap_err();
        assert_eq!(errors[0].kind, DiagnosticKind::Syntax);
        assert!(errors[0].location.is_some());

        let (_, runtime, _) = run(
            "VARIABLES\nvalue EST_DU_TYPE NOMBRE\nDEBUT_ALGORITHME\nvalue PREND_LA_VALEUR 1 / 0\nFIN_ALGORITHME\n",
        );
        let errors = runtime.unwrap_err();
        assert_eq!(errors[0].kind, DiagnosticKind::Runtime);
        assert_eq!(errors[0].location, None);
    }

    #[test]
    fn algobox_reports_unconfigured_and_invalid_formula_calls() {
        for (expression, expected) in [
            ("F1(2)", "n'est pas configurée"),
            ("F1(2, 3)", "attend 1 argument"),
            ("F1(\"texte\")", "nombre"),
            ("F2(2, 3)", "inconnue"),
        ] {
            let source = format!(
                "VARIABLES\nresult EST_DU_TYPE NOMBRE\nDEBUT_ALGORITHME\nresult PREND_LA_VALEUR {expression}\nFIN_ALGORITHME\n"
            );
            let (_, result, _) = run(&source);
            let errors = result.unwrap_err();
            assert_eq!(errors[0].kind, DiagnosticKind::Runtime);
            assert!(errors[0].message.contains(expected), "{errors:?}");
        }
    }

    #[test]
    fn algobox_named_local_function_accepts_multiple_arguments() {
        let source = r#"FONCTION F2(x, y)
VARIABLES_FONCTION
DEBUT_FONCTION
RENVOYER x + y
FIN_FONCTION
VARIABLES
result EST_DU_TYPE NOMBRE
DEBUT_ALGORITHME
result PREND_LA_VALEUR F2(4, 5)
AFFICHER* result
FIN_ALGORITHME
"#;
        let (output, result, _) = run(source);
        assert_eq!(result, Ok(()));
        assert_eq!(output, "9\n");

        let invalid = source.replace("F2(4, 5)", "F2(4)");
        let (_, result, _) = run(&invalid);
        assert!(result.unwrap_err()[0].message.contains("argument"));
    }

    #[test]
    fn algobox_project_formulas_use_native_functions() {
        let project = Project::new();
        project.configure(
            r#"FONCTION formuleF1(x)
VARIABLES_FONCTION
DEBUT_FONCTION
RENVOYER x * x
FIN_FONCTION
FONCTION formuleF2(x, y)
VARIABLES_FONCTION
DEBUT_FONCTION
RENVOYER x + y
FIN_FONCTION
VARIABLES
DEBUT_ALGORITHME
FIN_ALGORITHME
"#,
        );
        let source =
            "VARIABLES\nDEBUT_ALGORITHME\nAFFICHER* F1(3)\nAFFICHER* F2(4, 5)\nFIN_ALGORITHME\n";
        let (output, result, _) = run_in_project(source, Some(&project.0));
        assert_eq!(result, Ok(()));
        assert_eq!(output, "9\n9\n");
    }

    #[test]
    fn algobox_steps_into_project_formulas_and_nested_calls() {
        let project = Project::new();
        let formulas = r#"FONCTION formuleF1(x)
VARIABLES_FONCTION
local EST_DU_TYPE NOMBRE
DEBUT_FONCTION
local PREND_LA_VALEUR F2(x, x)
RENVOYER local
FIN_FONCTION
FONCTION formuleF2(x, y)
VARIABLES_FONCTION
DEBUT_FONCTION
RENVOYER x + y
FIN_FONCTION
VARIABLES
DEBUT_ALGORITHME
FIN_ALGORITHME
"#;
        let formulas: String = formulas
            .lines()
            .enumerate()
            .map(|(index, line)| format!("{}: {line}\n", index + 1))
            .collect();
        project.configure(&formulas);
        let source = "VARIABLES\nDEBUT_ALGORITHME\nAFFICHER* F1(4)\nFIN_ALGORITHME\n";
        let (normal, result, _) = run_in_project(source, Some(&project.0));
        assert_eq!(result, Ok(()));
        let program = start(
            source.to_owned(),
            Language::AlgoBox,
            None,
            Some(project.0.clone()),
            true,
        );
        let mut output = String::new();
        let mut external = Vec::new();
        let mut main_seen = false;
        loop {
            match program.events.recv_timeout(Duration::from_secs(5)).unwrap() {
                ExecutionEvent::Output(text) => output.push_str(&text),
                ExecutionEvent::Debugger(snapshot) => {
                    if let Some(source) = snapshot.source {
                        assert_eq!(
                            source.path,
                            fs::canonicalize(project.0.join("algobox-formulas.algobox")).unwrap()
                        );
                        assert_eq!(&*source.text, formulas);
                        if external.is_empty() {
                            project.configure("invalid after snapshot");
                        }
                        external.push((snapshot.line, snapshot.variables));
                    } else {
                        main_seen = true;
                    }
                    program.control.send(ControlAction::Step).unwrap();
                }
                ExecutionEvent::Finished { result, stopped } => {
                    assert_eq!(result, Ok(()));
                    assert!(!stopped);
                    break;
                }
                event => panic!("Evento inesperado: {event:?}"),
            }
        }
        assert!(main_seen);
        assert!(
            external.iter().any(|(line, values)| *line == 5
                && values
                    .iter()
                    .any(|(name, value)| name == "x" && value == "4")),
            "{external:?}"
        );
        assert!(
            external.iter().any(|(line, values)| *line == 11
                && values
                    .iter()
                    .any(|(name, value)| name == "y" && value == "4")),
            "{external:?}"
        );
        assert_eq!(output, normal);
        assert_eq!(output.trim(), "8");
    }

    #[test]
    fn algobox_external_formula_can_continue_or_stop() {
        let project = Project::new();
        project.configure(
            r#"FONCTION formuleF1(x)
VARIABLES_FONCTION
DEBUT_FONCTION
RENVOYER x * 2
FIN_FONCTION
VARIABLES
DEBUT_ALGORITHME
FIN_ALGORITHME
"#,
        );
        let source = "VARIABLES\nDEBUT_ALGORITHME\nAFFICHER* F1(3)\nFIN_ALGORITHME\n";
        for action in [ControlAction::Continue, ControlAction::Stop] {
            let program = start(
                source.to_owned(),
                Language::AlgoBox,
                None,
                Some(project.0.clone()),
                true,
            );
            let mut entered = false;
            let mut output = String::new();
            loop {
                match program.events.recv_timeout(Duration::from_secs(5)).unwrap() {
                    ExecutionEvent::Output(text) => output.push_str(&text),
                    ExecutionEvent::Debugger(snapshot) if snapshot.source.is_some() => {
                        assert!(!entered, "pausa após continuar");
                        entered = true;
                        program.control.send(action).unwrap();
                    }
                    ExecutionEvent::Debugger(_) => {
                        assert!(!entered);
                        program.control.send(ControlAction::Step).unwrap();
                    }
                    ExecutionEvent::Finished { result, stopped } => {
                        assert!(entered);
                        assert_eq!(stopped, action == ControlAction::Stop);
                        if action == ControlAction::Continue {
                            assert_eq!(result, Ok(()));
                            assert_eq!(output.trim(), "6");
                        }
                        break;
                    }
                    event => panic!("Evento inesperado: {event:?}"),
                }
            }
        }
    }

    #[test]
    fn algobox_project_formula_errors_and_recursion_are_bounded() {
        let project = Project::new();
        let source = "VARIABLES\nDEBUT_ALGORITHME\nAFFICHER* F1(3)\nFIN_ALGORITHME\n";
        assert!(run_in_project(source, Some(&project.0)).1.is_err());

        project.configure("invalid");
        assert!(run_in_project(source, Some(&project.0)).1.is_err());
        let ordinary = "VARIABLES\nDEBUT_ALGORITHME\nAFFICHER* 1\nFIN_ALGORITHME\n";
        assert_eq!(run_in_project(ordinary, Some(&project.0)).1, Ok(()));

        project.configure(&" ".repeat(64 * 1024 + 1));
        let errors = run_in_project(source, Some(&project.0)).1.unwrap_err();
        assert!(errors[0].message.contains("limite de tamanho"));

        project.configure(
            r#"FONCTION formuleF1(x)
VARIABLES_FONCTION
DEBUT_FONCTION
RENVOYER F1(x)
FIN_FONCTION
VARIABLES
DEBUT_ALGORITHME
FIN_ALGORITHME
"#,
        );
        let (_, result, _) = run_in_project(source, Some(&project.0));
        assert!(
            result.unwrap_err()[0]
                .message
                .contains("limite de chamadas")
        );
    }

    #[cfg(unix)]
    #[test]
    fn algobox_formula_file_cannot_escape_project() {
        use std::os::unix::fs::symlink;

        let project = Project::new();
        let outside = Project::new();
        outside.configure("VARIABLES\nDEBUT_ALGORITHME\nFIN_ALGORITHME\n");
        symlink(
            outside.0.join("algobox-formulas.algobox"),
            project.0.join("algobox-formulas.algobox"),
        )
        .unwrap();
        let source = "VARIABLES\nDEBUT_ALGORITHME\nAFFICHER* F1(3)\nFIN_ALGORITHME\n";
        let (_, result, _) = run_in_project(source, Some(&project.0));
        assert!(result.unwrap_err()[0].message.contains("fora do projeto"));
    }

    #[test]
    fn algobox_stop_interrupts_loop() {
        let source = format!(
            "VARIABLES\nDEBUT_ALGORITHME\nTANT_QUE VRAI FAIRE\nDEBUT_TANT_QUE\nAFFICHER \"{}\"\nFIN_TANT_QUE\nFIN_ALGORITHME\n",
            "x".repeat(4096)
        );
        let program = start(source, Language::AlgoBox, None, None, false);
        assert!(matches!(
            program.events.recv_timeout(Duration::from_secs(5)).unwrap(),
            ExecutionEvent::Output(_)
        ));
        program.control.send(ControlAction::Stop).unwrap();
        loop {
            match program.events.recv_timeout(Duration::from_secs(5)).unwrap() {
                ExecutionEvent::Output(_) | ExecutionEvent::InputRequested(_) => {}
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
