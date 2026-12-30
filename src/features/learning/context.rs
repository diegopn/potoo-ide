use crate::languages::model::Language;

pub(crate) fn assignment_operator(language: Language) -> &'static str {
    language.profile().teaching.assignment_operator
}

pub(super) fn nonempty_list(values: &[String]) -> Option<String> {
    let values = values
        .iter()
        .map(String::as_str)
        .filter(|value| !value.trim().is_empty())
        .collect::<Vec<_>>();
    (!values.is_empty()).then(|| values.join(", "))
}

pub(crate) fn nonempty(value: &str) -> Option<String> {
    let value = value.trim();
    (!value.is_empty()).then(|| value.to_owned())
}
