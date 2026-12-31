use super::*;

pub(super) fn constant_condition_problem(
    source: &str,
    statement: &str,
    line: usize,
    column: usize,
    language: Language,
    cancelled: &impl Fn() -> bool,
) -> Option<LearningProblem> {
    let inspect = language.profile().constant_conditions?;
    let positions = StatementPositions::new(statement, line, column, language, cancelled)?;
    if cancelled() {
        return None;
    }
    let mut conditions = inspect(source).into_iter();
    let condition = loop {
        if cancelled() {
            return None;
        }
        let condition = conditions.next()?;
        if positions.contains(condition.line, condition.column) {
            break condition;
        }
    };
    Some(LearningProblem {
        kind: LearningProblemKind::PossibleLogic,
        severity: LearningSeverity::Warning,
        line: condition.line,
        column: condition.column,
        text: LearningProblemText::ConstantCondition {
            always_true: condition.value,
        },
        message: if condition.value {
            "A condição é sempre verdadeira; o ramo alternativo pode nunca ser executado."
                .to_owned()
        } else {
            "A condição é sempre falsa; o bloco pode nunca ser executado.".to_owned()
        },
        suggestion: Some("Confira se a condição deveria comparar uma variável.".to_owned()),
    })
}

pub(super) fn constant_index_problems(
    source: &str,
    statement: &str,
    line: usize,
    column: usize,
    language: Language,
    cancelled: &impl Fn() -> bool,
) -> Option<Vec<LearningProblem>> {
    if cancelled() {
        return None;
    }
    if !statement.contains('[') {
        return Some(Vec::new());
    }
    let Some(inspect) = language.profile().constant_indices else {
        return Some(Vec::new());
    };
    let indices = inspect(source);
    if cancelled() {
        return None;
    }
    let positions = StatementPositions::new(statement, line, column, language, cancelled)?;
    let mut problems = Vec::new();
    for index in indices {
        if cancelled() {
            return None;
        }
        if positions.contains(index.line, index.column) {
            problems.push(LearningProblem {
                kind: LearningProblemKind::Logic,
                severity: LearningSeverity::Error,
                line: index.line,
                column: index.column,
                text: LearningProblemText::ConstantIndex {
                    index: index.index,
                    name: index.name.clone(),
                    lower_bound: index.lower_bound,
                    upper_bound: index.upper_bound,
                },
                message: format!(
                    "O índice {} está fora dos limites de `{}` ({} a {}).",
                    index.index, index.name, index.lower_bound, index.upper_bound
                ),
                suggestion: Some(format!(
                    "Use um índice entre {} e {} em `{}`.",
                    index.lower_bound, index.upper_bound, index.name
                )),
            });
        }
    }
    Some(problems)
}

struct StatementPositions {
    first_line: usize,
    columns: Vec<(usize, usize)>,
}

impl StatementPositions {
    fn new(
        statement: &str,
        first_line: usize,
        first_column: usize,
        language: Language,
        cancelled: &impl Fn() -> bool,
    ) -> Option<Self> {
        let universal =
            language.profile().line_endings == crate::features::source::LineEndingPolicy::Universal;
        let mut columns: Vec<(usize, usize)> = Vec::new();
        let (mut line, mut column) = (first_line, first_column);
        let mut previous_was_carriage_return = false;

        for (index, character) in statement.chars().enumerate() {
            if index % 1024 == 0 && cancelled() {
                return None;
            }
            if let Some((_, end)) = columns.get_mut(line - first_line) {
                *end = column;
            } else {
                columns.push((column, column));
            }
            match character {
                '\r' if universal => {
                    line += 1;
                    column = 1;
                    previous_was_carriage_return = true;
                }
                '\n' => {
                    if !(universal && previous_was_carriage_return) {
                        line += 1;
                    }
                    column = 1;
                    previous_was_carriage_return = false;
                }
                _ => {
                    column += 1;
                    previous_was_carriage_return = false;
                }
            }
        }
        Some(Self {
            first_line,
            columns,
        })
    }

    fn contains(&self, line: usize, column: usize) -> bool {
        line.checked_sub(self.first_line)
            .and_then(|index| self.columns.get(index))
            .is_some_and(|(start, end)| (*start..=*end).contains(&column))
    }
}

pub(super) fn suggest_condition_change(
    condition: &str,
    integer_range: std::ops::Range<usize>,
) -> Option<String> {
    let number = condition.get(integer_range.clone())?.parse::<i64>().ok()?;
    let replacement = if number > 2 {
        number.saturating_sub(2)
    } else {
        number.saturating_add(2)
    };
    Some(format!(
        "{}{}{}",
        condition.get(..integer_range.start)?,
        replacement,
        condition.get(integer_range.end..)?
    ))
}

#[cfg(test)]
mod condition_suggestion_tests {
    use super::{Language, StatementPositions, suggest_condition_change};

    #[test]
    fn statement_positions_follow_language_line_endings_and_unicode() {
        let universal =
            StatementPositions::new("aé\r\nβ\nz", 4, 3, Language::Visualg, &|| false).unwrap();
        assert!(universal.contains(4, 3));
        assert!(universal.contains(4, 5));
        assert!(!universal.contains(4, 6));
        assert!(universal.contains(5, 2));
        assert!(universal.contains(6, 1));
        assert!(!universal.contains(6, 2));

        let lf_only =
            StatementPositions::new("aé\r\nβ", 4, 3, Language::Calango, &|| false).unwrap();
        assert!(lf_only.contains(4, 6));
        assert!(lf_only.contains(5, 1));
        assert!(!lf_only.contains(5, 2));
    }

    #[test]
    fn statement_positions_stop_when_cancelled() {
        let checks = std::cell::Cell::new(0);
        let positions =
            StatementPositions::new(&"x".repeat(4096), 1, 1, Language::Portugol, &|| {
                checks.set(checks.get() + 1);
                checks.get() >= 2
            });
        assert!(positions.is_none());
        assert_eq!(checks.get(), 2);
    }

    #[test]
    fn changes_only_the_integer_identified_by_the_interpreter() {
        assert_eq!(
            suggest_condition_change("nota1 > 0", 8..9),
            Some("nota1 > 2".to_owned())
        );
        assert_eq!(
            suggest_condition_change("texto == \"nota1\"", 99..100),
            None
        );
        assert_eq!(
            suggest_condition_change("ação > 4", 9..10),
            Some("ação > 2".to_owned())
        );
        assert_eq!(suggest_condition_change("x > 4", 3..4), None);
    }
}
