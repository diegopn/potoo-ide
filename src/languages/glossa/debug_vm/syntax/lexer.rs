pub(super) fn canonical(value: &str) -> String {
    value.chars().flat_map(char::to_uppercase).collect()
}

fn is_reserved_identifier(name: &str) -> bool {
    is_builtin(name)
        || matches!(
            name,
            "ΠΡΟΓΡΑΜΜΑ"
                | "ΣΤΑΘΕΡΕΣ"
                | "ΜΕΤΑΒΛΗΤΕΣ"
                | "ΑΚΕΡΑΙΕΣ"
                | "ΠΡΑΓΜΑΤΙΚΕΣ"
                | "ΧΑΡΑΚΤΗΡΕΣ"
                | "ΛΟΓΙΚΕΣ"
                | "ΑΚΕΡΑΙΑ"
                | "ΠΡΑΓΜΑΤΙΚΗ"
                | "ΧΑΡΑΚΤΗΡΑΣ"
                | "ΛΟΓΙΚΗ"
                | "ΑΡΧΗ"
                | "ΤΕΛΟΣ_ΠΡΟΓΡΑΜΜΑΤΟΣ"
                | "ΔΙΑΒΑΣΕ"
                | "ΓΡΑΨΕ"
                | "ΑΝ"
                | "ΤΟΤΕ"
                | "ΑΛΛΙΩΣ"
                | "ΑΛΛΙΩΣ_ΑΝ"
                | "ΤΕΛΟΣ_ΑΝ"
                | "ΕΠΙΛΕΞΕ"
                | "ΠΕΡΙΠΤΩΣΗ"
                | "ΤΕΛΟΣ_ΕΠΙΛΟΓΩΝ"
                | "ΟΣΟ"
                | "ΕΠΑΝΑΛΑΒΕ"
                | "ΤΕΛΟΣ_ΕΠΑΝΑΛΗΨΗΣ"
                | "ΑΡΧΗ_ΕΠΑΝΑΛΗΨΗΣ"
                | "ΜΕΧΡΙΣ_ΟΤΟΥ"
                | "ΓΙΑ"
                | "ΑΠΟ"
                | "ΜΕΧΡΙ"
                | "ΜΕ_ΒΗΜΑ"
                | "ΚΑΛΕΣΕ"
                | "ΔΙΑΔΙΚΑΣΙΑ"
                | "ΤΕΛΟΣ_ΔΙΑΔΙΚΑΣΙΑΣ"
                | "ΣΥΝΑΡΤΗΣΗ"
                | "ΤΕΛΟΣ_ΣΥΝΑΡΤΗΣΗΣ"
                | "DIV"
                | "MOD"
                | "ΚΑΙ"
                | "Ή"
                | "ΟΧΙ"
                | "ΑΛΗΘΗΣ"
                | "ΨΕΥΔΗΣ"
        )
}

fn is_combining_mark(character: char) -> bool {
    matches!(character as u32, 0x0300..=0x036f)
}

fn lex(source: &str) -> Result<Vec<Token>, Vec<Diagnostic>> {
    let trailing_spaces = source.len() - source.trim_end_matches(' ').len();
    let source = &source[..source.len() - trailing_spaces];
    let mut tokens = Vec::new();
    let mut line = 1;
    let mut column = 1;
    let mut diagnostics = Vec::new();
    let mut line_prefix_is_whitespace = true;
    let mut characters = source.char_indices().peekable();

    while let Some((start, character)) = characters.next() {
        let span = Span { line, column };

        if character == '\n' {
            tokens.push(Token {
                kind: TokenKind::Newline,
                span,
            });
            line += 1;
            column = 1;
            line_prefix_is_whitespace = true;
            continue;
        }

        if character == '\r' {
            column += 1;
            line_prefix_is_whitespace = true;
            continue;
        }

        if character.is_whitespace() {
            column += 1;
            continue;
        }

        if character == '&' && line_prefix_is_whitespace {
            if tokens
                .last()
                .is_some_and(|token: &Token| token.kind == TokenKind::Newline)
            {
                tokens.pop();
            }
            line_prefix_is_whitespace = false;
            column += 1;
            continue;
        }

        line_prefix_is_whitespace = false;

        if character == '!' {
            column += 1;
            while characters.peek().is_some_and(|(_, next)| *next != '\n') {
                characters.next();
                column += 1;
            }
            continue;
        }

        if character == '\'' {
            column += 1;
            let mut value = String::new();
            let mut closed = false;
            while let Some((_, current)) = characters.next() {
                if current == '\'' {
                    if characters.peek().is_some_and(|(_, next)| *next == '\'') {
                        characters.next();
                        value.push('\'');
                        column += 2;
                    } else {
                        column += 1;
                        closed = true;
                        break;
                    }
                } else if current == '\n' {
                    break;
                } else {
                    value.push(current);
                    column += 1;
                }
            }
            if !closed {
                diagnostics.push(Diagnostic {
                    span,
                    message: "unterminated character literal".to_owned(),
                });
                break;
            }
            tokens.push(Token {
                kind: TokenKind::Text(value),
                span,
            });
            continue;
        }

        if character.is_alphabetic() {
            let mut end = start + character.len_utf8();
            column += 1;
            while characters.peek().is_some_and(|(_, next)| {
                next.is_alphanumeric() || *next == '_' || is_combining_mark(*next)
            }) {
                let (next_start, next) = characters.next().expect("peeked character exists");
                end = next_start + next.len_utf8();
                column += 1;
            }
            let word = &source[start..end];
            tokens.push(Token {
                kind: TokenKind::Word(canonical(&word)),
                span,
            });
            continue;
        }

        if character.is_ascii_digit()
            || (character == '.'
                && characters
                    .peek()
                    .is_some_and(|(_, next)| next.is_ascii_digit()))
        {
            let mut end = start + character.len_utf8();
            let mut has_dot = false;
            if character == '.' {
                has_dot = true;
            }
            column += 1;
            loop {
                let Some((next_start, current)) = characters.peek().copied() else {
                    break;
                };
                if current.is_ascii_digit() {
                    let (_, current) = characters.next().expect("peeked character exists");
                    end = next_start + current.len_utf8();
                    column += 1;
                } else if current == '.'
                    && !has_dot
                    && characters
                        .clone()
                        .nth(1)
                        .is_none_or(|(_, following)| following != '.')
                {
                    let (_, current) = characters.next().expect("peeked character exists");
                    has_dot = true;
                    end = next_start + current.len_utf8();
                    column += 1;
                } else {
                    break;
                }
            }
            tokens.push(Token {
                kind: TokenKind::Number(source[start..end].to_owned()),
                span,
            });
            continue;
        }

        let is_two_character_symbol = characters.peek().is_some_and(|(_, next)| {
            matches!(
                (character, *next),
                ('<', '-') | ('<', '=') | ('>', '=') | ('<', '>') | ('.', '.')
            )
        });
        if is_two_character_symbol {
            let (next_start, next) = characters.next().expect("peeked symbol exists");
            let end = next_start + next.len_utf8();
            tokens.push(Token {
                kind: TokenKind::Symbol(source[start..end].to_owned()),
                span,
            });
            column += 2;
            continue;
        }

        if "+-*/^=<>(),:[]".contains(character) {
            tokens.push(Token {
                kind: TokenKind::Symbol(character.to_string()),
                span,
            });
            column += 1;
            continue;
        }

        diagnostics.push(Diagnostic {
            span,
            message: format!("unexpected character {character:?}"),
        });
        column += 1;
    }

    column += trailing_spaces;
    if diagnostics.is_empty() {
        tokens.push(Token {
            kind: TokenKind::End,
            span: Span { line, column },
        });
        Ok(tokens)
    } else {
        Err(diagnostics)
    }
}
