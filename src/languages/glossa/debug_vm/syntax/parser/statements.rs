use super::*;

impl Parser {
    pub(super) fn block(&mut self, stops: &[&str]) -> Result<Vec<Statement>, Vec<Diagnostic>> {
        if self.block_depth >= 256 {
            return self.diagnostic("block nesting exceeds the 256-level parser limit");
        }
        self.block_depth += 1;
        let result = self.block_inner(stops);
        self.block_depth -= 1;
        result
    }

    fn block_inner(&mut self, stops: &[&str]) -> Result<Vec<Statement>, Vec<Diagnostic>> {
        let mut statements = Vec::new();
        loop {
            self.skip_newlines();
            if matches!(self.current().kind, TokenKind::End) {
                return self.diagnostic("unexpected end of source inside a block");
            }
            if matches!(&self.current().kind, TokenKind::Word(word) if stops.contains(&word.as_str()))
            {
                return Ok(statements);
            }
            statements.push(self.statement()?);
        }
    }

    fn statement(&mut self) -> Result<Statement, Vec<Diagnostic>> {
        self.skip_newlines();
        match &self.current().kind {
            TokenKind::Word(word) if word == "ΔΙΑΒΑΣΕ" => self.read_statement(),
            TokenKind::Word(word) if word == "ΓΡΑΨΕ" => self.write_statement(),
            TokenKind::Word(word) if word == "ΑΝ" => self.if_statement(),
            TokenKind::Word(word) if word == "ΕΠΙΛΕΞΕ" => self.select_statement(),
            TokenKind::Word(word) if word == "ΟΣΟ" => self.while_statement(),
            TokenKind::Word(word) if word == "ΑΡΧΗ_ΕΠΑΝΑΛΗΨΗΣ" => {
                self.repeat_statement()
            }
            TokenKind::Word(word) if word == "ΓΙΑ" => self.for_statement(),
            TokenKind::Word(word) if word == "ΚΑΛΕΣΕ" => self.call_statement(),
            TokenKind::Word(_) => self.assignment_statement(),
            _ => self.diagnostic("expected a Glossa statement"),
        }
    }

    fn read_statement(&mut self) -> Result<Statement, Vec<Diagnostic>> {
        let span = self.advance().span;
        let mut targets = vec![self.lvalue()?];
        while self.symbol_is(",") {
            self.advance();
            targets.push(self.lvalue()?);
        }
        self.end_line()?;
        Ok(Statement::Read { targets, span })
    }

    fn write_statement(&mut self) -> Result<Statement, Vec<Diagnostic>> {
        let span = self.advance().span;
        let mut values = vec![self.expression_without_decimal_comma(0)?];
        while self.symbol_is(",") {
            self.advance();
            values.push(self.expression_without_decimal_comma(0)?);
        }
        self.end_line()?;
        Ok(Statement::Write { values, span })
    }

    fn if_statement(&mut self) -> Result<Statement, Vec<Diagnostic>> {
        let span = self.advance().span;
        let mut branches = Vec::new();
        let mut condition = self.expression(0)?;
        self.take_word("ΤΟΤΕ")?;
        self.end_line()?;
        let body = self.block(&["ΑΛΛΙΩΣ_ΑΝ", "ΑΛΛΙΩΣ", "ΤΕΛΟΣ_ΑΝ"])?;
        branches.push((condition, body));

        while self.word_is("ΑΛΛΙΩΣ_ΑΝ") {
            self.advance();
            condition = self.expression(0)?;
            self.take_word("ΤΟΤΕ")?;
            self.end_line()?;
            let body = self.block(&["ΑΛΛΙΩΣ_ΑΝ", "ΑΛΛΙΩΣ", "ΤΕΛΟΣ_ΑΝ"])?;
            branches.push((condition, body));
        }

        let otherwise = if self.word_is("ΑΛΛΙΩΣ") {
            self.advance();
            self.end_line()?;
            self.block(&["ΤΕΛΟΣ_ΑΝ"])?
        } else {
            Vec::new()
        };
        self.take_word("ΤΕΛΟΣ_ΑΝ")?;
        self.end_line()?;
        Ok(Statement::If {
            branches,
            otherwise,
            span,
        })
    }

    fn while_statement(&mut self) -> Result<Statement, Vec<Diagnostic>> {
        let span = self.advance().span;
        let condition = self.expression(0)?;
        self.take_word("ΕΠΑΝΑΛΑΒΕ")?;
        self.end_line()?;
        let body = self.block(&["ΤΕΛΟΣ_ΕΠΑΝΑΛΗΨΗΣ"])?;
        self.take_word("ΤΕΛΟΣ_ΕΠΑΝΑΛΗΨΗΣ")?;
        self.end_line()?;
        Ok(Statement::While {
            condition,
            body,
            span,
        })
    }

    fn select_statement(&mut self) -> Result<Statement, Vec<Diagnostic>> {
        let span = self.advance().span;
        let value = self.expression(0)?;
        self.end_line()?;
        let mut cases = Vec::new();
        let mut otherwise = Vec::new();

        loop {
            self.skip_newlines();
            if self.word_is("ΤΕΛΟΣ_ΕΠΙΛΟΓΩΝ") {
                break;
            }
            self.take_word("ΠΕΡΙΠΤΩΣΗ")?;
            if self.word_is("ΑΛΛΙΩΣ") {
                self.advance();
                if self.symbol_is(":") {
                    self.advance();
                }
                self.end_line()?;
                otherwise = self.block(&["ΠΕΡΙΠΤΩΣΗ", "ΤΕΛΟΣ_ΕΠΙΛΟΓΩΝ"])?;
                break;
            }

            let mut alternatives = vec![self.select_alternative()?];
            while self.symbol_is(",") {
                self.advance();
                alternatives.push(self.select_alternative()?);
            }
            if self.symbol_is(":") {
                self.advance();
            }
            self.end_line()?;
            let body = self.block(&["ΠΕΡΙΠΤΩΣΗ", "ΤΕΛΟΣ_ΕΠΙΛΟΓΩΝ"])?;
            cases.push((alternatives, body));
        }

        self.take_word("ΤΕΛΟΣ_ΕΠΙΛΟΓΩΝ")?;
        self.end_line()?;
        Ok(Statement::Select {
            value,
            cases,
            otherwise,
            span,
        })
    }

    fn select_alternative(&mut self) -> Result<CaseAlternative, Vec<Diagnostic>> {
        if self.word_is("ΑΠΟ") {
            self.advance();
            let start = self.expression_without_decimal_comma(0)?;
            self.take_word("ΜΕΧΡΙ")?;
            let end = self.expression_without_decimal_comma(0)?;
            return Ok(CaseAlternative::Range(start, end));
        }
        let start = self.expression_without_decimal_comma(0)?;
        if self.symbol_is("..") {
            self.advance();
            let end = self.expression_without_decimal_comma(0)?;
            Ok(CaseAlternative::Range(start, end))
        } else {
            Ok(CaseAlternative::Value(start))
        }
    }

    fn repeat_statement(&mut self) -> Result<Statement, Vec<Diagnostic>> {
        let span = self.advance().span;
        self.end_line()?;
        let body = self.block(&["ΜΕΧΡΙΣ_ΟΤΟΥ"])?;
        self.take_word("ΜΕΧΡΙΣ_ΟΤΟΥ")?;
        let condition = self.expression(0)?;
        self.end_line()?;
        Ok(Statement::RepeatUntil {
            body,
            condition,
            span,
        })
    }

    fn for_statement(&mut self) -> Result<Statement, Vec<Diagnostic>> {
        let span = self.advance().span;
        let (variable, _) = self.take_identifier()?;
        self.take_word("ΑΠΟ")?;
        let start = self.expression(0)?;
        self.take_word("ΜΕΧΡΙ")?;
        let end = self.expression(0)?;
        let step = if self.word_is("ΜΕ_ΒΗΜΑ") {
            self.advance();
            self.expression(0)?
        } else {
            Expression::Literal(Value::Integer(1), span)
        };
        self.take_word("ΕΠΑΝΑΛΑΒΕ")?;
        self.end_line()?;
        let body = self.block(&["ΤΕΛΟΣ_ΕΠΑΝΑΛΗΨΗΣ"])?;
        self.take_word("ΤΕΛΟΣ_ΕΠΑΝΑΛΗΨΗΣ")?;
        self.end_line()?;
        Ok(Statement::For {
            variable,
            start,
            end,
            step,
            body,
            span,
        })
    }

    fn assignment_statement(&mut self) -> Result<Statement, Vec<Diagnostic>> {
        let target = self.lvalue()?;
        let span = target.span;
        self.take_symbol("<-")?;
        let value = self.expression(0)?;
        self.end_line()?;
        Ok(Statement::Assign {
            target,
            value,
            span,
        })
    }

    fn call_statement(&mut self) -> Result<Statement, Vec<Diagnostic>> {
        let span = self.advance().span;
        let (name, _) = self.take_identifier()?;
        let arguments = self.call_arguments()?;
        self.end_line()?;
        Ok(Statement::Call {
            name,
            arguments,
            span,
        })
    }

    pub(super) fn call_arguments(&mut self) -> Result<Vec<Expression>, Vec<Diagnostic>> {
        if !self.symbol_is("(") {
            return Ok(Vec::new());
        }
        self.advance();
        let mut arguments = Vec::new();
        if !self.symbol_is(")") {
            arguments.push(self.expression_without_decimal_comma(0)?);
            while self.symbol_is(",") {
                self.advance();
                arguments.push(self.expression_without_decimal_comma(0)?);
            }
        }
        self.take_symbol(")")?;
        Ok(arguments)
    }

    fn lvalue(&mut self) -> Result<LValue, Vec<Diagnostic>> {
        let (name, span) = self.take_identifier()?;
        let indexes = if self.symbol_is("[") {
            self.advance();
            let mut indexes = vec![self.expression_without_decimal_comma(0)?];
            while self.symbol_is(",") {
                self.advance();
                indexes.push(self.expression_without_decimal_comma(0)?);
            }
            self.take_symbol("]")?;
            indexes
        } else {
            Vec::new()
        };
        Ok(LValue {
            name,
            indexes,
            span,
        })
    }
}
