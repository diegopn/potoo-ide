use crate::localization::LearningMessages;

pub(crate) static MESSAGES: LearningMessages = LearningMessages::new([
    include_str!("en.ftl"),
    include_str!("pt-BR.ftl"),
    include_str!("es.ftl"),
    include_str!("fr.ftl"),
    include_str!("ru.ftl"),
    include_str!("ar.ftl"),
    include_str!("de.ftl"),
    include_str!("el.ftl"),
]);
