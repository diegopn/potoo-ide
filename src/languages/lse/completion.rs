use crate::languages::completion::{
    CompletionAdapter, CompletionCatalog, CompletionSnippet, collect_identifiers,
};

const SNIPPETS: &[CompletionSnippet] = &[
    CompletionSnippet {
        label: "SI",
        text: "10 SI ⟪cursor⟫ ALORS ALLER EN 30\n20 ALLER EN 40\n30 AFFICHER 'Oui'\n40 TERMINER",
    },
    CompletionSnippet {
        label: "AFFICHER",
        text: "10 AFFICHER ⟪cursor⟫\n20 TERMINER",
    },
    CompletionSnippet {
        label: "LIRE",
        text: "10 LIRE ⟪cursor⟫X\n20 AFFICHER X\n30 TERMINER",
    },
    CompletionSnippet {
        label: "FAIRE",
        text: "10 FAIRE 30 POUR ⟪cursor⟫I <- 1 PAS 1 JUSQUA 10\n20 AFFICHER I\n30 I <- I\n40 TERMINER",
    },
    CompletionSnippet {
        label: "PROCEDURE",
        text: "10 X <- &⟪cursor⟫DBL(2)\n20 AFFICHER X\n30 TERMINER\n100 PROCEDURE &DBL(N) LOCAL N\n110 RESULTAT N * 2\n120 RETOUR",
    },
];

fn catalog() -> CompletionCatalog {
    CompletionCatalog {
        keywords: super::LANGUAGE_KEYWORDS,
        functions: &[
            "RAC", "ABS", "ENT", "SIN", "COS", "TAN", "EXP", "LGN", "ATG", "ALE", "ICH", "TMA",
            "TMI", "REP", "CCA", "EQC", "LGR", "POS", "RCC", "SCH", "MCH", "PTR", "GRL", "CNB",
            "EQN", "SKP", "DAT", "TEM", "TZL", "NIV", "TYP", "IND",
        ],
        snippets: SNIPPETS,
    }
}

fn identifiers(source: &str, _: usize) -> Vec<String> {
    collect_identifiers(
        &super::views::without_literals_and_comments(source),
        |line, add| {
            let Some(line) = super::views::statement(line) else {
                return;
            };
            if let Some((target, _)) = line.split_once('←').or_else(|| line.split_once("<-")) {
                add(target);
            }
        },
    )
}

pub(crate) static ADAPTER: CompletionAdapter = CompletionAdapter::new(catalog, identifiers);

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn snippets_parse_as_numbered_programs() {
        for snippet in SNIPPETS {
            let replacement = match snippet.label {
                "SI" => "X = 1",
                "AFFICHER" => "1",
                _ => "",
            };
            let source = snippet.text.replace("⟪cursor⟫", replacement);
            potoo_lse_interpreter::parse(&source)
                .unwrap_or_else(|errors| panic!("{}: {errors:?}", snippet.label));
        }
    }
}
