use super::*;

impl Parser {
    pub(super) fn expression(
        &mut self,
        minimum_precedence: u8,
    ) -> Result<Expression, Vec<Diagnostic>> {
        if self.expression_depth >= 256 {
            return self.diagnostic("expression nesting exceeds the 256-level parser limit");
        }
        self.expression_depth += 1;
        let result = self.expression_inner(minimum_precedence);
        self.expression_depth -= 1;
        result
    }

    pub(super) fn expression_without_decimal_comma(
        &mut self,
        minimum_precedence: u8,
    ) -> Result<Expression, Vec<Diagnostic>> {
        let previous = self.comma_decimal;
        self.comma_decimal = false;
        let result = self.expression(minimum_precedence);
        self.comma_decimal = previous;
        result
    }

    fn expression_inner(&mut self, minimum_precedence: u8) -> Result<Expression, Vec<Diagnostic>> {
        let mut left = self.prefix()?;
        loop {
            let Some((operator, precedence, right_associative)) = self.binary_operator() else {
                break;
            };
            if precedence < minimum_precedence {
                break;
            }
            let span = left.span();
            self.advance();
            let next_minimum = if right_associative {
                precedence
            } else {
                precedence + 1
            };
            let right = self.expression(next_minimum)?;
            left = Expression::Binary {
                operator,
                left: Box::new(left),
                right: Box::new(right),
                span,
            };
        }
        Ok(left)
    }

    fn binary_operator(&self) -> Option<(String, u8, bool)> {
        match &self.current().kind {
            TokenKind::Word(word) if word == "Ή" => Some((word.clone(), 1, false)),
            TokenKind::Word(word) if word == "ΚΑΙ" => Some((word.clone(), 2, false)),
            TokenKind::Word(word) if word == "DIV" || word == "MOD" => {
                Some((word.clone(), 5, false))
            }
            TokenKind::Symbol(symbol)
                if ["=", "<>", "<", "<=", ">", ">="].contains(&symbol.as_str()) =>
            {
                Some((symbol.clone(), 3, false))
            }
            TokenKind::Symbol(symbol) if symbol == "+" || symbol == "-" => {
                Some((symbol.clone(), 4, false))
            }
            TokenKind::Symbol(symbol) if ["*", "/"].contains(&symbol.as_str()) => {
                Some((symbol.clone(), 5, false))
            }
            TokenKind::Symbol(symbol) if symbol == "^" => Some((symbol.clone(), 6, false)),
            _ => None,
        }
    }

    fn prefix(&mut self) -> Result<Expression, Vec<Diagnostic>> {
        let token = self.advance();
        match token.kind {
            TokenKind::Number(number) => self
                .numeric_literal(number, token.span)
                .map(|value| Expression::Literal(value, token.span)),
            TokenKind::Text(value) => Ok(Expression::Literal(Value::Character(value), token.span)),
            TokenKind::Word(word) if word == "ΑΛΗΘΗΣ" => {
                Ok(Expression::Literal(Value::Logical(true), token.span))
            }
            TokenKind::Word(word) if word == "ΨΕΥΔΗΣ" => {
                Ok(Expression::Literal(Value::Logical(false), token.span))
            }
            TokenKind::Word(word) if word == "ΟΧΙ" => {
                let value = self.expression(3)?;
                Ok(Expression::Unary {
                    operator: word,
                    value: Box::new(value),
                    span: token.span,
                })
            }
            TokenKind::Symbol(symbol) if symbol == "-" || symbol == "+" => {
                let value = self.expression(6)?;
                Ok(Expression::Unary {
                    operator: symbol,
                    value: Box::new(value),
                    span: token.span,
                })
            }
            TokenKind::Symbol(symbol) if symbol == "(" => {
                let value = self.expression(0)?;
                self.take_symbol(")")?;
                Ok(value)
            }
            TokenKind::Word(name) => {
                if self.symbol_is("(") {
                    let arguments = self.call_arguments()?;
                    Ok(Expression::Call(name, arguments, token.span))
                } else if self.symbol_is("[") {
                    self.advance();
                    let mut indexes = vec![self.expression_without_decimal_comma(0)?];
                    while self.symbol_is(",") {
                        self.advance();
                        indexes.push(self.expression_without_decimal_comma(0)?);
                    }
                    self.take_symbol("]")?;
                    Ok(Expression::Index(name, indexes, token.span))
                } else {
                    Ok(Expression::Name(name, token.span))
                }
            }
            _ => Err(vec![Diagnostic {
                span: token.span,
                message: "expected an expression".to_owned(),
            }]),
        }
    }
}
