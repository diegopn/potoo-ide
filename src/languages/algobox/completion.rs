use crate::languages::completion::{
    CompletionAdapter, CompletionCatalog, CompletionSnippet, collect_identifiers,
};

const SNIPPETS: &[CompletionSnippet] = &[
    CompletionSnippet {
        label: "SI",
        text: "SI (⟪cursor⟫) ALORS\nDEBUT_SI\n  \nFIN_SI",
    },
    CompletionSnippet {
        label: "POUR",
        text: "POUR ⟪cursor⟫ ALLANT_DE 1 A 10\nDEBUT_POUR\n  \nFIN_POUR",
    },
    CompletionSnippet {
        label: "AFFICHER",
        text: "AFFICHER ⟪cursor⟫",
    },
    CompletionSnippet {
        label: "SI / SINON",
        text: "SI (VRAI) ALORS\nDEBUT_SI\n  ⟪cursor⟫\nFIN_SI\nSINON\nDEBUT_SINON\n  \nFIN_SINON",
    },
    CompletionSnippet {
        label: "POUR · bloc",
        text: "POUR indice ALLANT_DE 1 A 10\nDEBUT_POUR\n  ⟪cursor⟫\nFIN_POUR",
    },
    CompletionSnippet {
        label: "TANT_QUE · bloc",
        text: "TANT_QUE (FAUX) FAIRE\nDEBUT_TANT_QUE\n  ⟪cursor⟫\nFIN_TANT_QUE",
    },
];

fn catalog() -> CompletionCatalog {
    CompletionCatalog {
        keywords: super::LANGUAGE_KEYWORDS,
        functions: &[
            "SQRT",
            "FLOOR",
            "COS",
            "SIN",
            "TAN",
            "EXP",
            "LOG",
            "ABS",
            "ROUND",
            "ACOS",
            "ASIN",
            "ATAN",
            "RANDOM",
            "MAX",
            "MIN",
            "POW",
            "PARSEINT",
            "PARSEFLOAT",
            "STRING.fromCharCode",
            "ALGOBOX_ARRONDIR",
            "ALGOBOX_ALEA_ENT",
            "ALGOBOX_FACTORIELLE",
            "ALGOBOX_NB_COMBINAISONS",
            "ALGOBOX_COEFF_BINOMIAL",
            "ALGOBOX_LOI_BINOMIALE",
            "ALGOBOX_LOI_NORMALE",
            "ALGOBOX_LOI_NORMALE_CR",
            "ALGOBOX_INVERSE_LOI_NORMALE",
            "ALGOBOX_INVERSE_LOI_NORMALE_CR",
            "ALGOBOX_SOMME",
            "ALGOBOX_MOYENNE",
            "ALGOBOX_VARIANCE",
            "ALGOBOX_ECART_TYPE",
            "ALGOBOX_MEDIANE",
            "ALGOBOX_QUARTILE1",
            "ALGOBOX_QUARTILE3",
            "ALGOBOX_QUARTILE1_BIS",
            "ALGOBOX_QUARTILE3_BIS",
            "ALGOBOX_MINIMUM",
            "ALGOBOX_MAXIMUM",
            "ALGOBOX_POS_MINIMUM",
            "ALGOBOX_POS_MAXIMUM",
        ],
        snippets: SNIPPETS,
    }
}

fn identifiers(source: &str, _: usize) -> Vec<String> {
    collect_identifiers(
        &crate::languages::support::without_literals_and_comments(source),
        |line, add| {
            let upper = line.to_ascii_uppercase();
            if upper.contains(" EST_DU_TYPE ") || upper.contains(" PREND_LA_VALEUR ") {
                add(line);
            }
            if let Some((target, _)) = line.split_once('←').or_else(|| line.split_once("<-")) {
                add(target);
            }
        },
    )
}

pub(crate) static ADAPTER: CompletionAdapter = CompletionAdapter {
    wrap_selection: true,
    ..CompletionAdapter::new(catalog, identifiers)
};

#[cfg(test)]
mod tests {
    use super::SNIPPETS;

    #[test]
    fn structured_snippets_parse_as_algobox_programs() {
        for snippet in SNIPPETS
            .iter()
            .filter(|snippet| snippet.label.contains(" / ") || snippet.label.contains(" · "))
        {
            let body = snippet.text.replace("⟪cursor⟫", "AFFICHER* 1");
            let source = format!(
                "VARIABLES\nindice EST_DU_TYPE NOMBRE\nDEBUT_ALGORITHME\n{body}\nFIN_ALGORITHME\n"
            );
            potoo_algobox_interpreter::parse(&source)
                .unwrap_or_else(|errors| panic!("{}: {errors:?}", snippet.label));
        }
    }
}
