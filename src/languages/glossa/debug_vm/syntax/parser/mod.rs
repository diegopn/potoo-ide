use super::*;

mod expressions;
mod program;
mod statements;

struct Parser {
    tokens: Vec<Token>,
    index: usize,
    block_depth: usize,
    expression_depth: usize,
    comma_decimal: bool,
}

impl Parser {
    fn new(tokens: Vec<Token>) -> Self {
        Self {
            tokens,
            index: 0,
            block_depth: 0,
            expression_depth: 0,
            comma_decimal: true,
        }
    }

    fn current(&self) -> &Token {
        &self.tokens[self.index]
    }

    fn advance(&mut self) -> Token {
        let token = self.current().clone();
        if !matches!(token.kind, TokenKind::End) {
            self.index += 1;
        }
        token
    }

    fn word_is(&self, word: &str) -> bool {
        matches!(&self.current().kind, TokenKind::Word(value) if value == word)
    }

    fn symbol_is(&self, symbol: &str) -> bool {
        matches!(&self.current().kind, TokenKind::Symbol(value) if value == symbol)
    }

    fn skip_newlines(&mut self) {
        while matches!(self.current().kind, TokenKind::Newline) {
            self.advance();
        }
    }

    fn diagnostic<T>(&self, message: impl Into<String>) -> Result<T, Vec<Diagnostic>> {
        Err(vec![Diagnostic {
            span: self.current().span,
            message: message.into(),
        }])
    }

    fn take_word(&mut self, expected: &str) -> Result<Token, Vec<Diagnostic>> {
        if self.word_is(expected) {
            Ok(self.advance())
        } else {
            self.diagnostic(format!("expected {expected}"))
        }
    }

    fn take_symbol(&mut self, expected: &str) -> Result<Token, Vec<Diagnostic>> {
        if self.symbol_is(expected) {
            Ok(self.advance())
        } else {
            self.diagnostic(format!("expected {expected}"))
        }
    }

    fn take_identifier(&mut self) -> Result<(String, Span), Vec<Diagnostic>> {
        let token = self.advance();
        if let TokenKind::Word(name) = token.kind {
            if is_reserved_identifier(&name) {
                Err(vec![Diagnostic {
                    span: token.span,
                    message: format!("{name} is a reserved word and cannot be an identifier"),
                }])
            } else {
                Ok((name, token.span))
            }
        } else {
            self.diagnostic("expected an identifier")
        }
    }

    fn end_line(&mut self) -> Result<(), Vec<Diagnostic>> {
        if matches!(self.current().kind, TokenKind::Newline | TokenKind::End) {
            self.skip_newlines();
            Ok(())
        } else {
            self.diagnostic("expected the end of the line")
        }
    }
}

pub fn parse(source: &str) -> Result<Program, Vec<Diagnostic>> {
    let tokens = lex(source)?;
    Parser::new(tokens).program()
}
