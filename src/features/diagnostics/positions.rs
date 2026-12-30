//! Positions use Unicode scalar offsets and LF line boundaries, as the editor does.
pub(super) struct Positions<'a> {
    source: &'a str,
    lines: Vec<usize>,
    checkpoints: Vec<(usize, usize)>,
    length: usize,
}

impl<'a> Positions<'a> {
    pub(super) fn new(source: &'a str) -> Self {
        Self::new_cancellable(source, &|| false).expect("uncancelled position index")
    }

    pub(super) fn new_cancellable(source: &'a str, cancelled: &dyn Fn() -> bool) -> Option<Self> {
        if cancelled() {
            return None;
        }
        let mut lines = vec![0];
        let mut checkpoints = vec![(0, 0)];
        let mut length = 0;
        for (byte, character) in source.char_indices() {
            if length != 0 && length % 4096 == 0 && cancelled() {
                return None;
            }
            if length != 0 && length % 256 == 0 {
                checkpoints.push((byte, length));
            }
            length += 1;
            if character == '\n' {
                lines.push(length);
            }
        }
        Some(Self {
            source,
            lines,
            checkpoints,
            length,
        })
    }

    pub(super) fn byte_to_char(&self, byte: usize) -> Option<usize> {
        if !self.source.is_char_boundary(byte) {
            return None;
        }
        let index = self
            .checkpoints
            .partition_point(|(offset, _)| *offset <= byte)
            - 1;
        let (start, chars) = self.checkpoints[index];
        Some(chars + self.source.get(start..byte)?.chars().count())
    }

    pub(super) fn line_column(&self, line: usize, column: usize) -> usize {
        let Some(&start) = line.checked_sub(1).and_then(|line| self.lines.get(line)) else {
            return self.length;
        };
        let end = self.lines.get(line).map_or(self.length, |next| next - 1);
        column
            .checked_sub(1)
            .and_then(|column| start.checked_add(column))
            .filter(|&offset| offset <= end)
            .unwrap_or(self.length)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::features::diagnostics::{byte_offset_to_char_offset, line_column_to_char_offset};

    #[test]
    fn indexed_positions_match_editor_conversions() {
        for source in ["", "a\r\né🙂\n", "abc\rdef", &"é🙂\nx".repeat(300)] {
            let positions = Positions::new(source);
            for byte in 0..=source.len() + 1 {
                assert_eq!(
                    positions.byte_to_char(byte),
                    byte_offset_to_char_offset(source, byte)
                );
            }
            for line in 0..=source.lines().count() + 3 {
                for column in 0..12 {
                    assert_eq!(
                        positions.line_column(line, column),
                        line_column_to_char_offset(source, line, column)
                    );
                }
            }
        }
    }

    #[test]
    fn indexing_stops_when_a_revision_is_cancelled() {
        let checks = std::cell::Cell::new(0);
        let source = "é\n".repeat(10_000);
        let index = Positions::new_cancellable(&source, &|| {
            checks.set(checks.get() + 1);
            checks.get() == 2
        });
        assert!(index.is_none());
        assert_eq!(checks.get(), 2);
        assert!(Positions::new_cancellable(&source, &|| false).is_some());
    }
}

#[cfg(test)]
mod measurements {
    use super::*;
    use crate::features::diagnostics::line_column_to_char_offset;

    #[test]
    fn large_position_measurement() {
        if std::env::var_os("POTOO_MEASURE_LARGE").is_none() {
            return;
        }
        let source = "ação🙂 valor\n".repeat(400_000);
        let started = std::time::Instant::now();
        let index = Positions::new(&source);
        let build = started.elapsed();
        let started = std::time::Instant::now();
        let actual: Vec<_> = (399_000..400_000)
            .map(|line| index.line_column(line, 4))
            .collect();
        let lookup = started.elapsed();
        let started = std::time::Instant::now();
        let expected: Vec<_> = (399_000..400_000)
            .map(|line| line_column_to_char_offset(&source, line, 4))
            .collect();
        let legacy = started.elapsed();
        assert_eq!(actual, expected);
        eprintln!(
            "bytes={} build={build:?} indexed={lookup:?} legacy={legacy:?}",
            source.len()
        );
    }
}
