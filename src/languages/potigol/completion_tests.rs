use super::*;

fn at_end(source: &str, owner: &str) -> &'static [&'static str] {
    library_members(source, source.chars().count(), owner)
}

#[test]
fn jerimum_completion_requires_an_active_top_level_import() {
    for source in [
        "use \"jerimum\" # biblioteca\njogo.",
        "# ação\r\nuse   \"jerimum\"\r\njogo.",
    ] {
        assert!(at_end(source, "jogo").contains(&"iniciar"), "{source}");
    }
    for source in [
        "jogo.",
        "# use \"jerimum\"\njogo.",
        "texto = \"use \\\"jerimum\\\"\"\njogo.",
        "use \"Jerimum\"\njogo.",
        "se verdadeiro então\n  use \"jerimum\"\nfim\njogo.",
    ] {
        assert!(at_end(source, "jogo").is_empty(), "{source}");
    }
}

#[test]
fn jerimum_graphics_completion_requires_a_typed_parameter_in_scope() {
    let source = "use \"jerimum\"\ndef desenhe(g: Graphics2D): Nada\n  g.\nfim\nescreva 1";
    let cursor = source[..source.find("g.").unwrap() + 2].chars().count();
    let members = library_members(source, cursor, "g");
    for name in [
        "setColor",
        "getColor",
        "drawLine",
        "fillRect",
        "drawString",
        "drawImage",
    ] {
        assert!(members.contains(&name), "{name}");
    }
    assert!(at_end(source, "g").is_empty());
    assert!(library_members(source, cursor, "outro").is_empty());
    assert!(library_members(source, cursor, "Graphics2D").is_empty());

    let untyped = "use \"jerimum\"\ndef desenhe(g: Inteiro): Nada\n  g.\nfim";
    let cursor = untyped[..untyped.find("g.").unwrap() + 2].chars().count();
    assert!(library_members(untyped, cursor, "g").is_empty());
}
