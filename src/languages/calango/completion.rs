use crate::languages::completion::{CompletionAdapter, CompletionCatalog, identifier_at_start};

pub(crate) const LANGUAGE_KEYWORDS: &[&str] = &[
    "algoritmo",
    "principal",
    "fimPrincipal",
    "inteiro",
    "real",
    "logico",
    "caracter",
    "texto",
    "funcao",
    "procedimento",
    "retorna",
    "se",
    "entao",
    "senao",
    "senaoSe",
    "fimSe",
    "escolha",
    "caso",
    "outroCaso",
    "fimEscolha",
    "para",
    "de",
    "ate",
    "passo",
    "faca",
    "fimPara",
    "enquanto",
    "fimEnquanto",
    "interrompa",
    "escreva",
    "escreval",
    "leia",
    "leiaCaracter",
    "verdadeiro",
    "falso",
    "e",
    "ou",
    "nao",
];

pub(crate) fn catalog() -> CompletionCatalog {
    let (keywords, functions, snippets) = (
        &[
            "algoritmo",
            "principal",
            "fimPrincipal",
            "inteiro",
            "real",
            "logico",
            "caracter",
            "texto",
            "funcao",
            "procedimento",
            "retorna",
            "se",
            "entao",
            "senaoSe",
            "senao",
            "fimSe",
            "escolha",
            "caso",
            "outroCaso",
            "fimEscolha",
            "enquanto",
            "faca",
            "fimEnquanto",
            "para",
            "de",
            "ate",
            "passo",
            "fimPara",
            "interrompa",
            "verdadeiro",
            "falso",
            "e",
            "ou",
            "nao",
        ],
        &[
            "escreva",
            "escreval",
            "leia",
            "leiaCaracter",
            "limpaTela",
            "abs",
            "aleatorio",
            "asciiCaracter",
            "caracterAscii",
            "caracterTexto",
            "comparaTexto",
            "convCaractTexto",
            "convTextoCaract",
            "copia",
            "exp",
            "maiusculo",
            "maiusculoCaracter",
            "minusculo",
            "minusculoCaracter",
            "pi",
            "raizQuadrada",
            "tamanhoTexto",
        ],
        &[],
    );
    CompletionCatalog {
        keywords,
        functions,
        snippets,
    }
}

pub(crate) fn declared_identifiers(source: &str, _: usize) -> Vec<String> {
    let types = &["inteiro", "real", "logico", "caracter", "texto"][..];
    let mut names = Vec::new();
    for line in source.lines() {
        let line = line
            .split("//")
            .next()
            .unwrap_or_default()
            .split('#')
            .next()
            .unwrap_or_default()
            .trim();
        if line.is_empty() {
            continue;
        }
        let mut parts = line.split_whitespace();
        let first = parts.next().unwrap_or_default();
        let declaration = if types.contains(&first) {
            parts.next()
        } else if first == "funcao" || first == "procedimento" {
            parts.find(|part| !types.contains(part))
        } else {
            None
        };
        let Some(declaration) = declaration else {
            continue;
        };
        let name = identifier_at_start(declaration);
        if !name.is_empty() && !names.iter().any(|existing| existing == name) {
            names.push(name.to_owned());
        }
    }
    names
}

pub(crate) static ADAPTER: CompletionAdapter =
    CompletionAdapter::new(catalog, declared_identifiers);
