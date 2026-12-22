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
UNTIL nota = -1

IF quantidade > 0 THEN
  OUTPUT "Média: ", soma / quantidade
ELSE
  OUTPUT "Nenhuma nota válida."
ENDIF
"#;

#[cfg(test)]
mod tests {
    use super::SAMPLE;
    use potoo_cambridge_pseudocode_interpreter::{Edition, check, parse};

    #[test]
    fn sample_is_valid_in_both_editions() {
        for edition in [Edition::Cambridge2026, Edition::Cambridge2027To2029] {
            let program = parse(SAMPLE, edition).expect("sample should parse");
            check(&program).expect("sample should pass analysis");
        }
    }
}
