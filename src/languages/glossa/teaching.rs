use crate::features::learning::AssignmentSyntax;
use crate::features::learning::{DimensionStyle, LearningHint, LearningTopic, TeachingRules};

fn output_line_break(hint: &LearningHint) -> Option<bool> {
    (hint.topic == LearningTopic::Output && hint.name.is_some()).then_some(true)
}

fn loop_copy(hint: &LearningHint) -> Option<[&'static str; 3]> {
    if hint.topic != LearningTopic::Loop {
        return None;
    }
    let name = hint.name.as_deref().unwrap_or_default().to_uppercase();
    let texts = match name.as_str() {
        "ΓΙΑ" => [
            "m-960da34e409284dc",
            "m-446ebace69a864aa",
            "m-953ffd4ccff7ed64",
        ],
        "ΑΡΧΗ_ΕΠΑΝΑΛΗΨΗΣ" => [
            "m-1207c6f0250abbbc",
            "m-567b4c07d62a5b39",
            "m-e03c73f32822a9c1",
        ],
        _ => [
            "m-74843d16529c6511",
            "m-cbbd6f723ddaede7",
            "m-ab02810232d7f990",
        ],
    };
    Some(texts)
}

pub(crate) static RULES: TeachingRules = TeachingRules {
    syntax: crate::features::learning::TeachingSyntax {
        true_literals: &[],
        false_literals: &[],
        declaration_prefixes: &[],
        condition_starts: &[],
        condition_ends: &[],
        loop_starts: &[],
        repeat_starts: &[],
        repeat_ends: &[],
        loop_ends: &[],
        return_starts: &[],
    },
    assignment_syntax: AssignmentSyntax::Alternatives(&["←", "<-"]),
    prefix_expression: true,
    prepare_statement: Some(|source, line, _| super::learning::logical_statement(source, line)),
    condition: Some(|line| glossa_clause(line, &["ΤΟΤΕ"])),
    loop_condition: Some(|line| {
        let keyword = super::completion::identifier_at_start(line).to_uppercase();
        let endings: &[&str] = match keyword.as_str() {
            "ΟΣΟ" | "ΓΙΑ" => &["ΕΠΑΝΑΛΑΒΕ"],
            "ΜΕΧΡΙΣ_ΟΤΟΥ" => &[],
            _ => return None,
        };
        crate::features::learning::context::nonempty(&glossa_clause(line, endings))
    }),
    return_assignment: true,
    check_constants: false,

    assignment_operator: "<-",
    dimensions: DimensionStyle::OneBased,
    output_line_break,
    specialized_copy: Some(super::learning_copy::copy),
    loop_copy,
    ..TeachingRules::DEFAULT
};

// Match Greek keywords as tokens, including when punctuation follows them.
fn glossa_clause(line: &str, endings: &[&str]) -> String {
    let line = line.trim();
    let first = crate::languages::glossa::completion::identifier_at_start(line);
    let rest = line[first.len()..].trim();
    let masked = crate::languages::glossa::views::without_literals_and_comments(rest);
    let chars: Vec<char> = masked.chars().collect();
    let mut index = 0;
    while index < chars.len() {
        if chars[index].is_alphanumeric() || chars[index] == '_' {
            let start = index;
            while index < chars.len()
                && (chars[index].is_alphanumeric()
                    || chars[index] == '_'
                    || matches!(chars[index] as u32, 0x0300..=0x036f))
            {
                index += 1;
            }
            let word: String = chars[start..index].iter().collect();
            if endings.contains(&word.to_uppercase().as_str()) {
                let value = rest.chars().take(start).collect::<String>();
                let value = value.trim();
                let masked = crate::languages::glossa::views::without_literals_and_comments(value);
                let mut depth = 0usize;
                let mut outer_end = None;
                if masked.starts_with('(') {
                    for (i, c) in masked.chars().enumerate() {
                        match c {
                            '(' => depth += 1,
                            ')' => {
                                depth = depth.saturating_sub(1);
                                if depth == 0 {
                                    outer_end = Some(i);
                                    break;
                                }
                            }
                            _ => {}
                        }
                    }
                }
                if outer_end.is_some_and(|i| i + 1 == masked.chars().count()) {
                    return value
                        .strip_prefix('(')
                        .and_then(|v| v.strip_suffix(')'))
                        .unwrap_or(value)
                        .trim()
                        .to_owned();
                }
                return value.to_owned();
            }
        } else {
            index += 1;
        }
    }
    rest.to_owned()
}
