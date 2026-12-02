pub(crate) mod diagnostics;
pub(crate) mod examples;
pub(crate) mod learning;
pub(crate) mod runtime;

pub(crate) const LANGUAGE_KEYWORDS: &[&str] = &[
    "DISPLAY",
    "INPUT",
    "RANDOM",
    "LENGTH",
    "APPEND",
    "INSERT",
    "REMOVE",
    "CAN_MOVE",
    "MOVE_FORWARD",
    "ROTATE_LEFT",
    "ROTATE_RIGHT",
    "IF",
    "ELSE",
    "REPEAT",
    "UNTIL",
    "WHILE",
    "FOR",
    "EACH",
    "IN",
    "PROCEDURE",
    "RETURN",
    "TRUE",
    "FALSE",
    "AND",
    "OR",
    "NOT",
];
