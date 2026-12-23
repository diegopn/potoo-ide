use crate::languages::completion::{
    CompletionAdapter, CompletionCatalog, CompletionSnippet, LibraryImportContext, current_word,
    identifier_at_start, line_bounds,
};

pub(crate) const LANGUAGE_KEYWORDS: &[&str] = &[
    "programa", "funcao", "inicio", "inteiro", "escreva", "leia", "se", "senao",
];

pub(crate) fn catalog() -> CompletionCatalog {
    let (keywords, functions, snippets) = (
        &[
            "inclua",
            "biblioteca",
            "cadeia",
            "caracter",
            "logico",
            "real",
            "vazio",
            "const",
            "enquanto",
            "faca",
            "para",
            "escolha",
            "caso",
            "pare",
            "retorne",
        ],
        &["escreva", "leia", "limpa"],
        PORTUGOL_SNIPPETS,
    );
    CompletionCatalog {
        keywords,
        functions,
        snippets,
    }
}

const PORTUGOL_LIBRARIES: &[&str] = &[
    "Arquivos",
    "Calendario",
    "Graficos",
    "Internet",
    "Matematica",
    "Mouse",
    "Objetos",
    "ServicosWeb",
    "Sons",
    "Teclado",
    "Texto",
    "Tipos",
    "Util",
];

const PORTUGOL_SNIPPETS: &[CompletionSnippet] = &[
    CompletionSnippet {
        label: "programa · estrutura inicial",
        text: "programa {\n  funcao inicio() {\n    escreva(\"⟪cursor⟫\")\n  }\n}",
    },
    CompletionSnippet {
        label: "se · condição",
        text: "se (⟪cursor⟫) {\n  \n} senao {\n  \n}",
    },
    CompletionSnippet {
        label: "enquanto · laço",
        text: "enquanto (⟪cursor⟫) {\n  \n}",
    },
    CompletionSnippet {
        label: "escreva",
        text: "escreva(\"⟪cursor⟫\")",
    },
];

pub(crate) fn declared_identifiers(source: &str, _: usize) -> Vec<String> {
    let types = &["inteiro", "real", "logico", "caracter", "cadeia"][..];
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
        let declaration = if first == "funcao" || first == "função" {
            parts.next()
        } else if types.contains(&first) {
            parts.next()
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

pub(crate) fn library_import_context(
    chars: &[char],
    cursor: usize,
) -> Option<LibraryImportContext> {
    let (start, prefix) = portugol_library_context(chars, cursor)?;
    Some(LibraryImportContext {
        detail: "Biblioteca Portugol 2.0",
        start,
        prefix,
        needs_quote: false,
    })
}

pub(crate) fn library_members(source: &str, cursor: usize, owner: &str) -> &'static [&'static str] {
    portugol_imports(source, cursor)
        .into_iter()
        .find(|(_, alias)| alias.eq_ignore_ascii_case(owner))
        .map(|(library, _)| portugol_library_members(&library))
        .unwrap_or(&[])
}

pub(crate) fn libraries() -> &'static [&'static str] {
    PORTUGOL_LIBRARIES
}

fn portugol_library_context(chars: &[char], cursor: usize) -> Option<(usize, String)> {
    let (line_start, _) = line_bounds(chars, cursor);
    let before: String = chars[line_start..cursor].iter().collect();
    let trimmed = before.trim_start();
    let rest = trimmed.strip_prefix("inclua biblioteca")?;
    if !rest.chars().next().is_some_and(char::is_whitespace) || rest.contains("-->") {
        return None;
    }
    let (word_start, prefix) = current_word(chars, cursor);
    if prefix.is_empty() && !rest.trim().is_empty() {
        return None;
    }
    Some((word_start, prefix))
}

fn portugol_imports(source: &str, cursor: usize) -> Vec<(String, String)> {
    let prefix: String = source.chars().take(cursor).collect();
    prefix
        .lines()
        .filter_map(|line| {
            let line = line.split("//").next().unwrap_or_default().trim();
            let declaration = line.strip_prefix("inclua biblioteca ")?;
            let mut parts = declaration.split_whitespace();
            let library = parts.next()?.trim_end_matches(';');
            if !PORTUGOL_LIBRARIES.contains(&library) {
                return None;
            }
            let remaining: Vec<_> = parts.collect();
            let alias = remaining
                .windows(2)
                .find(|parts| parts[0] == "-->")
                .and_then(|parts| parts.get(1).copied())
                .unwrap_or(library);
            Some((library.to_owned(), alias.trim_end_matches(';').to_owned()))
        })
        .collect()
}

fn portugol_library_members(library: &str) -> &'static [&'static str] {
    match library {
        "Arquivos" => &[
            "abrir_arquivo",
            "escrever_linha",
            "fechar_arquivo",
            "fim_arquivo",
            "ler_linha",
            "substituir_texto",
            "arquivo_existe",
            "apagar_arquivo",
            "criar_pasta",
            "selecionar_arquivo",
            "listar_pastas",
            "listar_arquivos",
            "listar_arquivos_por_tipo",
            "MODO_LEITURA",
            "MODO_ESCRITA",
            "MODO_ACRESCENTAR",
        ],
        "Calendario" => &[
            "dia_mes_atual",
            "dia_semana_atual",
            "mes_atual",
            "ano_atual",
            "minuto_atual",
            "segundo_atual",
            "milisegundo_atual",
            "hora_atual",
            "dia_semana_completo",
            "dia_semana_curto",
            "dia_semana_abreviado",
            "DIA_DOMINGO",
            "DIA_SEGUNDA_FEIRA",
            "DIA_TERCA_FEIRA",
            "DIA_QUARTA_FEIRA",
            "DIA_QUINTA_FEIRA",
            "DIA_SEXTA_FEIRA",
            "DIA_SABADO",
            "MES_JANEIRO",
            "MES_FEVEREIRO",
            "MES_MARCO",
            "MES_ABRIL",
            "MES_MAIO",
            "MES_JUNHO",
            "MES_JULHO",
            "MES_AGOSTO",
            "MES_SETEMBRO",
            "MES_OUTUBRO",
            "MES_NOVEMBRO",
            "MES_DEZEMBRO",
        ],
        "Graficos" => &[
            "iniciar_modo_grafico",
            "definir_dimensoes_janela",
            "definir_titulo_janela",
            "renderizar_imagem",
            "carregar_imagem",
            "carregar_fonte",
            "definir_fonte_texto",
            "largura_texto",
            "altura_texto",
            "definir_icone_janela",
            "definir_cor",
            "definir_rotacao",
            "definir_tamanho_texto",
            "definir_opacidade",
            "definir_estilo_texto",
            "desenhar_texto",
            "desenhar_poligono",
            "desenhar_retangulo",
            "desenhar_elipse",
            "desenhar_ponto",
            "desenhar_linha",
            "transformar_imagem",
            "redimensionar_imagem",
            "obter_cor_pixel",
            "obter_RGB",
            "transformar_porcao_imagem",
            "desenhar_imagem",
            "desenhar_quadro_atual_gif",
            "salvar_imagem",
            "desenhar_porcao_imagem",
            "obter_intervalo_gif",
            "obter_numero_quadros_gif",
            "obter_numero_quadro_atual_gif",
            "liberar_imagem",
            "proximo_frame_gif",
            "largura_imagem",
            "altura_imagem",
            "obter_quadro_gif",
            "definir_quadro_gif",
            "definir_gradiente",
            "criar_cor",
            "largura_janela",
            "altura_janela",
            "largura_tela",
            "altura_tela",
            "fechar_janela",
            "minimizar_janela",
            "restaurar_janela",
            "ocultar_borda_janela",
            "exibir_borda_janela",
            "encerrar_modo_grafico",
            "limpar",
            "renderizar",
            "entrar_modo_tela_cheia",
            "sair_modo_tela_cheia",
            "COR_PRETO",
            "COR_BRANCO",
            "COR_AZUL",
            "COR_VERMELHO",
            "COR_VERDE",
            "COR_AMARELO",
            "GRADIENTE_DIREITA",
            "GRADIENTE_ESQUERDA",
            "GRADIENTE_ACIMA",
            "GRADIENTE_ABAIXO",
            "GRADIENTE_INFERIOR_DIREITO",
            "GRADIENTE_INFERIOR_ESQUERDO",
            "GRADIENTE_SUPERIOR_DIREITO",
            "GRADIENTE_SUPERIOR_ESQUERDO",
            "CANAL_R",
            "CANAL_G",
            "CANAL_B",
        ],
        "Internet" => &[
            "definir_tempo_limite",
            "obter_texto",
            "endereco_disponivel",
            "baixar_imagem",
        ],
        "Matematica" => &[
            "arredondar",
            "potencia",
            "raiz",
            "logaritmo",
            "maior_numero",
            "menor_numero",
            "seno",
            "cosseno",
            "tangente",
            "valor_absoluto",
            "PI",
        ],
        "Mouse" => &[
            "botao_pressionado",
            "algum_botao_pressionado",
            "ler_botao",
            "posicao_x",
            "posicao_y",
            "ocultar_cursor",
            "exibir_cursor",
            "BOTAO_ESQUERDO",
            "BOTAO_DIREITO",
            "BOTAO_MEIO",
        ],
        "Objetos" => &[
            "criar_objeto",
            "liberar",
            "criar_objeto_via_json",
            "criar_objeto_via_xml",
            "liberar_objeto",
            "obter_json",
            "atribuir_propriedade",
            "obter_propriedade_tipo_inteiro",
            "obter_propriedade_tipo_real",
            "obter_propriedade_tipo_logico",
            "obter_propriedade_tipo_caracter",
            "obter_propriedade_tipo_cadeia",
            "obter_propriedade_tipo_objeto",
            "obter_tamanho_vetor_propriedade",
            "contem_propriedade",
            "tipo_propriedade",
            "obter_propriedade_tipo_objeto_em_vetor",
            "obter_propriedade_tipo_caracter_em_vetor",
            "obter_propriedade_tipo_logico_em_vetor",
            "obter_propriedade_tipo_real_em_vetor",
            "obter_propriedade_tipo_inteiro_em_vetor",
            "obter_propriedade_tipo_cadeia_em_vetor",
            "TIPO_INTEIRO",
            "TIPO_CADEIA",
            "TIPO_CARACTER",
            "TIPO_REAL",
            "TIPO_LOGICO",
            "TIPO_OBJETO",
            "TIPO_VETOR",
        ],
        "ServicosWeb" => &[
            "obter_dados",
            "excluir_dados",
            "abrir_conexao",
            "adicionar_parametros",
            "publicar_dados",
            "atualizar_dados",
            "adicionar_cabecalho",
            "fazer_requisicao",
            "OBTER",
            "PUBLICAR",
            "ATUALIZAR",
            "EXCLUIR",
        ],
        "Sons" => &[
            "carregar_som",
            "liberar_som",
            "pausar_som",
            "interromper_som",
            "definir_volume",
            "obter_tamanho_musica",
            "obter_posicao_atual_musica",
            "obter_volume_reproducao",
            "reproduzir_som",
            "obter_volume",
            "definir_posicao_atual_musica",
            "definir_volume_reproducao",
        ],
        "Teclado" => &[
            "tecla_pressionada",
            "caracter_tecla",
            "alguma_tecla_pressionada",
            "ler_tecla",
            "TECLA_ENTER",
            "TECLA_BACKSPACE",
            "TECLA_TAB",
            "TECLA_CANCELAR",
            "TECLA_LIMPAR",
            "TECLA_SHIFT",
            "TECLA_CONTROL",
            "TECLA_ALT",
            "TECLA_PAUSE",
            "TECLA_CAPS_LOCK",
            "TECLA_ESC",
            "TECLA_ESPACO",
            "TECLA_PAGE_UP",
            "TECLA_PAGE_DOWN",
            "TECLA_END",
            "TECLA_HOME",
            "TECLA_SETA_ESQUERDA",
            "TECLA_SETA_ACIMA",
            "TECLA_SETA_DIREITA",
            "TECLA_SETA_ABAIXO",
            "TECLA_VIRGULA",
            "TECLA_MENOS",
            "TECLA_PONTO_FINAL",
            "TECLA_BARRA",
            "TECLA_0",
            "TECLA_1",
            "TECLA_2",
            "TECLA_3",
            "TECLA_4",
            "TECLA_5",
            "TECLA_6",
            "TECLA_7",
            "TECLA_8",
            "TECLA_9",
            "TECLA_PONTO_VIRGULA",
            "TECLA_IGUAL",
            "TECLA_A",
            "TECLA_B",
            "TECLA_C",
            "TECLA_D",
            "TECLA_E",
            "TECLA_F",
            "TECLA_G",
            "TECLA_H",
            "TECLA_I",
            "TECLA_J",
            "TECLA_K",
            "TECLA_L",
            "TECLA_M",
            "TECLA_N",
            "TECLA_O",
            "TECLA_P",
            "TECLA_Q",
            "TECLA_R",
            "TECLA_S",
            "TECLA_T",
            "TECLA_U",
            "TECLA_V",
            "TECLA_W",
            "TECLA_X",
            "TECLA_Y",
            "TECLA_Z",
            "TECLA_ABRE_COLCHETES",
            "TECLA_BARRA_INVERTIDA",
            "TECLA_FECHA_COLCHETES",
            "TECLA_0_NUM",
            "TECLA_1_NUM",
            "TECLA_2_NUM",
            "TECLA_3_NUM",
            "TECLA_4_NUM",
            "TECLA_5_NUM",
            "TECLA_6_NUM",
            "TECLA_7_NUM",
            "TECLA_8_NUM",
            "TECLA_9_NUM",
            "TECLA_MULTIPLICACAO",
            "TECLA_ADICAO",
            "TECLA_NUM_SEPARADOR_DECIMAL",
            "TECLA_SUBTRACAO",
            "TECLA_DECIMAL",
            "TECLA_DIVISAO",
            "TECLA_DELETAR",
            "TECLA_NUM_LOCK",
            "TECLA_SCROLL_LOCK",
            "TECLA_F1",
            "TECLA_F2",
            "TECLA_F3",
            "TECLA_F4",
            "TECLA_F5",
            "TECLA_F6",
            "TECLA_F7",
            "TECLA_F8",
            "TECLA_F9",
            "TECLA_F10",
            "TECLA_F11",
            "TECLA_F12",
            "TECLA_F13",
            "TECLA_F14",
            "TECLA_F15",
            "TECLA_F16",
            "TECLA_F17",
            "TECLA_F18",
            "TECLA_F19",
            "TECLA_F20",
            "TECLA_F21",
            "TECLA_F22",
            "TECLA_F23",
            "TECLA_F24",
            "TECLA_PRINTSCREEN",
            "TECLA_INSERT",
            "TECLA_AJUDA",
            "TECLA_WINDOWS",
            "TECLA_MENU_CONTEXTO",
        ],
        "Texto" => &[
            "numero_caracteres",
            "caixa_alta",
            "caixa_baixa",
            "posicao_texto",
            "substituir",
            "preencher_a_esquerda",
            "extrair_subtexto",
            "obter_caracter",
        ],
        "Tipos" => &[
            "cadeia_e_real",
            "cadeia_e_logico",
            "cadeia_e_caracter",
            "cadeia_para_caracter",
            "cadeia_para_real",
            "cadeia_para_logico",
            "cadeia_e_inteiro",
            "cadeia_para_inteiro",
            "inteiro_e_caracter",
            "inteiro_para_caracter",
            "inteiro_para_logico",
            "inteiro_para_real",
            "inteiro_para_cadeia",
            "caracter_e_inteiro",
            "caracter_e_logico",
            "caracter_para_cadeia",
            "caracter_para_inteiro",
            "caracter_para_logico",
            "logico_para_cadeia",
            "logico_para_inteiro",
            "logico_para_caracter",
            "real_para_cadeia",
            "real_para_inteiro",
        ],
        "Util" => &[
            "numero_elementos",
            "numero_linhas",
            "numero_colunas",
            "sorteia",
            "aguarde",
            "tempo_decorrido",
            "obter_diretorio_usuario",
        ],
        _ => &[],
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashSet;

    #[test]
    fn library_completion_includes_registered_members_and_constants() {
        for library in PORTUGOL_LIBRARIES {
            let members = portugol_library_members(library);
            assert!(!members.is_empty(), "{library}");
            assert_eq!(
                members.iter().collect::<HashSet<_>>().len(),
                members.len(),
                "{library}"
            );
        }
        let source = "programa {\n inclua biblioteca Graficos --> g\n funcao inicio() { g. }\n}";
        let cursor = source
            .chars()
            .position(|character| character == '}')
            .unwrap();
        let members = library_members(source, cursor, "g");
        for member in [
            "COR_VERDE",
            "CANAL_R",
            "desenhar_poligono",
            "carregar_fonte",
            "obter_RGB",
        ] {
            assert!(members.contains(&member), "{member}");
        }
        assert!(portugol_library_members("Teclado").contains(&"TECLA_ENTER"));
        assert!(portugol_library_members("Objetos").contains(&"obter_tamanho_vetor_propriedade"));
        assert!(portugol_library_members("Arquivos").contains(&"MODO_ACRESCENTAR"));
        assert!(portugol_library_members("Calendario").contains(&"MES_JANEIRO"));
        assert!(portugol_library_members("Sons").contains(&"obter_volume_reproducao"));
    }
}

pub(crate) static ADAPTER: CompletionAdapter = CompletionAdapter {
    library_import_context: Some(library_import_context),
    libraries: Some(libraries),
    library_members: Some(library_members),
    ..CompletionAdapter::new(catalog, declared_identifiers)
};
