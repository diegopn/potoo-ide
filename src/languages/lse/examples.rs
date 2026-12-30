pub(crate) const SAMPLE: &str = r#"10 S <- 0
20 N <- 0
30 AFFICHER 'Entrez une note (ou -1 pour terminer) : '
40 LIRE X
50 SI X = (-1) ALORS ALLER EN 100
60 SI X < 0 OU X > 10 ALORS ALLER EN 40
70 S <- S + X
80 N <- N + 1
90 ALLER EN 30
100 SI N = 0 ALORS ALLER EN 130
110 AFFICHER 'Moyenne : ', S / N
120 ALLER EN 140
130 AFFICHER 'Aucune note valide'
140 TERMINER
"#;

#[cfg(test)]
mod tests {
    use std::collections::VecDeque;

    use potoo_lse_interpreter::{Host, Interpreter, parse};

    struct SampleHost {
        input: VecDeque<String>,
        output: String,
    }

    impl Host for SampleHost {
        fn input(&mut self) -> Result<String, String> {
            self.input
                .pop_front()
                .ok_or_else(|| "entrada inesperada".into())
        }
        fn output(&mut self, text: &str) -> Result<(), String> {
            self.output.push_str(text);
            Ok(())
        }
        fn newline(&mut self, count: usize) -> Result<(), String> {
            self.output.push_str(&"\n".repeat(count));
            Ok(())
        }
        fn pause(&mut self, _: i64) -> Result<(), String> {
            Ok(())
        }
        fn date_time(&mut self) -> Result<String, String> {
            Ok(String::new())
        }
        fn random_unit(&mut self) -> Result<f64, String> {
            Ok(0.5)
        }
    }

    #[test]
    fn sample_summarizes_valid_grades() {
        let program = parse(super::SAMPLE).expect("exemplo válido");
        let host = SampleHost {
            input: ["8", "12", "6", "-1"]
                .into_iter()
                .map(str::to_owned)
                .collect(),
            output: String::new(),
        };
        let mut interpreter = Interpreter::new(host);
        interpreter.run(&program).expect("execução válida");
        assert!(interpreter.host().output.contains("Moyenne : 7"));
    }
}
