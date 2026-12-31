pub(crate) const SAMPLE: &str = r#"// Leve o robô até o ponto verde.
DISPLAY("Missão: chegue ao ponto verde!")
DISPLAY("Digite 1 para avançar, 2 para virar à esquerda,")
DISPLAY("3 para virar à direita ou 0 para sair.")

// A grade começa na linha 5, coluna 1.
// Direções: 0 = norte, 1 = leste, 2 = sul, 3 = oeste.
linha ← 5
coluna ← 1
direcao ← 0
passos ← 0
terminou ← false

REPEAT UNTIL (terminou) {
  DISPLAY("Linha:")
  DISPLAY(linha)
  DISPLAY("Coluna:")
  DISPLAY(coluna)
  DISPLAY("Passos:")
  DISPLAY(passos)
  DISPLAY("Sua escolha:")
  escolha ← INPUT()

  IF (escolha = 0) {
    terminou ← true
    DISPLAY("Jogo encerrado.")
  } ELSE {
    IF (escolha = 1) {
      IF (CAN_MOVE("forward")) {
        MOVE_FORWARD()
        passos ← passos + 1

        // Atualize a posição conforme a direção.
        IF (direcao = 0) { linha ← linha - 1 }
        IF (direcao = 1) { coluna ← coluna + 1 }
        IF (direcao = 2) { linha ← linha + 1 }
        IF (direcao = 3) { coluna ← coluna - 1 }
      } ELSE {
        DISPLAY("Caminho bloqueado! Tente virar.")
      }
    } ELSE {
      IF (escolha = 2) {
        ROTATE_LEFT()
        direcao ← (direcao + 3) MOD 4
      } ELSE {
        IF (escolha = 3) {
          ROTATE_RIGHT()
          direcao ← (direcao + 1) MOD 4
        } ELSE {
          DISPLAY("Opção inválida. Digite 0, 1, 2 ou 3.")
        }
      }
    }
  }

  IF (linha = 1 AND coluna = 5) {
    DISPLAY("Você venceu! Passos dados:")
    DISPLAY(passos)
    terminou ← true
  }
}
"#;

#[cfg(test)]
mod tests {
    use super::SAMPLE;
    use potoo_ap_csp_pseudocode_interpreter::{check, parse};

    #[test]
    fn sample_parses_and_typechecks() {
        let program = parse(SAMPLE).expect("AP CSP sample should parse");
        check(program).expect("AP CSP sample should typecheck");
    }
}
