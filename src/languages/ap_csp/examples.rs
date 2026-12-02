pub(crate) const SAMPLE: &str = r#"DISPLAY("Informe notas de 0 a 10. Use -1 para terminar.")
notas ← []
encerrar ← false
REPEAT UNTIL (encerrar = true) {
  nota ← INPUT()
  IF (nota = -1) {
    encerrar ← true
  } ELSE {
    IF (nota >= 0 AND nota <= 10) {
      APPEND(notas, nota)
      DISPLAY("Nota registrada.")
    } ELSE {
      DISPLAY("Nota inválida; ignorada.")
    }
  }
}

soma ← 0
aprovados ← 0
FOR EACH notaAtual IN notas {
  soma ← soma + notaAtual
  IF (notaAtual >= 7) {
    aprovados ← aprovados + 1
  }
}

IF (LENGTH(notas) > 0) {
  media ← soma / LENGTH(notas)
  DISPLAY("Notas válidas:")
  DISPLAY(LENGTH(notas))
  DISPLAY("Média da turma:")
  DISPLAY(media)
  DISPLAY("Aprovados:")
  DISPLAY(aprovados)
  IF (media >= 7) {
    DISPLAY("Turma aprovada")
  } ELSE {
    DISPLAY("Turma precisa de reforço")
  }
} ELSE {
  DISPLAY("Nenhuma nota válida foi informada")
}
"#;

#[cfg(test)]
mod tests {
    use super::SAMPLE;
    use std::collections::VecDeque;

    use potoo_ap_csp_pseudocode_interpreter::{Host, Interpreter, Value, check, parse};

    #[derive(Default)]
    struct SampleHost {
        input: VecDeque<Value>,
        output: Vec<String>,
    }

    impl Host for SampleHost {
        fn input(&mut self) -> Result<Value, String> {
            self.input
                .pop_front()
                .ok_or_else(|| "sample requested unexpected input".to_owned())
        }

        fn display(&mut self, value: &Value) -> Result<(), String> {
            self.output.push(value.to_string());
            Ok(())
        }

        fn random_integer(&mut self, lower: i64, _upper: i64) -> Result<i64, String> {
            Ok(lower)
        }
    }

    fn run_sample(grades: &[f64]) -> Vec<String> {
        let program = parse(SAMPLE).expect("AP CSP sample should parse");
        let checked = check(program).expect("AP CSP sample should typecheck");
        let host = SampleHost {
            input: grades.iter().copied().map(Value::Number).collect(),
            output: Vec::new(),
        };
        let mut interpreter = Interpreter::new(host);
        interpreter.run(&checked).expect("AP CSP sample should run");
        interpreter.host().output.clone()
    }

    #[test]
    fn sample_uses_a_list_to_summarize_and_classify_entered_grades() {
        let output = run_sample(&[8.0, 11.0, 6.0, -1.0]);

        assert!(
            output.iter().any(|item| item.contains("Notas válidas:")),
            "{output:?}"
        );
        assert!(output.iter().any(|item| item == "2"), "{output:?}");
        assert!(
            output.iter().any(|item| item.contains("Média da turma:")),
            "{output:?}"
        );
        assert!(output.iter().any(|item| item == "7"), "{output:?}");
        assert!(
            output.iter().any(|item| item.contains("Aprovados:")),
            "{output:?}"
        );
        assert!(output.iter().any(|item| item == "1"), "{output:?}");
        assert!(
            output.iter().any(|item| item.contains("Turma aprovada")),
            "{output:?}"
        );
        assert!(
            output
                .iter()
                .any(|item| item.contains("Nota inválida; ignorada.")),
            "{output:?}"
        );

        let output = run_sample(&[4.0, 6.0, -1.0]);
        assert!(
            output
                .iter()
                .any(|item| item.contains("Turma precisa de reforço")),
            "{output:?}"
        );
    }

    #[test]
    fn sample_handles_no_valid_grades() {
        let output = run_sample(&[-1.0]);

        assert!(
            output
                .iter()
                .any(|item| item.contains("Nenhuma nota válida foi informada")),
            "{output:?}"
        );
    }
}
