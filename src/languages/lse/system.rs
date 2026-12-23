use potoo_lse_interpreter::SystemArgument;

pub(super) fn query(
    name: &str,
    arguments: &[SystemArgument],
    local_seconds: impl FnOnce() -> Result<f64, String>,
) -> Result<f64, String> {
    match name {
        "TEM" if arguments.is_empty() => local_seconds(),
        "TEM" => Err("TEM não aceita argumentos.".to_owned()),
        "TZL" | "NIV" | "TYP" | "IND" => Err(format!(
            "A função {name} não está disponível. A referência selecionada não estabelece sua semântica e a API não fornece o estado necessário."
        )),
        _ => Err(format!("Função de sistema desconhecida: {name}.")),
    }
}

pub(super) fn local_seconds() -> Result<f64, String> {
    let now = gtk::glib::DateTime::now_local().map_err(|error| error.to_string())?;
    Ok(seconds_since_midnight(
        now.hour(),
        now.minute(),
        now.second(),
    ))
}

fn seconds_since_midnight(hour: i32, minute: i32, second: i32) -> f64 {
    f64::from(hour * 3600 + minute * 60 + second)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::features::execution::{ExecutionEvent, start};
    use crate::languages::model::Language;
    use std::time::Duration;

    #[test]
    fn time_is_seconds_since_local_midnight() {
        assert_eq!(seconds_since_midnight(0, 0, 0), 0.0);
        assert_eq!(seconds_since_midnight(12, 34, 56), 45_296.0);
        assert_eq!(seconds_since_midnight(23, 59, 59), 86_399.0);
        assert_eq!(query("TEM", &[], || Ok(45_296.0)), Ok(45_296.0));
        assert!((0.0..86_400.0).contains(&local_seconds().unwrap()));
    }

    #[test]
    fn invalid_and_unsupported_queries_do_not_read_the_clock() {
        assert!(query("TEM", &[SystemArgument::Number(1.0)], || panic!()).is_err());
        for name in ["TZL", "NIV", "TYP", "IND", "UNKNOWN"] {
            let error = query(name, &[], || panic!()).unwrap_err();
            assert!(error.contains(name));
        }
        assert_eq!(
            query("TEM", &[], || Err("clock unavailable".to_owned())),
            Err("clock unavailable".to_owned())
        );
    }

    #[test]
    fn system_queries_run_through_the_ide_host() {
        for (source, succeeds) in [
            ("10 AFFICHER TEM()", true),
            ("10 AFFICHER TEM(1)", false),
            ("10 AFFICHER TZL()", false),
            ("10 AFFICHER NIV()", false),
            ("10 AFFICHER TYP(X)", false),
            ("10 AFFICHER IND(X,1)", false),
        ] {
            let program = start(source.to_owned(), Language::Lse, None, None, false);
            let mut output = String::new();
            loop {
                match program.events.recv_timeout(Duration::from_secs(5)).unwrap() {
                    ExecutionEvent::Output(text) => output.push_str(&text),
                    ExecutionEvent::ReplaceOutput(text) => output = text,
                    ExecutionEvent::Finished { result, .. } => {
                        assert_eq!(result.is_ok(), succeeds, "{source}: {result:?}");
                        if succeeds {
                            let value = output.trim().parse::<f64>().expect("numeric time");
                            assert!((0.0..86_400.0).contains(&value));
                        } else {
                            assert!(!result.unwrap_err().is_empty());
                        }
                        break;
                    }
                    _ => {}
                }
            }
        }
    }
}
