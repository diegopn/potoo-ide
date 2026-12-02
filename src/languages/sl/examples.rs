pub(crate) const SAMPLE: &str = r#"programa media_notas
var
nota: numerico
suma: numerico
cantidad: numerico
promedio: numerico
inicio
suma = 0
cantidad = 0
imprimir("Ingrese una nota o -1 para terminar:")
leer(nota)
mientras nota >= 0 {
    suma = suma + nota
    cantidad = cantidad + 1
    imprimir("Ingrese otra nota o -1 para terminar:")
    leer(nota)
}
si cantidad > 0 {
    promedio = suma / cantidad
    imprimir("Cantidad de notas: ", cantidad)
    imprimir("Promedio: ", promedio)
    si promedio >= 7 {
        imprimir("Resultado: aprobado")
    }
    sino {
        imprimir("Resultado: sigue practicando")
    }
}
sino {
    imprimir("No se ingresaron notas.")
}
fin
"#;

#[cfg(test)]
mod tests {
    use super::SAMPLE;
    use potoo_sl_interpreter::{Host, Interpreter, parse};
    use std::collections::VecDeque;

    #[derive(Default)]
    struct SampleHost {
        input: VecDeque<String>,
        output: String,
    }

    impl Host for SampleHost {
        fn input(&mut self) -> Result<String, String> {
            self.input
                .pop_front()
                .ok_or_else(|| "sample requested unexpected input".to_owned())
        }

        fn output(&mut self, text: &str) -> Result<(), String> {
            self.output.push_str(text);
            Ok(())
        }
    }

    fn run_sample(input: &[&str]) -> String {
        let program = parse(SAMPLE).expect("SL sample should parse");
        let host = SampleHost {
            input: input.iter().map(|value| (*value).to_owned()).collect(),
            output: String::new(),
        };
        let mut interpreter = Interpreter::new(host);
        interpreter.run(&program).expect("SL sample should run");
        interpreter.host().output.clone()
    }

    #[test]
    fn sample_calculates_the_average_and_classifies_both_results() {
        let output = run_sample(&["8", "6", "-1"]);

        assert!(output.contains("Promedio"));
        assert!(output.contains("7"));
        assert!(output.contains("aprobado"));

        let output = run_sample(&["4", "6", "-1"]);
        assert!(output.contains("sigue practicando"));
    }

    #[test]
    fn sample_handles_no_entered_grades() {
        let output = run_sample(&["-1"]);

        assert!(output.contains("No se ingresaron notas"));
    }
}
