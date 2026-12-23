// Checkpoints on control transfers and calls allow the host to observe Stop
// during otherwise hostless loops and recursive procedures.
pub(super) fn instrument(source: &str) -> Option<(String, String)> {
    use std::hash::{BuildHasher, RandomState};

    if source.len() > 256 * 1024 {
        return None;
    }
    // A fresh keyed hash keeps a program that constructs a marker from
    // ordinary text fragments from accidentally producing a checkpoint.
    let markers = RandomState::new();
    let marker = (0..1024)
        .map(|n| {
            format!(
                "__potoo_lse_cancel_{:016x}__",
                markers.hash_one((source, n))
            )
        })
        .find(|marker| !source.contains(marker))?;
    let result = instrument_with_marker(source, &marker)?;
    Some((result, marker))
}

pub(super) fn instrument_with_marker(source: &str, marker: &str) -> Option<String> {
    if source.contains(marker) || source.len() > 256 * 1024 {
        return None;
    }
    let mut result = String::with_capacity(source.len());
    let mut inserted = false;
    for line in source.lines() {
        let trimmed = line.trim_start();
        let numbered = trimmed.strip_prefix('?').unwrap_or(trimmed).trim_start();
        let split = numbered.split_once(char::is_whitespace);
        if let Some((label, body)) = split.filter(|(label, _)| label.parse::<i64>().is_ok()) {
            let body = body.trim_start();
            let upper = body.to_ascii_uppercase();
            let transfer =
                upper.contains("ALLER EN ") || upper.contains("FAIRE ") || body.contains('&');
            if transfer && !upper.starts_with("PROCEDURE ") && !body.starts_with('*') {
                let indent = &line[..line.len() - trimmed.len()];
                let prefix = if trimmed.starts_with('?') { "? " } else { "" };
                result.push_str(&format!(
                    "{indent}{prefix}{label} AFFICHER '{marker}'; {body}\n"
                ));
                inserted = true;
                if result.len() > 4 * 1024 * 1024 {
                    return None;
                }
                continue;
            }
        }
        result.push_str(line);
        result.push('\n');
    }
    inserted.then_some(result)
}

#[cfg(test)]
mod tests {
    use super::*;
    use potoo_lse_interpreter::{Host, Interpreter, parse};

    struct Capture {
        marker: Option<String>,
        output: String,
        checks: usize,
        stop_after: usize,
        skip_newline: bool,
    }

    impl Host for Capture {
        fn input(&mut self) -> Result<String, String> {
            Err("entrada inesperada".into())
        }
        fn output(&mut self, text: &str) -> Result<(), String> {
            if self.marker.as_deref() == Some(text) {
                self.checks += 1;
                self.skip_newline = true;
                if self.checks >= self.stop_after {
                    return Err("interrompido".into());
                }
            } else {
                self.output.push_str(text);
            }
            Ok(())
        }
        fn newline(&mut self, count: usize) -> Result<(), String> {
            if std::mem::take(&mut self.skip_newline) {
                return Ok(());
            }
            self.output.push_str(&"\n".repeat(count));
            Ok(())
        }
        fn pause(&mut self, _: i64) -> Result<(), String> {
            Err("pausa inesperada".into())
        }
        fn date_time(&mut self) -> Result<String, String> {
            Err("relógio inesperado".into())
        }
        fn random_unit(&mut self) -> Result<f64, String> {
            Err("aleatoriedade inesperada".into())
        }
    }

    fn run(
        source: &str,
        marker: Option<String>,
        stop_after: usize,
    ) -> (String, usize, Result<(), String>) {
        let program = parse(source).unwrap();
        let mut interpreter = Interpreter::new(Capture {
            marker,
            output: String::new(),
            checks: 0,
            stop_after,
            skip_newline: false,
        })
        .with_step_limit(100);
        let result = interpreter
            .run(&program)
            .map(|_| ())
            .map_err(|error| error.message);
        let host = interpreter.host_mut();
        (std::mem::take(&mut host.output), host.checks, result)
    }

    #[test]
    fn checkpoints_preserve_jumps_loops_recursion_and_literal_output() {
        let source = "10 S <- 0\n20 I <- 1\n30 FAIRE 45 POUR I <- 1 PAS 1 JUSQUA 3\n40 S <- S + I\n45 I <- I\n50 X <- &FACT(6)\n60 AFFICHER S, ':', X\n70 SI X > 0 ALORS ALLER EN 90\n80 AFFICHER 'inacessível'\n90 AFFICHER '__potoo_lse_cancel_' ! '0__'\n100 TERMINER\n200 PROCEDURE &FACT(N) LOCAL N\n210 SI N = 0 ALORS RESULTAT 1 SINON RESULTAT N * &FACT(N - 1)\n220 RETOUR";
        let (prepared, marker) = instrument(source).unwrap();
        let (original, _, original_result) = run(source, None, usize::MAX);
        let (actual, checks, result) = run(&prepared, Some(marker), usize::MAX);
        original_result.unwrap();
        result.unwrap();
        assert_eq!(actual, original);
        assert!(actual.contains("__potoo_lse_cancel_0__"));
        assert!(checks > 10);
    }

    #[test]
    fn checkpoints_interrupt_jumps_and_respect_step_limits() {
        let (prepared, marker) = instrument("10 ALLER EN 10").unwrap();
        let (output, checks, result) = run(&prepared, Some(marker), 4);
        assert!(output.is_empty());
        assert_eq!(checks, 4);
        assert_eq!(result.unwrap_err(), "interrompido");
        let (output, _, result) = run("10 ALLER EN 10", None, usize::MAX);
        assert!(output.is_empty());
        assert!(result.unwrap_err().contains("limite"));
    }
}
