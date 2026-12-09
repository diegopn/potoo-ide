pub(crate) const SAMPLE: &str = r#"Algoritmo InformeDeNotas
    Definir nota, suma, promedio Como Real
    Definir cantidad, aprobados Como Enteros
    Escribir "Ingrese notas de 0 a 10 (-1 para terminar):"
    Leer nota
    suma <- 0
    cantidad <- 0
    aprobados <- 0
    Mientras nota >= 0 Hacer
        Si nota <= 10 Entonces
            suma <- suma + nota
            cantidad <- cantidad + 1
            Si nota >= 7 Entonces
                aprobados <- aprobados + 1
            Fin Si
        Sino
            Escribir "Nota fuera del rango, se ignora."
        Fin Si
        Escribir "Ingrese otra nota o -1 para terminar:"
        Leer nota
    Fin Mientras
    Si cantidad > 0 Entonces
        promedio <- suma / cantidad
        Escribir "Notas válidas: ", cantidad
        Escribir "Promedio del curso: ", promedio
        Escribir "Aprobados: ", aprobados
        Si promedio >= 7 Entonces
            Escribir "El curso tiene promedio suficiente."
        Sino
            Escribir "El promedio necesita refuerzo."
        Fin Si
    Sino
        Escribir "No se ingresaron notas válidas."
    Fin Si
FinAlgoritmo
"#;

#[cfg(test)]
mod tests {
    use super::SAMPLE;
    use std::io::Cursor;

    use potoo_pseint_interpreter::run;

    fn run_sample(input: &str) -> String {
        let mut input = Cursor::new(input.as_bytes());
        let mut output = Vec::new();
        run(SAMPLE, &mut input, &mut output).expect("PSeInt sample should run");
        String::from_utf8(output).expect("PSeInt output should be UTF-8")
    }

    #[test]
    fn sample_validates_grades_and_summarizes_the_class() {
        let output = run_sample("8\n11\n6\n-1\n");

        assert!(output.contains("Notas válidas: 2"), "{output}");
        assert!(output.contains("Promedio del curso: 7"), "{output}");
        assert!(output.contains("Aprobados: 1"), "{output}");
        assert!(output.contains("Nota fuera del rango"), "{output}");
        assert!(
            output.contains("El curso tiene promedio suficiente"),
            "{output}"
        );

        let output = run_sample("4\n6\n-1\n");
        assert!(output.contains("El promedio necesita refuerzo"), "{output}");
    }

    #[test]
    fn sample_handles_a_class_without_valid_grades() {
        let output = run_sample("11\n-1\n");

        assert!(
            output.contains("No se ingresaron notas válidas"),
            "{output}"
        );
    }
}
