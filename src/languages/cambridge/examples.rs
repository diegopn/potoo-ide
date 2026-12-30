pub(crate) const SAMPLE: &str = r#"DECLARE nota : INTEGER
DECLARE soma : INTEGER
DECLARE quantidade : INTEGER
soma <- 0
quantidade <- 0
REPEAT
  OUTPUT "Informe uma nota de 0 a 10 ou -1 para terminar:"
  INPUT nota
  IF nota >= 0 AND nota <= 10 THEN
    soma <- soma + nota
    quantidade <- quantidade + 1
  ENDIF
UNTIL nota = (-1)

IF quantidade > 0 THEN
  OUTPUT "Média: ", soma / quantidade
ELSE
  OUTPUT "Nenhuma nota válida."
ENDIF
"#;

#[cfg(test)]
mod tests {
    use super::SAMPLE;
    use potoo_cambridge_pseudocode_interpreter::{check, parse};

    #[test]
    fn sample_is_valid_in_the_current_edition() {
        let program = parse(SAMPLE, super::super::EDITION).expect("sample should parse");
        check(&program).expect("sample should pass analysis");
    }

    #[test]
    fn current_guide_record_array_and_reference_syntax() {
        let source = r#"TYPE Student
DECLARE Score : INTEGER
ENDTYPE
DECLARE Students : ARRAY[1:3] OF Student
DECLARE Index : INTEGER
PROCEDURE Increment(BYREF Value : INTEGER)
  Value ← Value + 1
ENDPROCEDURE
FOR Index ← 1 TO 3
  Students[Index].Score ← Index
  CALL Increment(Students[Index].Score)
NEXT Index
OUTPUT Students[3].Score
"#;
        let program = parse(source, super::super::EDITION).expect("guide syntax should parse");
        check(&program).expect("guide syntax should pass analysis");
    }
}
