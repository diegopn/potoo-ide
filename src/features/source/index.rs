#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum LineEndingPolicy {
    Universal,
    LfOnly,
}

/// Returns the universal-line-ending prefix through the requested line.
pub(crate) fn prefix_through_line(source: &str, line: usize) -> Option<&str> {
    if line == 0 {
        return None;
    }
    let bytes = source.as_bytes();
    let (mut current, mut offset) = (1, 0);
    while offset < bytes.len() {
        match bytes[offset] {
            b'\r' | b'\n' => {
                offset += if bytes[offset] == b'\r' && bytes.get(offset + 1) == Some(&b'\n') {
                    2
                } else {
                    1
                };
                if current == line {
                    return Some(&source[..offset]);
                }
                current += 1;
            }
            _ => offset += 1,
        }
    }
    (current == line).then_some(source)
}

#[derive(Clone, Debug)]
pub(crate) struct SourceIndex<'a> {
    source: &'a str,
    line_starts: Vec<usize>,
    line_endings: LineEndingPolicy,
}

impl<'a> SourceIndex<'a> {
    pub(crate) fn new(source: &'a str) -> Self {
        Self::with_first_line_start(source, 0, LineEndingPolicy::Universal)
    }

    pub(crate) fn new_lf_only(source: &'a str) -> Self {
        Self::with_first_line_start(source, 0, LineEndingPolicy::LfOnly)
    }

    pub(crate) fn new_ignoring_leading_bom(source: &'a str) -> Self {
        let first_line_start = source
            .strip_prefix('\u{feff}')
            .map_or(0, |without_bom| source.len() - without_bom.len());
        Self::with_first_line_start(source, first_line_start, LineEndingPolicy::Universal)
    }

    fn with_first_line_start(
        source: &'a str,
        first_line_start: usize,
        line_endings: LineEndingPolicy,
    ) -> Self {
        let mut line_starts = vec![first_line_start];
        let bytes = source.as_bytes();
        let mut offset = first_line_start;
        while offset < bytes.len() {
            let width = match (line_endings, bytes[offset]) {
                (LineEndingPolicy::Universal, b'\r') if bytes.get(offset + 1) == Some(&b'\n') => 2,
                (LineEndingPolicy::Universal, b'\r' | b'\n')
                | (LineEndingPolicy::LfOnly, b'\n') => 1,
                _ => {
                    offset += 1;
                    continue;
                }
            };
            offset += width;
            line_starts.push(offset);
        }
        Self {
            source,
            line_starts,
            line_endings,
        }
    }

    pub(crate) fn line_count(&self) -> usize {
        self.line_starts.len()
    }

    pub(crate) fn line_text(&self, line: usize) -> Option<&'a str> {
        self.source.get(self.line_range(line)?)
    }

    pub(crate) fn line_range(&self, line: usize) -> Option<std::ops::Range<usize>> {
        let start = *self.line_starts.get(line.checked_sub(1)?)?;
        let next_start = self
            .line_starts
            .get(line)
            .copied()
            .unwrap_or(self.source.len());
        Some(start..line_text_end(self.source, start, next_start, self.line_endings))
    }

    pub(crate) fn line_column_to_byte(&self, line: usize, column: usize) -> Option<usize> {
        if line == 0 || column == 0 {
            return None;
        }
        let line_index = line - 1;
        let start = *self.line_starts.get(line_index)?;
        let next_start = self
            .line_starts
            .get(line_index + 1)
            .copied()
            .unwrap_or(self.source.len());
        let end = line_coordinate_end(self.source, start, next_start, self.line_endings);
        let text = self.source.get(start..end)?;
        let target_character = column - 1;

        for (character_index, (byte_offset, _)) in text.char_indices().enumerate() {
            if character_index == target_character {
                return Some(start + byte_offset);
            }
        }

        (target_character == text.chars().count()).then_some(end)
    }

    pub(crate) fn byte_to_line_column(&self, byte: usize) -> Option<(usize, usize)> {
        if byte > self.source.len() || !self.source.is_char_boundary(byte) {
            return None;
        }
        let line_index = self
            .line_starts
            .partition_point(|line_start| *line_start <= byte)
            .saturating_sub(1);
        let start = *self.line_starts.get(line_index)?;
        let next_start = self
            .line_starts
            .get(line_index + 1)
            .copied()
            .unwrap_or(self.source.len());
        let end = line_coordinate_end(self.source, start, next_start, self.line_endings);
        let position = byte.min(end);
        let column = self.source.get(start..position)?.chars().count() + 1;
        Some((line_index + 1, column))
    }
}

fn line_coordinate_end(
    source: &str,
    start: usize,
    next_start: usize,
    line_endings: LineEndingPolicy,
) -> usize {
    let bytes = source.as_bytes();
    let mut end = next_start;
    if end > start && bytes.get(end - 1) == Some(&b'\n') {
        end -= 1;
        if line_endings == LineEndingPolicy::Universal
            && end > start
            && bytes.get(end - 1) == Some(&b'\r')
        {
            end -= 1;
        }
    } else if line_endings == LineEndingPolicy::Universal
        && end > start
        && bytes.get(end - 1) == Some(&b'\r')
    {
        end -= 1;
    }
    end
}

fn line_text_end(
    source: &str,
    start: usize,
    next_start: usize,
    line_endings: LineEndingPolicy,
) -> usize {
    let mut end = line_coordinate_end(source, start, next_start, line_endings);
    if line_endings == LineEndingPolicy::LfOnly
        && end > start
        && source.as_bytes().get(end - 1) == Some(&b'\r')
        && source.as_bytes().get(next_start.saturating_sub(1)) == Some(&b'\n')
    {
        end -= 1;
    }
    end
}
