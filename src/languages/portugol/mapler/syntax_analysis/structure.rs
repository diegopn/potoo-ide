#[cfg(test)]
use crate::features::source::mask_range_preserving_positions;
use std::ops::Range;

pub(crate) fn statement_range(source: &str, line: usize, column: usize) -> Option<Range<usize>> {
    potoo_mapler_interpreter::statement_range(source, line, column)
}

#[cfg(test)]
pub(super) fn mask_diagnostic_statement(
    source: &str,
    line: usize,
    column: usize,
) -> Option<String> {
    let range = statement_range(source, line, column)?;
    mask_range_preserving_positions(source, range)
}
