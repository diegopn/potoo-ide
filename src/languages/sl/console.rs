const MAX_CONSOLE_WRITE_BYTES: usize = 1024 * 1024;
const CONSOLE_ROWS: usize = 25;
const CONSOLE_COLUMNS: usize = 80;

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct SlConsole {
    cells: Vec<Vec<char>>,
    row: usize,
    column: usize,
    foreground: i64,
    background: i64,
    append_only: bool,
    written_bytes: usize,
}

impl Default for SlConsole {
    fn default() -> Self {
        Self {
            cells: vec![vec![' '; CONSOLE_COLUMNS]; CONSOLE_ROWS],
            row: 0,
            column: 0,
            foreground: 7,
            background: 0,
            append_only: true,
            written_bytes: 0,
        }
    }
}

impl SlConsole {
    pub(crate) fn write(&mut self, text: &str) -> bool {
        let mut changed = false;
        for character in text.chars() {
            let cost = match character {
                '\t' => 8 - self.column % 8,
                '\n' | '\r' => 1,
                character => character.len_utf8(),
            };
            if self.written_bytes.saturating_add(cost) > MAX_CONSOLE_WRITE_BYTES {
                break;
            }
            self.written_bytes += cost;
            changed = true;
            match character {
                '\r' => self.column = 0,
                '\n' => self.next_line(),
                '\t' => {
                    let spaces = 8 - self.column % 8;
                    for _ in 0..spaces {
                        self.write_character(' ');
                    }
                }
                character => self.write_character(character),
            }
        }
        changed
    }

    fn write_character(&mut self, character: char) {
        if self.column >= self.cells[self.row].len() {
            self.cells[self.row].resize(self.column + 1, ' ');
        }
        self.cells[self.row][self.column] = character;
        self.column += 1;
    }

    fn next_line(&mut self) {
        self.column = 0;
        if self.row + 1 < CONSOLE_ROWS {
            self.row += 1;
        } else {
            self.cells.rotate_left(1);
            Self::clear_row(&mut self.cells[CONSOLE_ROWS - 1]);
        }
    }

    fn clear_row(row: &mut Vec<char>) {
        if row.capacity() > CONSOLE_COLUMNS * 4 {
            *row = vec![' '; CONSOLE_COLUMNS];
        } else {
            row.truncate(CONSOLE_COLUMNS);
            row.fill(' ');
        }
    }

    pub(crate) fn clear(&mut self) {
        for row in &mut self.cells {
            Self::clear_row(row);
        }
        self.row = 0;
        self.column = 0;
        self.append_only = true;
        self.written_bytes = 0;
    }
    pub(crate) fn set_position(&mut self, row: i64, column: i64) {
        if row != 0 || column != 0 {
            self.append_only = false;
        }
        if row != 0 {
            self.row = row.clamp(1, CONSOLE_ROWS as i64) as usize - 1;
        }
        if column != 0 {
            self.column = column.clamp(1, CONSOLE_COLUMNS as i64) as usize - 1;
        }
    }
    pub(crate) fn position(&self) -> (usize, usize) {
        (self.row + 1, self.column + 1)
    }
    pub(crate) fn screen_size(&self) -> (usize, usize) {
        (CONSOLE_ROWS, CONSOLE_COLUMNS)
    }
    pub(crate) fn set_color(&mut self, foreground: i64, background: i64) {
        if foreground != 0 {
            self.foreground = foreground;
        }
        if background != 0 {
            self.background = background;
        }
    }
    pub(crate) fn color(&self) -> (i64, i64) {
        (self.foreground, self.background)
    }
    pub(crate) fn append_only(&self) -> bool {
        self.append_only
    }
    pub(crate) fn render(&self) -> String {
        let mut ends = [0; CONSOLE_ROWS];
        for (end, line) in ends.iter_mut().zip(&self.cells) {
            *end = line
                .iter()
                .rposition(|character| *character != ' ')
                .map_or(0, |index| index + 1);
        }
        let Some(last_row) = ends.iter().rposition(|end| *end != 0) else {
            return String::new();
        };
        let mut output = String::with_capacity(ends[..=last_row].iter().sum::<usize>() + last_row);
        for (index, line) in self.cells[..=last_row].iter().enumerate() {
            if index != 0 {
                output.push('\n');
            }
            output.extend(&line[..ends[index]]);
        }
        output
    }
}

#[cfg(test)]
mod tests {
    use super::{MAX_CONSOLE_WRITE_BYTES, SlConsole};

    #[test]
    fn writes_text_and_tracks_one_based_cursor_position() {
        let mut console = SlConsole::default();

        console.write("nota: 8.5\nAprovada");

        assert_eq!(console.render(), "nota: 8.5\nAprovada");
        assert_eq!(console.position(), (2, 9));
        assert_eq!(console.screen_size(), (25, 80));
    }

    #[test]
    fn cursor_movement_overwrites_cells_and_zero_coordinates_keep_position() {
        let mut console = SlConsole::default();
        console.write("abc");
        console.set_position(1, 2);
        console.write("Z");
        console.set_position(0, 4);

        assert_eq!(console.render(), "aZc");
        assert_eq!(console.position(), (1, 4));
    }

    #[test]
    fn clear_resets_screen_cursor_and_colors_keep_zero_components() {
        let mut console = SlConsole::default();
        console.set_color(2, 4);
        console.set_color(5, 0);
        console.write("texto");
        console.clear();

        assert_eq!(console.render(), "");
        assert_eq!(console.position(), (1, 1));
        assert_eq!(console.color(), (5, 4));
        assert!(console.append_only());
    }

    #[test]
    fn cursor_position_switches_console_from_append_to_screen_updates() {
        let mut console = SlConsole::default();
        assert!(console.append_only());

        console.set_position(1, 1);

        assert!(!console.append_only());
        console.clear();
        assert!(console.append_only());
    }

    #[test]
    fn console_storage_is_bounded_to_the_output_limit() {
        let mut console = SlConsole::default();
        let text = "x".repeat(MAX_CONSOLE_WRITE_BYTES + 1);

        assert!(console.write(&text));

        assert_eq!(console.position(), (1, MAX_CONSOLE_WRITE_BYTES + 1));
        assert_eq!(console.render().len(), MAX_CONSOLE_WRITE_BYTES);
        assert!(!console.write("x"));
        assert_eq!(console.position(), (1, MAX_CONSOLE_WRITE_BYTES + 1));
    }

    #[test]
    fn scrolling_reuses_rows_and_preserves_unicode_and_empty_lines() {
        let mut console = SlConsole::default();
        console.write("descartada");
        console.set_position(3, 1);
        console.write("ação");
        console.set_position(25, 1);
        console.write("\núltima");

        assert_eq!(console.position(), (25, 7));
        assert_eq!(
            console.render(),
            "\nação\n".to_owned() + &"\n".repeat(22) + "última"
        );
    }

    #[test]
    fn clearing_releases_oversized_rows() {
        let mut console = SlConsole::default();
        console.write(&"x".repeat(10_000));
        console.clear();

        assert!(
            console
                .cells
                .iter()
                .all(|row| row.len() == super::CONSOLE_COLUMNS)
        );
        assert!(console.cells[0].capacity() <= super::CONSOLE_COLUMNS * 4);
        assert_eq!(console.render(), "");
    }
}
