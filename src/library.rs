//! Biblioteca local de músicas, orações e preces.
//!
//! A biblioteca é um arquivo JSON separado da apresentação, para reutilizar
//! conteúdo em várias missas/apresentações.

use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::model::normalize_text;

/// Cria estrutura inicial e arquivos auxiliares sem sobrescrever dados existentes.
pub fn initialize_support_files_at(app_dir: &Path) -> Result<(), String> {
    let library_dir = app_dir.join("biblioteca");
    for directory in [
        app_dir.to_path_buf(),
        app_dir.join("missas"),
        library_dir.join("musicas"),
        library_dir.join("oracoes"),
        library_dir.join("preces"),
    ] {
        std::fs::create_dir_all(&directory).map_err(|error| {
            format!(
                "Não foi possível criar a pasta \"{}\": {error}",
                directory.display()
            )
        })?;
    }

    let avisos = serde_json::to_vec_pretty(&crate::avisos::AvisosDeck::default())
        .map_err(|error| format!("Não foi possível criar o arquivo padrão de avisos: {error}"))?;
    let modules =
        serde_json::to_vec_pretty(&crate::sorteio::ModulosConfig::default()).map_err(|error| {
            format!("Não foi possível criar a configuração padrão dos módulos: {error}")
        })?;
    for (path, contents) in [
        (app_dir.join("historico.json"), b"[]\n".to_vec()),
        (library_dir.join("avisos.json"), avisos),
        (library_dir.join("modulos.json"), modules),
    ] {
        create_file_if_missing(&path, &contents)?;
    }
    Ok(())
}

fn create_file_if_missing(path: &Path, contents: &[u8]) -> Result<(), String> {
    use std::io::Write;

    let mut file = match std::fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(path)
    {
        Ok(file) => file,
        Err(error) if error.kind() == std::io::ErrorKind::AlreadyExists => return Ok(()),
        Err(error) => {
            return Err(format!(
                "Não foi possível criar o arquivo \"{}\": {error}",
                path.display()
            ));
        }
    };
    file.write_all(contents).map_err(|error| {
        format!(
            "Não foi possível inicializar o arquivo \"{}\": {error}",
            path.display()
        )
    })
}

/// Versão do formato da biblioteca.
pub const LIBRARY_SCHEMA_VERSION: u32 = 1;

fn default_schema() -> u32 {
    LIBRARY_SCHEMA_VERSION
}

/// Tipo de item da biblioteca.
#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq, Default)]
#[serde(rename_all = "snake_case")]
pub enum LibraryItemKind {
    #[default]
    Musica,
    Oracao,
    Prece,
}

impl LibraryItemKind {
    pub const ALL: [LibraryItemKind; 3] = [
        LibraryItemKind::Musica,
        LibraryItemKind::Oracao,
        LibraryItemKind::Prece,
    ];

    pub fn label(self) -> &'static str {
        match self {
            LibraryItemKind::Musica => "Música",
            LibraryItemKind::Oracao => "Oração",
            LibraryItemKind::Prece => "Prece",
        }
    }

    pub fn folder_name(self) -> &'static str {
        match self {
            LibraryItemKind::Musica => "musicas",
            LibraryItemKind::Oracao => "oracoes",
            LibraryItemKind::Prece => "preces",
        }
    }
}

/// Um item cadastrável da biblioteca.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Default)]
pub struct LibraryItem {
    #[serde(default)]
    pub id: u64,
    #[serde(default)]
    pub title: String,
    #[serde(default)]
    pub kind: LibraryItemKind,
    /// Texto completo (letra/oração/prece). Blocos separados por linha em branco.
    #[serde(default)]
    pub content: String,
    /// Fonte/autor (opcional). Ex.: "Músicas Católicas / cifraclub.com.br".
    #[serde(default)]
    pub source: String,
    /// Tags livres, separadas por vírgula/espaço (opcional).
    #[serde(default)]
    pub tags: String,
    /// Seção sugerida da missa (opcional).
    #[serde(default)]
    pub suggested_section: String,
}

impl LibraryItem {
    pub fn new(id: u64, kind: LibraryItemKind) -> Self {
        Self {
            id,
            title: String::new(),
            kind,
            content: String::new(),
            source: String::new(),
            tags: String::new(),
            suggested_section: String::new(),
        }
    }

    /// Texto usado para busca (normalizado).
    pub fn searchable_text(&self) -> String {
        format!(
            "{}\n{}\n{}\n{}",
            self.title, self.content, self.source, self.tags
        )
    }
}

/// Biblioteca local.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct Library {
    #[serde(default = "default_schema")]
    pub schema: u32,
    #[serde(default)]
    pub items: Vec<LibraryItem>,
}

impl Default for Library {
    fn default() -> Self {
        Self {
            schema: LIBRARY_SCHEMA_VERSION,
            items: Vec::new(),
        }
    }
}

impl Library {
    pub fn new_empty() -> Self {
        Self::default()
    }

    pub fn next_id(&self) -> u64 {
        self.items.iter().map(|item| item.id).max().unwrap_or(0) + 1
    }

    pub fn add_item(&mut self, item: LibraryItem) -> usize {
        self.items.push(item);
        self.items.len() - 1
    }

    pub fn remove_item(&mut self, index: usize) -> Option<LibraryItem> {
        if index < self.items.len() {
            Some(self.items.remove(index))
        } else {
            None
        }
    }

    pub fn duplicate_item(&mut self, index: usize) -> Option<usize> {
        let mut item = self.items.get(index)?.clone();
        item.id = self.next_id();
        if item.title.trim().is_empty() {
            item.title = "Cópia".to_string();
        } else {
            item.title = format!("{} (cópia)", item.title.trim());
        }
        let insert_at = (index + 1).min(self.items.len());
        self.items.insert(insert_at, item);
        Some(insert_at)
    }

    /// Busca itens por título/trecho/conteúdo. Retorna índices ordenados por relevância.
    pub fn search(&self, query: &str) -> Vec<usize> {
        let query = normalize_text(query);
        let terms: Vec<&str> = query.split_whitespace().filter(|t| !t.is_empty()).collect();
        if terms.is_empty() {
            return (0..self.items.len()).collect();
        }
        let mut scored: Vec<(usize, i32)> = self
            .items
            .iter()
            .enumerate()
            .filter_map(|(index, item)| {
                let title = normalize_text(&item.title);
                let content = normalize_text(&item.content);
                let meta = normalize_text(&format!("{} {}", item.source, item.tags));
                let mut score = 0i32;
                for term in &terms {
                    let mut matched = false;
                    if title.contains(term) {
                        score += 10;
                        matched = true;
                        if title.starts_with(term) {
                            score += 3;
                        }
                    }
                    if content.contains(term) {
                        score += 4;
                        matched = true;
                    }
                    if meta.contains(term) {
                        score += 2;
                        matched = true;
                    }
                    if !matched {
                        return None;
                    }
                }
                Some((index, score))
            })
            .collect();
        scored.sort_by(|a, b| b.1.cmp(&a.1).then_with(|| a.0.cmp(&b.0)));
        scored.into_iter().map(|(index, _)| index).collect()
    }

    /// Busca e devolve referências (até `limit`).
    pub fn suggestions(&self, query: &str, limit: usize) -> Vec<usize> {
        let mut results = self.search(query);
        results.truncate(limit);
        results
    }
}

/// Divide o conteúdo em blocos de slide (separados por uma ou mais linhas em branco).
/// Linhas dentro de um bloco são preservadas.
pub fn split_content_blocks(content: &str) -> Vec<String> {
    let normalized = content.replace("\r\n", "\n").replace('\r', "\n");
    let mut blocks: Vec<String> = Vec::new();
    let mut current: Vec<String> = Vec::new();

    for line in normalized.lines() {
        let trimmed_end = line.trim_end().to_string();
        if trimmed_end.trim().is_empty() {
            if !current.is_empty() {
                blocks.push(current.join("\n").trim().to_string());
                current.clear();
            }
        } else {
            current.push(trimmed_end);
        }
    }
    if !current.is_empty() {
        blocks.push(current.join("\n").trim().to_string());
    }
    blocks
        .into_iter()
        .filter(|b| !b.trim().is_empty())
        .collect()
}

/// Heurística simples para importar texto colado (ex.: CifraClub).
/// Primeira linha não vazia vira título; "Cifra Club"/linhas de site/autor curtas viram fonte;
/// o restante vira conteúdo.
pub fn parse_pasted_text(text: &str) -> (String, String, String) {
    let normalized = text.replace("\r\n", "\n").replace('\r', "\n");
    let lines: Vec<&str> = normalized.lines().collect();
    let mut non_empty: Vec<(usize, &str)> = lines
        .iter()
        .copied()
        .enumerate()
        .filter(|(_, line)| !line.trim().is_empty())
        .collect();
    if non_empty.is_empty() {
        return (String::new(), String::new(), String::new());
    }
    let title = non_empty.remove(0).1.trim().to_string();
    let mut source_parts: Vec<String> = Vec::new();
    let mut content_start = 0usize;
    // consume obvious source/artist lines right after title
    for (idx, line) in &non_empty {
        let l = line.trim();
        let lower = normalize_text(l);
        let looks_like_source = lower.contains("cifra club")
            || lower.contains("cifraclub")
            || lower.contains("letras.mus")
            || lower.starts_with("http");
        // accept a short artist/credit line right after the title (no punctuation typical of lyrics)
        let words = l.split_whitespace().count();
        let looks_like_artist = (1..=4).contains(&words)
            && l.len() <= 40
            && !l.contains(',')
            && !l.ends_with('!')
            && !l.ends_with('?');
        if source_parts.is_empty() && (looks_like_source || looks_like_artist) {
            source_parts.push(l.to_string());
            content_start = *idx + 1;
            // allow a second source line (e.g. site)
            continue;
        }
        // stop consuming metadata after first real content line
        content_start = *idx;
        break;
    }
    if content_start == 0 {
        content_start = lines.len();
    }
    let content = lines[content_start..].join("\n").trim().to_string();
    let source = source_parts.join(" / ");
    (title, source, content)
}

/// Lê biblioteca JSON.
pub fn load_library(path: &Path) -> Result<Library, String> {
    let text = std::fs::read_to_string(path)
        .map_err(|err| format!("Não foi possível abrir \"{}\": {err}", path.display()))?;
    let mut library: Library = serde_json::from_str(&text).map_err(|err| {
        format!(
            "Arquivo \"{}\" não é uma biblioteca válida: {err}",
            path.display()
        )
    })?;
    if library.schema == 0 {
        library.schema = LIBRARY_SCHEMA_VERSION;
    }
    Ok(library)
}

/// Lê um item de biblioteca de um JSON individual (um arquivo por música/oração).
pub fn load_library_item_file(path: &Path) -> Result<LibraryItem, String> {
    let text = std::fs::read_to_string(path)
        .map_err(|err| format!("Não foi possível abrir \"{}\": {err}", path.display()))?;
    serde_json::from_str(&text).map_err(|err| {
        format!(
            "Arquivo \"{}\" não é um item de biblioteca válido: {err}",
            path.display()
        )
    })
}

/// Lê todos os JSONs individuais de uma pasta (ex.: `biblioteca/musicas`),
/// em ordem de nome de arquivo, ignorando arquivos inválidos e o estado do
/// script de download (`download_state.json`).
pub fn scan_library_folder(dir: &Path, kind: LibraryItemKind) -> Vec<LibraryItem> {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return Vec::new();
    };
    let mut paths: Vec<PathBuf> = entries
        .filter_map(|entry| entry.ok().map(|entry| entry.path()))
        .filter(|path| {
            path.is_file()
                && path
                    .extension()
                    .and_then(|ext| ext.to_str())
                    .is_some_and(|ext| ext.eq_ignore_ascii_case("json"))
                && path.file_name().and_then(|name| name.to_str()) != Some("download_state.json")
                && path.file_name().and_then(|name| name.to_str()) != Some("biblioteca.json")
        })
        .collect();
    paths.sort();
    let mut items = Vec::new();
    for path in paths {
        if let Ok(mut item) = load_library_item_file(&path) {
            item.kind = kind;
            items.push(item);
        }
    }
    items
}

/// Salva um item individual da biblioteca como JSON.
pub fn save_library_item_file(path: &Path, item: &LibraryItem) -> Result<(), String> {
    let json = serde_json::to_string_pretty(item)
        .map_err(|err| format!("Não foi possível serializar o item: {err}"))?;
    if let Some(parent) = path.parent()
        && !parent.as_os_str().is_empty()
    {
        std::fs::create_dir_all(parent)
            .map_err(|err| format!("Não foi possível criar \"{}\": {err}", parent.display()))?;
    }
    std::fs::write(path, json)
        .map_err(|err| format!("Não foi possível salvar \"{}\": {err}", path.display()))
}

/// Caminho sugerido para um item individual na pasta da biblioteca.
pub fn library_item_path(base_dir: &Path, kind: LibraryItemKind, title: &str) -> PathBuf {
    let slug = crate::storage::slugify(title);
    let file_name = if slug.is_empty() {
        "item.json".to_string()
    } else {
        format!("{slug}.json")
    };
    base_dir.join(kind.folder_name()).join(file_name)
}

/// Salva biblioteca JSON.
pub fn save_library(path: &Path, library: &Library) -> Result<(), String> {
    let mut normalized = library.clone();
    normalized.schema = LIBRARY_SCHEMA_VERSION;
    let json = serde_json::to_string_pretty(&normalized)
        .map_err(|err| format!("Não foi possível serializar a biblioteca: {err}"))?;
    if let Some(parent) = path.parent()
        && !parent.as_os_str().is_empty()
    {
        std::fs::create_dir_all(parent)
            .map_err(|err| format!("Não foi possível criar \"{}\": {err}", parent.display()))?;
    }
    std::fs::write(path, json)
        .map_err(|err| format!("Não foi possível salvar \"{}\": {err}", path.display()))
}

/// Sugere nome padrão para arquivo da biblioteca.
pub fn default_library_name() -> &'static str {
    "biblioteca.json"
}

/// Nome de arquivo de biblioteca padrão ao lado de uma apresentação.
pub fn library_path_next_to_presentation(presentation: &Path) -> PathBuf {
    presentation
        .parent()
        .unwrap_or_else(|| Path::new("."))
        .join(default_library_name())
}

/// Retorna a pasta base da biblioteca ao lado do executável (ou cwd como fallback).
pub fn default_library_base_dir() -> PathBuf {
    default_app_data_dir().join("biblioteca")
}

/// Retorna a pasta de suporte ao lado do executável (ou cwd como fallback).
pub fn default_app_data_dir() -> PathBuf {
    if let Ok(exe) = std::env::current_exe() {
        if let Some(dir) = exe.parent() {
            return dir.to_path_buf();
        }
    }
    PathBuf::from(".")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn initializes_support_files_and_directories_on_first_launch() {
        let root =
            std::env::temp_dir().join(format!("slides-first-run-test-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);

        initialize_support_files_at(&root).unwrap();

        for directory in [
            "biblioteca/musicas",
            "biblioteca/oracoes",
            "biblioteca/preces",
            "missas",
        ] {
            assert!(root.join(directory).is_dir(), "missing {directory}");
        }
        let history: Vec<serde_json::Value> =
            serde_json::from_slice(&std::fs::read(root.join("historico.json")).unwrap()).unwrap();
        let avisos: crate::avisos::AvisosDeck =
            serde_json::from_slice(&std::fs::read(root.join("biblioteca/avisos.json")).unwrap())
                .unwrap();
        let modules: crate::sorteio::ModulosConfig =
            serde_json::from_slice(&std::fs::read(root.join("biblioteca/modulos.json")).unwrap())
                .unwrap();
        assert!(history.is_empty());
        assert!(avisos.items.is_empty());
        assert_eq!(modules, crate::sorteio::ModulosConfig::default());

        let _ = std::fs::remove_dir_all(root);
    }

    #[test]
    fn first_run_initialization_preserves_existing_user_files() {
        let root = std::env::temp_dir().join(format!(
            "slides-first-run-preserve-test-{}",
            std::process::id()
        ));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(root.join("biblioteca")).unwrap();
        let user_data = br#"{"items":[{"titulo":"meu aviso"}]}"#;
        std::fs::write(root.join("biblioteca/avisos.json"), user_data).unwrap();

        initialize_support_files_at(&root).unwrap();

        assert_eq!(
            std::fs::read(root.join("biblioteca/avisos.json")).unwrap(),
            user_data
        );
        assert!(root.join("historico.json").exists());
        assert!(root.join("biblioteca/modulos.json").exists());

        let _ = std::fs::remove_dir_all(root);
    }

    #[test]
    fn scan_folder_reads_items_and_skips_state_and_invalid() {
        let dir = std::env::temp_dir().join(format!("slides-scan-test-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(
            dir.join("b-musica.json"),
            r#"{"id":1,"title":"Segunda","kind":"musica","content":"Linha B","source":"","tags":"","suggested_section":""}"#,
        )
        .unwrap();
        std::fs::write(
            dir.join("a-musica.json"),
            r#"{"id":1,"title":"Primeira","kind":"musica","content":"Linha A","source":"fonte-a","tags":"","suggested_section":""}"#,
        )
        .unwrap();
        std::fs::write(
            dir.join("download_state.json"),
            r#"{"date":"2026-01-01","downloaded_urls":[],"downloaded_today":0}"#,
        )
        .unwrap();
        std::fs::write(dir.join("quebrado.json"), "não é json").unwrap();

        let items = scan_library_folder(&dir, LibraryItemKind::Musica);
        let _ = std::fs::remove_dir_all(&dir);

        assert_eq!(items.len(), 2);
        assert_eq!(items[0].title, "Primeira");
        assert_eq!(items[1].title, "Segunda");
        assert_eq!(items[0].kind, LibraryItemKind::Musica);
    }

    #[test]
    fn split_blocks_by_blank_lines() {
        let content = "A\nB\n\nC\n\n\nD\nE";
        assert_eq!(split_content_blocks(content), vec!["A\nB", "C", "D\nE"]);
    }

    #[test]
    fn parse_pasted_cifra_club_like_text() {
        let text = "Gloria a Deus Nas Alturas\nMúsicas Católicas\n\nGlória a Deus\n\nSegundo bloco";
        let (title, source, content) = parse_pasted_text(text);
        assert_eq!(title, "Gloria a Deus Nas Alturas");
        assert!(source.contains("Músicas"));
        assert!(content.starts_with("Glória a Deus"));
        assert!(content.contains("Segundo bloco"));
    }

    #[test]
    fn search_finds_by_title_and_content() {
        let mut lib = Library::new_empty();
        let mut a = LibraryItem::new(1, LibraryItemKind::Musica);
        a.title = "Gloria a Deus Nas Alturas".into();
        a.content = "Glória a Deus, glória a Deus nas alturas".into();
        lib.add_item(a);
        let mut b = LibraryItem::new(2, LibraryItemKind::Oracao);
        b.title = "Pai Nosso".into();
        b.content = "Pai nosso que estais no céu".into();
        lib.add_item(b);
        assert_eq!(lib.search("gloria"), vec![0]);
        assert_eq!(lib.search("pai nosso"), vec![1]);
        assert_eq!(lib.search("alturas"), vec![0]);
        assert!(lib.search("inexistente").is_empty());
    }

    #[test]
    fn roundtrip_json() {
        let mut lib = Library::new_empty();
        let mut item = LibraryItem::new(1, LibraryItemKind::Prece);
        item.title = "Preces".into();
        item.content = "Pelo povo de Deus.".into();
        lib.add_item(item);
        let json = serde_json::to_string(&lib).unwrap();
        let back: Library = serde_json::from_str(&json).unwrap();
        assert_eq!(lib, back);
    }

    #[test]
    fn parse_real_gloria_example() {
        let text = "Gloria a Deus Nas Alturas\nM\u{00fa}sicas Cat\u{00f3}licas\n\n\u{200b}Gl\u{00f3}ria a Deus, gl\u{00f3}ria a Deus nas alturas\n\u{200b}Com os anjos dai gl\u{00f3}ria a Deus\n\n\u{200b}Praias, pinheirais e os campos em flor";
        let (title, source, content) = parse_pasted_text(text);
        assert_eq!(title, "Gloria a Deus Nas Alturas");
        assert!(source.contains("M\u{00fa}sicas"));
        assert!(content.contains("Gl\u{00f3}ria a Deus"));
        let blocks = split_content_blocks(&content);
        assert_eq!(blocks.len(), 2);
    }
}
