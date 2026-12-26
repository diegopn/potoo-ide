// Definite initialization for numbered LSE statements. A value is captured
// only when every incoming path has already initialized it.
use std::collections::{BTreeSet, HashMap, VecDeque};

use super::debug_trace::numbered;

struct Line<'a> {
    source_index: usize,
    label: i64,
    body: &'a str,
}

pub(super) fn initialized_before(lines: &[&str]) -> Vec<Vec<String>> {
    let mut groups: Vec<Vec<Line<'_>>> = vec![Vec::new()];
    let mut group = 0;
    for (source_index, line) in lines.iter().enumerate() {
        let Some((label, body)) = numbered(line).split_once(char::is_whitespace) else {
            continue;
        };
        let Ok(label) = label.parse() else { continue };
        let body = body.trim();
        let upper = body.to_ascii_uppercase();
        if upper.starts_with("PROCEDURE ") {
            groups.push(Vec::new());
            group = groups.len() - 1;
        } else if upper == "RETOUR" && group != 0 {
            group = 0;
        } else if !body.starts_with('*') {
            groups[group].push(Line {
                source_index,
                label,
                body,
            });
        }
    }
    let mut result = vec![Vec::new(); lines.len()];
    for mut group in groups {
        // Keep analysis bounded for unusually large programs.
        if group.len() > 4096 || group.is_empty() {
            continue;
        }
        group.sort_by_key(|line| line.label);
        let labels: HashMap<_, _> = group
            .iter()
            .enumerate()
            .map(|(i, line)| (line.label, i))
            .collect();
        let mut extra_edges = vec![Vec::new(); group.len()];
        for (i, line) in group.iter().enumerate() {
            let upper = line.body.to_ascii_uppercase();
            for (start, _) in upper.match_indices("ALLER EN ") {
                let target = upper[start + 9..]
                    .trim_start()
                    .split(|c: char| !c.is_ascii_digit())
                    .next()
                    .unwrap_or("");
                if let Ok(label) = target.parse::<i64>()
                    && let Some(&target) = labels.get(&label)
                {
                    extra_edges[i].push(target);
                }
            }
            if let Some(rest) = upper.strip_prefix("FAIRE ")
                && let Some(end) = rest
                    .split_whitespace()
                    .next()
                    .and_then(|s| s.parse::<i64>().ok())
                && let Some(&end) = labels.get(&end)
            {
                // The end of a loop can return to its header.
                extra_edges[end].push(i);
            }
        }
        let mut incoming: Vec<Option<BTreeSet<String>>> = vec![None; group.len()];
        incoming[0] = Some(BTreeSet::new());
        let mut pending = VecDeque::from([0]);
        while let Some(i) = pending.pop_front() {
            let Some(mut outgoing) = incoming[i].clone() else {
                continue;
            };
            for name in initialized_by(group[i].body) {
                if outgoing.len() < 128 {
                    outgoing.insert(name);
                }
            }
            let next = (i + 1 < group.len()).then_some(i + 1);
            for target in next.into_iter().chain(extra_edges[i].iter().copied()) {
                let changed = match &mut incoming[target] {
                    None => {
                        incoming[target] = Some(outgoing.clone());
                        true
                    }
                    Some(previous) => {
                        let before = previous.len();
                        previous.retain(|name| outgoing.contains(name));
                        previous.len() != before
                    }
                };
                if changed {
                    pending.push_back(target);
                }
            }
        }
        for (line, state) in group.iter().zip(incoming) {
            if let Some(state) = state {
                result[line.source_index] = state.into_iter().collect();
            }
        }
    }
    result
}

fn initialized_by(body: &str) -> Vec<String> {
    let statements = super::views::straight_line_statements(body);
    if statements.len() > 1 {
        return statements
            .into_iter()
            .flat_map(|(_, statement)| initialized_by(statement))
            .collect();
    }
    // Only the first statement is unconditional. Later statements can follow
    // a conditional jump, return, or termination.
    let body = body.split(';').next().unwrap_or("").trim();
    let upper = body.to_ascii_uppercase();
    if upper.starts_with("TABLEAU ")
        && let Some(declarations) = super::debug_trace::simple_table_dimensions(body)
    {
        return declarations.into_iter().map(|(name, _)| name).collect();
    }
    if let Some(name) = super::debug_trace::assignment_target(body) {
        let name = name.trim();
        if super::debug_trace::snapshot_target(name) {
            return vec![name.to_owned()];
        }
    }
    for keyword in ["LIRE ", "CHAINE ", "BOOLEEN "] {
        if upper.starts_with(keyword) {
            let names: Vec<_> = body[keyword.len()..].split(',').map(str::trim).collect();
            if names
                .iter()
                .all(|name| super::debug_trace::identifier(name))
            {
                return names.into_iter().map(str::to_owned).collect();
            }
        }
    }
    Vec::new()
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Duration;

    use crate::features::execution::{ControlAction, ExecutionEvent, start};
    use crate::languages::model::Language;

    #[test]
    fn joins_only_initialized_values() {
        let lines = [
            "10 SI X = 0 ALORS ALLER EN 30",
            "20 Y <- 1",
            "30 AFFICHER 1",
            "40 N[2] <- 5",
            "50 AFFICHER N[2]",
        ];
        let states = initialized_before(&lines);
        assert!(states[2].is_empty());
        assert_eq!(states[4], ["N[2]"]);
    }

    #[test]
    fn skips_unbounded_groups_and_conditional_targets() {
        let lines = ["10 SI X = 0 ALORS Y <- 1", "20 AFFICHER Y"];
        assert!(initialized_before(&lines)[1].is_empty());
        let owned: Vec<_> = (1..=4097).map(|n| format!("{n} X <- 1")).collect();
        let lines: Vec<_> = owned.iter().map(String::as_str).collect();
        assert!(initialized_before(&lines).iter().all(Vec::is_empty));
    }

    #[test]
    fn dynamic_tables_keep_their_allocated_shape_in_snapshots() {
        let source = "10 N <- 1\n20 M <- 3\n30 TABLEAU T[N+1,M]\n40 N <- 9\n50 I <- 2\n60 T[I,3] <- 42\n70 AFFICHER T[2,3]\n80 TERMINER";
        let mut outputs = Vec::new();
        for debugging in [false, true] {
            let program = start(source.to_owned(), Language::Lse, None, None, debugging);
            let mut output = String::new();
            let mut found = false;
            loop {
                match program
                    .events
                    .recv_timeout(Duration::from_secs(10))
                    .unwrap()
                {
                    ExecutionEvent::Output(text) => output.push_str(&text),
                    ExecutionEvent::Debugger(snapshot) => {
                        if snapshot.line == 7 {
                            found = snapshot
                                .variables
                                .iter()
                                .any(|(name, value)| name == "T[2,3]" && value == "42");
                            assert!(snapshot.variables.iter().any(|(name, _)| name == "T[1,1]"));
                        }
                        program.control.send(ControlAction::Step).unwrap();
                    }
                    ExecutionEvent::Finished { result, stopped } => {
                        result.unwrap();
                        assert!(!stopped);
                        break;
                    }
                    event => panic!("evento inesperado: {event:?}"),
                }
            }
            assert_eq!(found, debugging);
            outputs.push(output);
        }
        assert_eq!(outputs[0], outputs[1]);
    }

    #[test]
    fn dynamic_table_parameters_are_inspected_when_all_calls_share_a_global() {
        let source = "10 N <- 3\n20 TABLEAU T[N]\n30 &INC(T)\n40 AFFICHER T[2]\n50 TERMINER\n100 PROCEDURE &INC(A)\n110 A[2] <- 42\n120 A[1] <- A[2]\n130 RETOUR";
        let program = start(source.to_owned(), Language::Lse, None, None, true);
        let mut found = false;
        let mut output = String::new();
        loop {
            match program
                .events
                .recv_timeout(Duration::from_secs(10))
                .unwrap()
            {
                ExecutionEvent::Debugger(snapshot) => {
                    if snapshot.line == 8 {
                        found = snapshot
                            .variables
                            .iter()
                            .any(|(n, v)| n == "A[2]" && v == "42");
                    }
                    program.control.send(ControlAction::Step).unwrap();
                }
                ExecutionEvent::Output(text) => output.push_str(&text),
                ExecutionEvent::Finished { result, stopped } => {
                    result.unwrap();
                    assert!(!stopped);
                    break;
                }
                event => panic!("evento inesperado: {event:?}"),
            }
        }
        assert!(found);
        assert_eq!(output.trim(), "42");
    }

    #[test]
    fn large_dynamic_table_is_not_copied_for_snapshots() {
        let (instrumented, _) = super::super::debug_trace::Trace::instrument(
            "10 N <- 1000\n20 TABLEAU T[N,N]\n30 AFFICHER 1",
        )
        .unwrap();
        assert!(instrumented.contains("<= 128 ALORS"));
        assert!(instrumented.contains("GARER T,"));
    }

    #[test]
    fn large_dynamic_table_exposes_known_indices_without_copying_the_table() {
        let source =
            "10 N <- 200\n20 TABLEAU T[N]\n30 T[129] <- 4\n40 AFFICHER T[129]\n50 TERMINER";
        let program = start(source.to_owned(), Language::Lse, None, None, true);
        let mut found = false;
        let mut output = String::new();
        loop {
            match program
                .events
                .recv_timeout(Duration::from_secs(10))
                .unwrap()
            {
                ExecutionEvent::Debugger(snapshot) => {
                    if snapshot.line == 4 {
                        found = snapshot
                            .variables
                            .iter()
                            .any(|(n, v)| n == "T[129]" && v.trim() == "4");
                    }
                    program.control.send(ControlAction::Step).unwrap();
                }
                ExecutionEvent::Output(text) => output.push_str(&text),
                ExecutionEvent::Finished { result, stopped } => {
                    result.unwrap();
                    assert!(!stopped);
                    break;
                }
                event => panic!("evento inesperado: {event:?}"),
            }
        }
        assert!(found);
        assert_eq!(output.trim(), "4");
    }

    #[test]
    fn large_dynamic_table_runs_without_expanding_snapshots() {
        let source = "10 N <- 129\n20 TABLEAU T[N]\n30 T[N] <- 4\n40 AFFICHER T[N]";
        let program = start(source.to_owned(), Language::Lse, None, None, true);
        loop {
            match program
                .events
                .recv_timeout(Duration::from_secs(10))
                .unwrap()
            {
                ExecutionEvent::Debugger(snapshot) => {
                    assert!(
                        !snapshot
                            .variables
                            .iter()
                            .any(|(name, _)| name.starts_with("T["))
                    );
                    program.control.send(ControlAction::Step).unwrap();
                }
                ExecutionEvent::Output(_) => (),
                ExecutionEvent::Finished { result, stopped } => {
                    result.unwrap();
                    assert!(!stopped);
                    break;
                }
                event => panic!("evento inesperado: {event:?}"),
            }
        }
    }

    #[test]
    fn trace_prefixes_are_validated() {
        let source = "10 AFFICHER 'hello'";
        assert!(super::super::debug_trace::Trace::instrument_with_prefix(source, "hello").is_err());
        assert!(super::super::debug_trace::Trace::instrument_with_prefix(source, "'").is_err());
        let (_, trace) =
            super::super::debug_trace::Trace::instrument_with_prefix(source, "unique_1").unwrap();
        assert!(trace.matches_prefix("unique_1B1:1"));
        assert!(!trace.matches_prefix("unique_2B1:1"));
    }

    #[test]
    fn dynamic_local_tables_are_scoped_to_each_call() {
        let source = "10 N <- 2\n20 X <- &F(N)\n30 AFFICHER X\n40 TERMINER\n100 PROCEDURE &F(N) LOCAL T\n110 TABLEAU T[N]\n120 T[1] <- N\n130 RESULTAT T[1]\n140 RETOUR";
        let program = start(source.to_owned(), Language::Lse, None, None, true);
        let mut found = false;
        loop {
            match program
                .events
                .recv_timeout(Duration::from_secs(10))
                .unwrap()
            {
                ExecutionEvent::Debugger(snapshot) => {
                    if snapshot.line == 8 {
                        found = snapshot
                            .variables
                            .iter()
                            .any(|(name, value)| name == "T[1]" && value.trim_end() == "2");
                    }
                    program.control.send(ControlAction::Step).unwrap();
                }
                ExecutionEvent::Output(_) => (),
                ExecutionEvent::Finished { result, stopped } => {
                    result.unwrap();
                    assert!(!stopped);
                    break;
                }
                event => panic!("evento inesperado: {event:?}"),
            }
        }
        assert!(found);
    }
}
