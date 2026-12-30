pub(crate) const SAMPLE: &str = r#"ΠΡΟΓΡΑΜΜΑ Βαθμοί
ΜΕΤΑΒΛΗΤΕΣ
ΑΚΕΡΑΙΕΣ: πλήθος, βαθμός, άθροισμα, επιτυχίες, δείκτης
ΠΡΑΓΜΑΤΙΚΕΣ: μέσος
ΑΡΧΗ
ΓΡΑΨΕ 'Πλήθος μαθητών:'
ΔΙΑΒΑΣΕ πλήθος
άθροισμα <- 0
επιτυχίες <- 0
ΑΝ πλήθος > 0 ΤΟΤΕ
  ΓΙΑ δείκτης ΑΠΟ 1 ΜΕΧΡΙ πλήθος ΕΠΑΝΑΛΑΒΕ
    ΓΡΑΨΕ 'Δώσε βαθμό:'
    ΔΙΑΒΑΣΕ βαθμός
    άθροισμα <- άθροισμα + βαθμός
    ΑΝ βαθμός >= 10 ΤΟΤΕ
      επιτυχίες <- επιτυχίες + 1
    ΤΕΛΟΣ_ΑΝ
  ΤΕΛΟΣ_ΕΠΑΝΑΛΗΨΗΣ
  μέσος <- άθροισμα / πλήθος
  ΓΡΑΨΕ 'Μέσος όρος:', μέσος
  ΓΡΑΨΕ 'Επιτυχίες:', επιτυχίες
ΑΛΛΙΩΣ
  ΓΡΑΨΕ 'Το πλήθος πρέπει να είναι θετικό.'
ΤΕΛΟΣ_ΑΝ
ΤΕΛΟΣ_ΠΡΟΓΡΑΜΜΑΤΟΣ
"#;

#[cfg(test)]
mod tests {
    use std::{collections::VecDeque, io};

    use potoo_glossa_interpreter::{Host, Value};

    use super::SAMPLE;

    struct SampleHost {
        input: VecDeque<String>,
        output: Vec<String>,
    }

    impl Host for SampleHost {
        fn read_values(&mut self, count: usize) -> io::Result<Vec<String>> {
            (0..count)
                .map(|_| {
                    self.input
                        .pop_front()
                        .ok_or_else(|| io::Error::other("missing input"))
                })
                .collect()
        }

        fn write_values(&mut self, values: &[Value]) -> io::Result<()> {
            self.output.push(
                values
                    .iter()
                    .map(ToString::to_string)
                    .collect::<Vec<_>>()
                    .join(" "),
            );
            Ok(())
        }
    }

    #[test]
    fn sample_calculates_average_and_passes() {
        let mut host = SampleHost {
            input: ["2", "8", "12"].into_iter().map(str::to_owned).collect(),
            output: Vec::new(),
        };
        potoo_glossa_interpreter::run(SAMPLE, &mut host).expect("sample should run");
        assert!(host.output.iter().any(|line| line == "Μέσος όρος: 10"));
        assert!(host.output.iter().any(|line| line == "Επιτυχίες: 1"));
    }

    #[test]
    fn sample_handles_empty_class() {
        let mut host = SampleHost {
            input: ["0"].into_iter().map(str::to_owned).collect(),
            output: Vec::new(),
        };
        potoo_glossa_interpreter::run(SAMPLE, &mut host).expect("sample should run");
        assert!(host.output.iter().any(|line| line.contains("θετικό")));
    }
}
