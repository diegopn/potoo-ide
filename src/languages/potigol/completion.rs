use crate::languages::completion::{
    CompletionAdapter, CompletionCatalog, CompletionSnippet, LibraryImportContext,
    identifier_at_start, line_bounds,
};

pub(crate) const LANGUAGE_KEYWORDS: &[&str] = &[
    "def",
    "var",
    "tipo",
    "escreva",
    "imprima",
    "retorne",
    "enquanto",
    "para",
    "faça",
    "faca",
    "de",
    "até",
    "ate",
    "passo",
    "em",
    "se",
    "então",
    "entao",
    "senãose",
    "senaose",
    "senão",
    "senao",
    "escolha",
    "caso",
    "gere",
    "fim",
    "verdadeiro",
    "falso",
    "e",
    "ou",
    "não",
    "nao",
    "div",
    "mod",
];

pub(crate) fn catalog() -> CompletionCatalog {
    let (keywords, functions, snippets) = (
        &[
            "def", "const", "Nada", "Inteiro", "Real", "Texto", "Lógico", "Logico", "Lista",
            "Matriz", "Cubo", "faça", "até", "senãose", "abstrato",
        ],
        &[
            "escreva",
            "imprima",
            "leia_texto",
            "leia_inteiro",
            "leia_real",
            "leia_logico",
            "leia_caracter",
            "abs",
            "sqrt",
            "sen",
            "cos",
            "tan",
            "tg",
            "arcsen",
            "arccos",
            "arctg",
            "raiz",
            "leia_numero",
            "leia_número",
            "leia_inteiros",
            "leia_reais",
            "leia_numeros",
            "leia_números",
            "leia_textos",
            "eof",
            "PI",
            "min",
            "menor",
            "max",
            "maior",
            "log",
            "log10",
        ],
        POTIGOL_SNIPPETS,
    );
    CompletionCatalog {
        keywords,
        functions,
        snippets,
    }
}

const POTIGOL_LIBRARIES: &[&str] = &["jerimum"];

const POTIGOL_SNIPPETS: &[CompletionSnippet] = &[
    CompletionSnippet {
        label: "escreva",
        text: "escreva \"⟪cursor⟫\"",
    },
    CompletionSnippet {
        label: "se · condição",
        text: "se ⟪cursor⟫ então\n  escreva \"sim\"\nsenão\n  escreva \"não\"\nfim",
    },
    CompletionSnippet {
        label: "def · função",
        text: "def nome: Nada\n  ⟪cursor⟫\nfim",
    },
    CompletionSnippet {
        label: "use · biblioteca",
        text: "use \"⟪cursor⟫\"",
    },
];

pub(crate) fn declared_identifiers(source: &str, _: usize) -> Vec<String> {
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
        let declaration = line
            .strip_prefix("var ")
            .or_else(|| line.strip_prefix("const "))
            .or_else(|| line.strip_prefix("def "));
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

pub(crate) fn library_import_context(
    chars: &[char],
    cursor: usize,
) -> Option<LibraryImportContext> {
    let (start, prefix, needs_quote) = potigol_library_context(chars, cursor)?;
    Some(LibraryImportContext {
        detail: "Biblioteca Potigol",
        start,
        prefix,
        needs_quote,
    })
}

pub(crate) fn library_members(source: &str, cursor: usize, owner: &str) -> &'static [&'static str] {
    if !potigol_jerimum_imported(source, cursor) {
        return &[];
    }
    let members = potigol_members(owner);
    if !members.is_empty() {
        return members;
    }
    if graphics_parameter_at_cursor(source, cursor, owner) {
        return super::jerimum::GRAPHICS_METHODS;
    }
    &[]
}

pub(crate) fn libraries() -> &'static [&'static str] {
    POTIGOL_LIBRARIES
}

fn potigol_library_context(chars: &[char], cursor: usize) -> Option<(usize, String, bool)> {
    let (line_start, line_end) = line_bounds(chars, cursor);
    let before: String = chars[line_start..cursor].iter().collect();
    let after: String = chars[cursor..line_end].iter().collect();
    let trimmed = before.trim_start();
    let rest = trimmed.strip_prefix("use")?;
    if !rest.chars().next().is_some_and(char::is_whitespace) {
        return None;
    }
    let whitespace = rest
        .chars()
        .take_while(|character| character.is_whitespace())
        .count();
    let after_use: String = rest.chars().skip(whitespace).collect();
    if !after_use.starts_with('"') || after_use[1..].contains('"') {
        return None;
    }
    let leading = before
        .chars()
        .take_while(|character| character.is_whitespace())
        .count();
    let quote = line_start + leading + 3 + whitespace;
    let start = quote + 1;
    let prefix: String = chars[start..cursor].iter().collect();
    Some((start, prefix, !after.contains('"')))
}

fn potigol_jerimum_imported(source: &str, cursor: usize) -> bool {
    let end = source
        .char_indices()
        .nth(cursor)
        .map_or(source.len(), |(byte, _)| byte);
    let prefix = &source[..end];
    let mut offset = 0;
    for line in prefix.split_inclusive('\n') {
        offset += line.len();
        if !line.trim_start().starts_with("use") {
            continue;
        }
        // Parse through the candidate to reject comments, strings and nested imports.
        if let Ok(program) = potoo_potigol_interpreter::parse(&prefix[..offset])
            && program.statements.iter().any(|statement| {
                matches!(&statement.kind, potoo_potigol_interpreter::ast::StmtKind::Import(name) if name == "jerimum")
            })
        {
            return true;
        }
    }
    false
}

fn potigol_members(owner: &str) -> &'static [&'static str] {
    match owner {
        "jogo" | "Jogo" => &[
            "titulo",
            "largura",
            "altura",
            "fps",
            "iniciar",
            "distância",
            "distancia",
            "projeção_X",
            "projeção_Y",
        ],
        "teclado" | "Teclado" => &[
            "TECLA_ESPACO",
            "TECLA_ENTER",
            "TECLA_PARA_CIMA",
            "TECLA_PARA_BAIXO",
            "TECLA_PARA_ESQUERDA",
            "TECLA_PARA_DIREITA",
            "TECLA_W",
            "TECLA_A",
            "TECLA_S",
            "TECLA_D",
        ],
        "mouse" | "Mouse" => &["BOTAO_ESQUERDO", "BOTAO_DIREITO", "x", "y"],
        "relógio" | "relogio" | "Relógio" | "Relogio" => &["agora", "milisegundos"],
        "Desenho" => &["incluir", "desenhe"],
        "Arquivo" => &["leia"],
        "Cor" | "cor" => &[
            "AMARELO",
            "AZUL",
            "BRANCO",
            "CIANO",
            "CINZA",
            "CINZA_CLARO",
            "CINZA_ESCURO",
            "LARANJA",
            "MAGENTA",
            "PRETO",
            "ROSA",
            "VERDE",
            "VERMELHO",
        ],
        "Imagem" => &["fatie"],
        _ => &[],
    }
}

fn graphics_parameter_at_cursor(source: &str, cursor: usize, owner: &str) -> bool {
    let byte = source
        .char_indices()
        .nth(cursor)
        .map_or(source.len(), |(byte, _)| byte);
    let start = source[..byte].rfind('\n').map_or(0, |offset| offset + 1);
    let end = source[byte..]
        .find('\n')
        .map_or(source.len(), |offset| byte + offset);
    let line = source[..start]
        .bytes()
        .filter(|byte| *byte == b'\n')
        .count()
        + 1;
    // Replace the incomplete member access while retaining the surrounding scope.
    let repaired = format!("{}0{}", &source[..start], &source[end..]);
    potoo_potigol_interpreter::parse(&repaired).is_ok_and(|program| {
        super::learning::graphics_receiver_at_line(&program, line, Some(owner))
    })
}

#[cfg(test)]
#[path = "completion_tests.rs"]
mod tests;

pub(crate) static ADAPTER: CompletionAdapter = CompletionAdapter {
    library_import_context: Some(library_import_context),
    libraries: Some(libraries),
    library_members: Some(library_members),
    ..CompletionAdapter::new(catalog, declared_identifiers)
};
