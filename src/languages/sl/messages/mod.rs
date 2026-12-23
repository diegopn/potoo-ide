use crate::localization::LearningMessages;

pub(crate) static MESSAGES: LearningMessages = LearningMessages::new([
    include_str!("en.ftl"),
    include_str!("pt-BR.ftl"),
    include_str!("es.ftl"),
]);
