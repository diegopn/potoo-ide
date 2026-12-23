use std::collections::HashMap;

use potoo_lse_interpreter::{GraphicType, GraphicValue, GraphicsArgument, GraphicsResult};

// Handles are local to one execution. Bound declarations made repeatedly in loops.
const MAX_OBJECTS: u64 = 65_536;
const MAX_MOTIFS: usize = 4_096;

#[derive(Default)]
pub(super) struct Graphics {
    objects: Vec<GraphicType>,
    motifs: HashMap<String, GraphicValue>,
}

impl Graphics {
    pub(super) fn declare(&mut self, kind: GraphicType) -> Result<GraphicValue, String> {
        if self.objects.len() as u64 >= MAX_OBJECTS {
            return Err("LSE: limite de objetos gráficos atingido.".to_owned());
        }
        self.objects.push(kind);
        Ok(GraphicValue::new(self.objects.len() as u64, kind))
    }

    fn validate(&self, object: &GraphicValue, kind: GraphicType) -> Result<(), String> {
        let index = object
            .handle
            .and_then(|handle| handle.checked_sub(1))
            .and_then(|index| usize::try_from(index).ok());
        if object.kind == kind && index.and_then(|index| self.objects.get(index)) == Some(&kind) {
            Ok(())
        } else {
            Err("LSE: objeto gráfico inválido.".to_owned())
        }
    }

    pub(super) fn define_motif(&mut self, code: &str, form: &GraphicValue) -> Result<(), String> {
        self.validate(form, GraphicType::Form)?;
        if code.len() > 1024 || (!self.motifs.contains_key(code) && self.motifs.len() >= MAX_MOTIFS)
        {
            return Err("LSE: limite de motivos gráficos atingido.".to_owned());
        }
        self.motifs.insert(code.to_owned(), form.clone());
        Ok(())
    }

    pub(super) fn function(
        &self,
        name: &str,
        arguments: &[GraphicsArgument],
    ) -> Result<GraphicsResult, String> {
        if name == "MTF" {
            let [GraphicsArgument::Text(code)] = arguments else {
                return Err("LSE: MTF requer um código textual.".to_owned());
            };
            return self
                .motifs
                .get(code)
                .cloned()
                .map(GraphicsResult::Object)
                .ok_or_else(|| format!("LSE: motivo gráfico não definido: {code}"));
        }
        Err(unavailable(name))
    }
}

// The 1982 aide-mémoire lists signatures and operation names. It does not
// specify vector geometry, transformation conventions or page rendering.
// Keep those operations unavailable until their semantics can be verified.
pub(super) fn unavailable(operation: &str) -> String {
    format!(
        "LSE: {operation} requer uma definição gráfica de geometria ou renderização ainda indisponível."
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn declarations_and_motifs_keep_typed_handles() {
        let mut graphics = Graphics::default();
        let form = graphics.declare(GraphicType::Form).unwrap();
        let page = graphics.declare(GraphicType::Page).unwrap();
        assert_ne!(form.handle, page.handle);
        assert!(graphics.define_motif("A", &page).is_err());
        graphics.define_motif("A", &form).unwrap();
        assert_eq!(
            graphics
                .function("MTF", &[GraphicsArgument::Text("A".into())])
                .unwrap(),
            GraphicsResult::Object(form)
        );
        assert!(
            graphics
                .function("MTF", &[GraphicsArgument::Text("B".into())])
                .is_err()
        );
    }

    #[test]
    fn invalid_handles_and_excess_declarations_are_rejected() {
        let mut graphics = Graphics::default();
        let invalid = GraphicValue::new(0, GraphicType::Form);
        assert!(graphics.define_motif("A", &invalid).is_err());
        for _ in 0..MAX_OBJECTS {
            graphics.declare(GraphicType::Form).unwrap();
        }
        assert!(graphics.declare(GraphicType::Page).is_err());
    }

    #[test]
    fn lse_graphics_declarations_and_motifs_execute() {
        use crate::features::execution::{ExecutionEvent, start};
        use crate::languages::model::Language;
        use std::time::Duration;

        let program = start(
            "10 FORME F\n20 PAGE P\n30 MOTIF 'A' = F\n40 F <- MTF('A')\n50 AFFICHER 'ok'".into(),
            Language::Lse,
            None,
            None,
            false,
        );
        let mut output = String::new();
        loop {
            match program.events.recv_timeout(Duration::from_secs(5)).unwrap() {
                ExecutionEvent::Output(text) => output.push_str(&text),
                ExecutionEvent::ReplaceOutput(text) => output = text,
                ExecutionEvent::Finished { result, stopped } => {
                    assert!(!stopped);
                    result.unwrap();
                    assert!(output.contains("ok"));
                    break;
                }
                _ => {}
            }
        }
    }

    #[test]
    fn lse_graphics_report_unspecified_operations() {
        use crate::features::execution::{ExecutionEvent, start};
        use crate::languages::model::Language;
        use std::time::Duration;

        for (source, operation) in [
            ("10 TRACE '1'", "TRACE"),
            ("10 NETTOYER 1", "NETTOYER"),
            ("10 AFFICHER VEC('A', 1, 2)", "VEC"),
        ] {
            let program = start(source.to_owned(), Language::Lse, None, None, false);
            loop {
                if let ExecutionEvent::Finished { result, stopped } =
                    program.events.recv_timeout(Duration::from_secs(5)).unwrap()
                {
                    assert!(!stopped);
                    let errors = result.expect_err("operation requires a graphics definition");
                    assert!(errors[0].message.contains(operation), "{errors:?}");
                    break;
                }
            }
        }
    }
}
