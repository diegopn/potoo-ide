pub(crate) const SAMPLE: &str = r#"VARIABLES
nombreSaisi EST_DU_TYPE NOMBRE
somme EST_DU_TYPE NOMBRE
indice EST_DU_TYPE NOMBRE
DEBUT_ALGORITHME
AFFICHER* "Entrez un nombre positif :"
LIRE nombreSaisi
somme PREND_LA_VALEUR 0
POUR indice ALLANT_DE 1 A nombreSaisi
DEBUT_POUR
  somme PREND_LA_VALEUR somme + indice
FIN_POUR
AFFICHER* "Somme :"
AFFICHER* somme
FIN_ALGORITHME
"#;

#[cfg(test)]
mod tests {
    use super::SAMPLE;
    use potoo_algobox_interpreter::{Host, Interpreter, Value, parse};

    #[derive(Default)]
    struct SampleHost {
        output: Vec<String>,
    }

    impl Host for SampleHost {
        fn input(&mut self) -> Result<String, String> {
            Ok("5".to_owned())
        }

        fn display(&mut self, value: &Value, _newline: bool) -> Result<(), String> {
            self.output.push(value.to_string());
            Ok(())
        }

        fn draw(&mut self, _command: &str, _args: &[Value]) -> Result<(), String> {
            Ok(())
        }

        fn random_integer(&mut self, lower: i64, _upper: i64) -> Result<i64, String> {
            Ok(lower)
        }
    }

    #[test]
    fn sample_reads_and_sums_numbers() {
        let program = parse(SAMPLE).expect("valid sample");
        let mut interpreter = Interpreter::new(SampleHost::default());
        interpreter.run(&program).expect("sample runs");
        assert_eq!(
            interpreter.host().output.last().map(String::as_str),
            Some("15")
        );
    }
}
