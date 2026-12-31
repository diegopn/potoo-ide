#[derive(Clone, Debug, PartialEq)]
pub(crate) enum HostValue {
    Null,
    Integer(i64),
    Real(f64),
    Logical(bool),
    Character(char),
    String(String),
    Array(Vec<HostValue>),
}
