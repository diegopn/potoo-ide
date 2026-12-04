#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct SlConsole {
    cells: Vec<Vec<char>>,
    row: usize,
    column: usize,
    foreground: i64,
    background: i64,
}

impl Default for SlConsole {
    fn default() -> Self {
        Self {
            cells: vec![vec![' '; 80]; 25],
            row: 0,
            column: 0,
            foreground: 7,
            background: 0,
        }
    }
}

impl SlConsole {
    pub(crate) fn write(&mut self, text: &str) {
        for character in text.chars() {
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
        if self.row + 1 < 25 {
            self.row += 1;
        } else {
            self.cells.remove(0);
            self.cells.push(vec![' '; 80]);
        }
    }

    pub(crate) fn clear(&mut self) {
        self.cells = vec![vec![' '; 80]; 25];
        self.row = 0;
        self.column = 0;
    }
    pub(crate) fn set_position(&mut self, row: i64, column: i64) {
        if row != 0 {
            self.row = row.clamp(1, 25) as usize - 1;
        }
        if column != 0 {
            self.column = column.clamp(1, 80) as usize - 1;
        }
    }
    pub(crate) fn position(&self) -> (usize, usize) {
        (self.row + 1, self.column + 1)
    }
    pub(crate) fn screen_size(&self) -> (usize, usize) {
        (25, 80)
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
    pub(crate) fn render(&self) -> String {
        let last_row = self
            .cells
            .iter()
            .rposition(|line| line.iter().any(|character| *character != ' '));
        let Some(last_row) = last_row else {
            return String::new();
        };
        self.cells[..=last_row]
            .iter()
            .map(|line| {
                let end = line
                    .iter()
                    .rposition(|character| *character != ' ')
                    .map_or(0, |index| index + 1);
                line[..end].iter().collect::<String>()
            })
            .collect::<Vec<_>>()
            .join("\n")
    }
}

#[cfg(test)]
mod tests {
    use super::SlConsole;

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
    }
}
