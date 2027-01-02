//! Biblioteca local de músicas, orações e preces.
//!
//! A biblioteca é um arquivo JSON separado da apresentação, para reutilizar
//! conteúdo em várias missas/apresentações.

use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::model::normalize_text;

/// Nome do arquivo (ao lado do executável) que guarda a pasta personalizada
/// da biblioteca escolhida em Configurações.
pub const LIBRARY_BASE_CONFIG_FILE: &str = "biblioteca-pasta.json";

/// Configuração persistida em `biblioteca-pasta.json`, ao lado do executável.
/// `caminho = None` significa a pasta padrão: `biblioteca` ao lado do executável.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct LibraryBaseConfig {
    #[serde(default)]
    pub caminho: Option<String>,
}

/// Resolve a pasta da biblioteca para um diretório de dados `app_dir`:
/// lê `biblioteca-pasta.json` (se existir) e usa o caminho configurado
/// (absoluto ou relativo a `app_dir`); senão `app_dir/biblioteca`.
pub fn library_base_dir_for(app_dir: &Path) -> PathBuf {
    let config_path = app_dir.join(LIBRARY_BASE_CONFIG_FILE);
    let custom = std::fs::read_to_string(&config_path)
        .ok()
        .and_then(|json| serde_json::from_str::<LibraryBaseConfig>(&json).ok())
        .and_then(|config| config.caminho)
        .map(|path| path.trim().to_string())
        .filter(|path| !path.is_empty())
        .map(PathBuf::from);
    match custom {
        Some(path) if path.is_absolute() => path,
        Some(path) => app_dir.join(path),
        None => app_dir.join("biblioteca"),
    }
}

/// `true` se uma pasta personalizada da biblioteca está configurada.
pub fn has_custom_library_base_dir() -> bool {
    default_library_base_dir() != default_app_data_dir().join("biblioteca")
}

/// Cache da pasta base resolvida (evita ler o arquivo a cada quadro).
static LIBRARY_BASE_CACHE: std::sync::RwLock<Option<PathBuf>> = std::sync::RwLock::new(None);

/// Retorna a pasta base da biblioteca (ao lado do executável ou a pasta
/// personalizada escolhida em Configurações).
pub fn default_library_base_dir() -> PathBuf {
    if let Ok(cache) = LIBRARY_BASE_CACHE.read()
        && let Some(path) = cache.as_ref()
    {
        return path.clone();
    }
    let path = library_base_dir_for(&default_app_data_dir());
    if let Ok(mut cache) = LIBRARY_BASE_CACHE.write() {
        *cache = Some(path.clone());
    }
    path
}

/// Define (ou restaura, com `None`) a pasta personalizada da biblioteca:
/// grava `biblioteca-pasta.json` ao lado do executável, cria a pasta e
/// atualiza o cache. Devolve a pasta resolvida.
pub fn set_library_base_dir(path: Option<&Path>) -> Result<PathBuf, String> {
    let app_dir = default_app_data_dir();
    let config = LibraryBaseConfig {
        caminho: path.map(|p| p.display().to_string()),
    };
    let config_path = app_dir.join(LIBRARY_BASE_CONFIG_FILE);
    let json = serde_json::to_string_pretty(&config)
        .map_err(|error| format!("Não foi possível serializar a configuração: {error}"))?;
    std::fs::write(&config_path, json)
        .map_err(|error| format!("Não foi possível salvar {}: {error}", config_path.display()))?;

    let resolved = library_base_dir_for(&app_dir);
    std::fs::create_dir_all(&resolved)
        .map_err(|error| format!("Não foi possível criar \"{}\": {error}", resolved.display()))?;

    if let Ok(mut cache) = LIBRARY_BASE_CACHE.write() {
        *cache = Some(resolved.clone());
    }
    Ok(resolved)
}

/// Limpa o cache da pasta base (usado em testes).
#[cfg(test)]
pub fn reset_library_base_cache() {
    if let Ok(mut cache) = LIBRARY_BASE_CACHE.write() {
        *cache = None;
    }
}

/// Cria estrutura inicial e arquivos auxiliares sem sobrescrever dados existentes.
/// Devolve `true` quando é a primeira inicialização (algum arquivo padrão foi
/// criado agora) — usado para exibir o exemplo de boas-vindas só na primeira
/// instalação.
pub fn initialize_support_files_at(app_dir: &Path) -> Result<bool, String> {
    let library_dir = library_base_dir_for(app_dir);
    for directory in [
        app_dir.to_path_buf(),
        library_dir.join("missas"),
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
    let mut first_run = false;
    for (path, contents) in [
        (app_dir.join("historico.json"), b"[]\n".to_vec()),
        (library_dir.join("avisos.json"), avisos),
        (library_dir.join("modulos.json"), modules),
    ] {
        first_run |= create_file_if_missing(&path, &contents)?;
    }
    Ok(first_run)
}

fn create_file_if_missing(path: &Path, contents: &[u8]) -> Result<bool, String> {
    use std::io::Write;

    let mut file = match std::fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(path)
    {
        Ok(file) => file,
        Err(error) if error.kind() == std::io::ErrorKind::AlreadyExists => return Ok(false),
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
    })?;
    Ok(true)
}

/// Versão do formato da biblioteca.
pub const LIBRARY_SCHEMA_VERSION: u32 = 1;

fn default_schema() -> u32 {
    LIBRARY_SCHEMA_VERSION
}

/// Tipo de item da biblioteca: Músicas, Orações, Preces ou um tipo
/// personalizado cadastrado em Configurações → Tipos da biblioteca.
///
/// O JSON aceita tanto o formato antigo (singular/plural, sem acento)
/// quanto o nome exibido, gravando sempre o nome exibido canônico (plural).
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct LibraryKind(String);

impl Default for LibraryKind {
    fn default() -> Self {
        Self::musica()
    }
}

impl std::fmt::Display for LibraryKind {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(self.label())
    }
}

impl serde::Serialize for LibraryKind {
    fn serialize<S: serde::Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.serialize_str(self.label())
    }
}

impl<'de> serde::Deserialize<'de> for LibraryKind {
    fn deserialize<D: serde::Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let raw = String::deserialize(deserializer)?;
        Ok(Self::from_stored(&raw))
    }
}

impl LibraryKind {
    pub const MUSICA: &'static str = "Músicas";
    pub const ORACAO: &'static str = "Orações";
    pub const PRECE: &'static str = "Preces";

    pub fn musica() -> Self {
        Self(Self::MUSICA.to_string())
    }

    pub fn oracao() -> Self {
        Self(Self::ORACAO.to_string())
    }

    pub fn prece() -> Self {
        Self(Self::PRECE.to_string())
    }

    /// Tipos padrão da biblioteca.
    pub fn default_all() -> Vec<Self> {
        vec![Self::musica(), Self::oracao(), Self::prece()]
    }

    pub fn label(&self) -> &str {
        &self.0
    }

    /// Pasta dentro de `biblioteca/` usada para salvar itens deste tipo.
    pub fn folder_name(&self) -> String {
        match crate::model::normalize_text(&self.0).as_str() {
            "musica" | "musicas" => "musicas".to_string(),
            "oracao" | "oracoes" => "oracoes".to_string(),
            "prece" | "preces" => "preces".to_string(),
            _ => {
                let slug = crate::storage::slugify(&self.0);
                if slug == "apresentacao" {
                    "outros".to_string()
                } else {
                    slug
                }
            }
        }
    }

    /// Pastas lidas para carregar itens deste tipo (inclui os nomes antigos no
    /// singular usados por bibliotecas mais antigas).
    pub fn folder_aliases(&self) -> Vec<String> {
        match crate::model::normalize_text(&self.0).as_str() {
            "musica" | "musicas" => vec!["musicas".to_string(), "musica".to_string()],
            "oracao" | "oracoes" => vec!["oracoes".to_string(), "oracao".to_string()],
            "prece" | "preces" => vec!["preces".to_string(), "prece".to_string()],
            _ => vec![self.folder_name()],
        }
    }

    /// Converte o valor gravado em JSON: aceita singular/plural (formato antigo)
    /// ou o nome exibido.
    pub fn from_stored(raw: &str) -> Self {
        let trimmed = raw.trim();
        match crate::model::normalize_text(trimmed).as_str() {
            "musica" | "musicas" => Self::musica(),
            "oracao" | "oracoes" => Self::oracao(),
            "prece" | "preces" => Self::prece(),
            _ => Self(trimmed.to_string()),
        }
    }
}

/// Tipos da biblioteca personalizados pelo usuário em Configurações.
/// Persistidos em `biblioteca/tipos.json`; os três tipos padrão vêm antes
/// dos personalizados.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct LibraryKindsConfig {
    pub kinds: Vec<LibraryKind>,
}

impl Default for LibraryKindsConfig {
    fn default() -> Self {
        Self {
            kinds: LibraryKind::default_all(),
        }
    }
}

impl LibraryKindsConfig {
    pub fn load(path: &Path) -> Result<Self, String> {
        if !path.exists() {
            return Ok(Self::default());
        }
        let json = std::fs::read_to_string(path)
            .map_err(|error| format!("Não foi possível ler {}: {error}", path.display()))?;
        let mut config: Self = serde_json::from_str(&json).map_err(|error| {
            format!(
                "Arquivo de tipos da biblioteca inválido {}: {error}",
                path.display()
            )
        })?;
        config.normalize();
        Ok(config)
    }

    pub fn save(&self, path: &Path) -> Result<(), String> {
        let json = serde_json::to_string_pretty(self)
            .map_err(|error| format!("Não foi possível serializar os tipos: {error}"))?;
        if let Some(parent) = path.parent()
            && !parent.as_os_str().is_empty()
        {
            std::fs::create_dir_all(parent)
                .map_err(|error| format!("Não foi possível criar {}: {error}", parent.display()))?;
        }
        std::fs::write(path, json)
            .map_err(|error| format!("Não foi possível salvar {}: {error}", path.display()))
    }

    fn canonical_key(label: &str) -> String {
        let canonical = LibraryKind::from_stored(label);
        // For known defaults, from_stored returns the canonical plural label.
        // For custom types, keep the normalized form of the original label.
        let key_source = match crate::model::normalize_text(canonical.label()).as_str() {
            "musicas" | "oracoes" | "preces" => canonical.label().to_string(),
            _ => label.trim().to_string(),
        };
        crate::model::normalize_text(&key_source)
    }

    /// Remove vazios e duplicados; se a lista ficar vazia, volta ao padrão.
    pub fn normalize(&mut self) {
        let mut seen = std::collections::HashSet::new();
        self.kinds.retain(|kind| {
            let label = kind.label().trim();
            !label.is_empty() && seen.insert(Self::canonical_key(label))
        });
        for kind in &mut self.kinds {
            let trimmed = kind.0.trim().to_string();
            let canonical = LibraryKind::from_stored(&trimmed);
            // Migrate legacy singular default names to canonical plural.
            kind.0 = match crate::model::normalize_text(canonical.label()).as_str() {
                "musicas" | "oracoes" | "preces" => canonical.label().to_string(),
                _ => trimmed,
            };
        }
        if self.kinds.is_empty() {
            self.kinds = LibraryKind::default_all();
        }
    }

    /// Adiciona um novo tipo (rejeita vazio ou repetido, ignorando acentos e
    /// maiúsculas/minúsculas). Devolve o índice inserido.
    pub fn add(&mut self, name: &str) -> Result<usize, String> {
        let trimmed = name.trim();
        if trimmed.is_empty() {
            return Err("Informe o nome do novo tipo.".to_string());
        }
        let normalized = Self::canonical_key(trimmed);
        if self
            .kinds
            .iter()
            .any(|kind| Self::canonical_key(kind.label()) == normalized)
        {
            return Err(format!("O tipo “{trimmed}” já existe."));
        }
        // Canonicalize default names to plural.
        let canonical = LibraryKind::from_stored(trimmed);
        let value = match crate::model::normalize_text(canonical.label()).as_str() {
            "musicas" | "oracoes" | "preces" => canonical.label().to_string(),
            _ => trimmed.to_string(),
        };
        self.kinds.push(LibraryKind(value));
        Ok(self.kinds.len() - 1)
    }
}

/// Caminho do arquivo de tipos da biblioteca ao lado do executável.
pub fn default_library_kinds_path() -> PathBuf {
    default_library_base_dir().join("tipos.json")
}

/// Um item cadastrável da biblioteca.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Default)]
pub struct LibraryItem {
    #[serde(default)]
    pub id: u64,
    #[serde(default)]
    pub title: String,
    #[serde(default)]
    pub kind: LibraryKind,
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
    /// Se o item está marcado como favorito (compatível com arquivos antigos).
    #[serde(default)]
    pub favorite: bool,
}

impl LibraryItem {
    pub fn new(id: u64, kind: LibraryKind) -> Self {
        Self {
            id,
            title: String::new(),
            kind,
            content: String::new(),
            source: String::new(),
            tags: String::new(),
            suggested_section: String::new(),
            favorite: false,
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

/// Extrai a primeira URL http(s) de um texto (ex.: campo Fonte/artista,
/// que pode guardar "https://… · Artista" ou só o link).
pub fn extract_url(text: &str) -> Option<String> {
    text.split_whitespace().find_map(|token| {
        let token = token.trim_matches(|c| matches!(c, '"' | '\'' | '(' | ')' | ',' | ';'));
        if token.starts_with("http://") || token.starts_with("https://") {
            Some(token.to_string())
        } else {
            None
        }
    })
}

fn normalize_url_for_compare(url: &str) -> String {
    url.trim().trim_end_matches('/').to_lowercase()
}

/// Procura um item duplicado (por URL, título normalizado ou conteúdo
/// normalizado), ignorando `exclude` (o próprio item em edição).
/// Devolve o índice e o motivo ("link", "título" ou "conteúdo").
pub fn find_duplicate_item(
    items: &[LibraryItem],
    exclude: Option<usize>,
    url: &str,
    title: &str,
    content: &str,
) -> Option<(usize, &'static str)> {
    let url_norm = normalize_url_for_compare(url);
    let title_norm = normalize_text(title);
    let content_norm = normalize_text(content);
    for (index, item) in items.iter().enumerate() {
        if Some(index) == exclude {
            continue;
        }
        if !url_norm.is_empty()
            && let Some(existing) = extract_url(&item.source)
            && normalize_url_for_compare(&existing) == url_norm
        {
            return Some((index, "link"));
        }
        if !title_norm.is_empty() && normalize_text(&item.title) == title_norm {
            return Some((index, "título"));
        }
        if !content_norm.is_empty() && normalize_text(&item.content) == content_norm {
            return Some((index, "conteúdo"));
        }
    }
    None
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

    /// Busca dinâmica por título e conteúdo: a cada termo digitado, só ficam
    /// os itens que contêm **todos** os termos (título, letra/conteúdo, fonte,
    /// tags ou tipo), sem acentos. Títulos têm mais peso; em seguida o número
    /// de ocorrências no conteúdo; empate resolvido pelo título (A–Z).
    /// Retorna índices ordenados por relevância.
    pub fn search(&self, query: &str) -> Vec<usize> {
        let query = normalize_text(query);
        let terms: Vec<&str> = query.split_whitespace().filter(|t| !t.is_empty()).collect();
        if terms.is_empty() {
            return (0..self.items.len()).collect();
        }
        let phrase = terms.join(" ");
        let mut scored: Vec<(usize, i32, String)> = self
            .items
            .iter()
            .enumerate()
            .filter_map(|(index, item)| {
                let title = normalize_text(&item.title);
                let content = normalize_text(&item.content);
                let meta = normalize_text(&format!(
                    "{} {} {} {}",
                    item.source,
                    item.tags,
                    item.suggested_section,
                    item.kind.label()
                ));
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
                    let occurrences = content.matches(term).count();
                    if occurrences > 0 {
                        score += 4 + (occurrences.min(5) as i32);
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
                // Frase completa (vários termos digitados em sequência).
                if terms.len() > 1 {
                    if title.contains(&phrase) {
                        score += 20;
                    } else if content.contains(&phrase) {
                        score += 8;
                    }
                }
                Some((index, score, title))
            })
            .collect();
        scored.sort_by(|a, b| {
            b.1.cmp(&a.1)
                .then_with(|| a.2.cmp(&b.2))
                .then_with(|| a.0.cmp(&b.0))
        });
        scored.into_iter().map(|(index, _, _)| index).collect()
    }

    /// Busca e devolve referências (até `limit`).
    pub fn suggestions(&self, query: &str, limit: usize) -> Vec<usize> {
        let mut results = self.search(query);
        results.truncate(limit);
        results
    }

    /// Busca aplicando também categoria e grupo litúrgico/favoritos.
    pub fn search_with_filters(
        &self,
        query: &str,
        kind: &LibraryKind,
        group: LibraryGroup,
    ) -> Vec<usize> {
        self.search(query)
            .into_iter()
            .filter(|&index| {
                self.items
                    .get(index)
                    .is_some_and(|item| &item.kind == kind && group.matches(item))
            })
            .collect()
    }
}

/// Grupo/filtro da biblioteca (momento litúrgico ou favoritos).
///
/// Os momentos são derivados de `tags`, `suggested_section` e `title`, reaproveitando
/// os dados já existentes em `dist/biblioteca/` sem exigir migração.
#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum LibraryGroup {
    #[default]
    All,
    Favorites,
    Entrada,
    Penitencial,
    Gloria,
    Salmo,
    Ofertorio,
    Comunhao,
    Final,
    Latim,
}

impl LibraryGroup {
    pub const ALL: [Self; 10] = [
        Self::All,
        Self::Favorites,
        Self::Entrada,
        Self::Penitencial,
        Self::Gloria,
        Self::Salmo,
        Self::Ofertorio,
        Self::Comunhao,
        Self::Final,
        Self::Latim,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Self::All => "Todos",
            Self::Favorites => "Favoritos",
            Self::Entrada => "Entrada",
            Self::Penitencial => "Penitencial",
            Self::Gloria => "Glória",
            Self::Salmo => "Salmo",
            Self::Ofertorio => "Ofertório",
            Self::Comunhao => "Comunhão",
            Self::Final => "Final",
            Self::Latim => "Latim",
        }
    }

    /// Palavras-chave (sem acentos) usadas para identificar o momento do item.
    fn keywords(self) -> &'static [&'static str] {
        match self {
            Self::Entrada => &["entrada", "abertura", "processao"],
            Self::Penitencial => &["penitencial", "perdao", "atre"],
            Self::Gloria => &["gloria", "louvor"],
            Self::Salmo => &["salmo", "salmos"],
            Self::Ofertorio => &["ofertorio", "oferta"],
            Self::Comunhao => &["comunhao", "eucaristia", "pao"],
            Self::Final => &["final", "envio", "bencao"],
            Self::Latim => &["latim", "cantus", "adeste", "agnus"],
            Self::All | Self::Favorites => &[],
        }
    }

    pub fn matches(self, item: &LibraryItem) -> bool {
        match self {
            Self::All => true,
            Self::Favorites => item.favorite,
            other => {
                let meta = normalize_text(&format!(
                    "{} {} {}",
                    item.tags, item.suggested_section, item.title
                ));
                other.keywords().iter().any(|kw| meta.contains(kw))
            }
        }
    }
}

/// Um bloco do plano de inserção (pode ser ocultado sem alterar o item original).
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq)]
pub struct InsertBlock {
    #[serde(default)]
    pub text: String,
    #[serde(default)]
    pub hidden: bool,
}

/// Ajuste temporário dos blocos de um item antes de inserir na Montagem.
#[derive(Serialize, Deserialize, Clone, Debug, Default, PartialEq, Eq)]
pub struct InsertBlockPlan {
    #[serde(default)]
    pub item_id: u64,
    #[serde(default)]
    pub blocks: Vec<InsertBlock>,
}

impl InsertBlockPlan {
    /// Cria um plano a partir dos blocos atuais do item.
    pub fn for_item(item: &LibraryItem) -> Self {
        Self {
            item_id: item.id,
            blocks: split_content_blocks(&item.content)
                .into_iter()
                .map(|text| InsertBlock {
                    text,
                    hidden: false,
                })
                .collect(),
        }
    }

    /// Blocos visíveis, na ordem ajustada, prontos para gerar slides.
    pub fn visible_blocks(&self) -> Vec<String> {
        self.blocks
            .iter()
            .filter(|b| !b.hidden)
            .map(|b| b.text.clone())
            .collect()
    }

    pub fn move_up(&mut self, index: usize) {
        if index > 0 && index < self.blocks.len() {
            self.blocks.swap(index, index - 1);
        }
    }

    pub fn move_down(&mut self, index: usize) {
        if index + 1 < self.blocks.len() {
            self.blocks.swap(index, index + 1);
        }
    }

    pub fn duplicate(&mut self, index: usize) {
        if let Some(block) = self.blocks.get(index).cloned() {
            self.blocks.insert(index + 1, block);
        }
    }

    pub fn toggle_hidden(&mut self, index: usize) {
        if let Some(block) = self.blocks.get_mut(index) {
            block.hidden = !block.hidden;
        }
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
pub fn scan_library_folder(dir: &Path, kind: LibraryKind) -> Vec<LibraryItem> {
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
            item.kind = kind.clone();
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
pub fn library_item_path(base_dir: &Path, kind: &LibraryKind, title: &str) -> PathBuf {
    let slug = crate::storage::slugify(title);
    let file_name = if slug.is_empty() {
        "item.json".to_string()
    } else {
        format!("{slug}.json")
    };
    base_dir.join(kind.folder_name()).join(file_name)
}

/// Prefixo de um bloco de conteúdo que referencia uma imagem copiada para a biblioteca.
pub const IMAGE_BLOCK_PREFIX: &str = "@imagem:";

/// Limite máximo de imagens por item salvo na biblioteca.
pub const MAX_LIBRARY_ITEM_IMAGES: usize = 40;

/// Monta o texto de um bloco de conteúdo que representa uma imagem da biblioteca.
pub fn image_block(relative_path: &str) -> String {
    format!("{IMAGE_BLOCK_PREFIX} {}", relative_path.trim())
}

/// Se o bloco for uma referência de imagem, devolve o caminho relativo à biblioteca.
pub fn image_block_path(block: &str) -> Option<&str> {
    let relative = block.trim().strip_prefix(IMAGE_BLOCK_PREFIX)?.trim();
    if relative.is_empty() {
        None
    } else {
        Some(relative)
    }
}

/// Resolve o caminho absoluto de uma imagem guardada na pasta padrão da biblioteca.
pub fn resolve_library_image_path(relative_path: &str) -> PathBuf {
    resolve_library_image_path_in(&default_library_base_dir(), relative_path)
}

/// Resolve o caminho absoluto de uma imagem a partir de uma pasta base da biblioteca.
pub fn resolve_library_image_path_in(base_dir: &Path, relative_path: &str) -> PathBuf {
    let path = Path::new(relative_path.trim());
    if path.is_absolute() {
        path.to_path_buf()
    } else {
        base_dir.join(path)
    }
}

fn collect_image_refs(content: &str) -> Vec<String> {
    split_content_blocks(content)
        .into_iter()
        .filter_map(|block| image_block_path(&block).map(|p| p.trim().to_string()))
        .filter(|p| !p.is_empty())
        .collect()
}

fn is_under_dir(path: &Path, dir: &Path) -> bool {
    path.starts_with(dir)
}

/// Chave de mesclagem usada pelo autoload: fonte (se houver) ou título+tipo normalizado.
pub fn library_item_merge_key(kind: &LibraryKind, title: &str, source: &str) -> String {
    let source = source.trim().to_lowercase();
    if !source.is_empty() {
        format!("fonte:{}", source)
    } else {
        format!(
            "titulo:{}:{}",
            kind.label(),
            crate::model::normalize_text(title.trim())
        )
    }
}

pub fn library_item_key(item: &LibraryItem) -> String {
    library_item_merge_key(&item.kind, &item.title, &item.source)
}

fn canonical_or(path: &Path) -> PathBuf {
    std::fs::canonicalize(path).unwrap_or_else(|_| path.to_path_buf())
}

/// Remove arquivos/pastas de um item removido da biblioteca.
/// - Remove JSONs individuais em `base_dir/<kind>/` cujo item corresponda ao removido
///   (mesmo `id` ou mesma chave de mesclagem fonte/título+tipo), sem tocar em arquivos
///   que correspondam a algum item restante.
/// - Remove imagens referenciadas em `base_dir/imagens/` com segurança:
///   só apaga dentro de `imagens/` e preserva arquivos/pastas ainda usados por outros itens.
pub fn delete_library_item_files(
    base_dir: &Path,
    removed: &LibraryItem,
    remaining: &[LibraryItem],
) -> Result<(), String> {
    let mut errors: Vec<String> = Vec::new();
    let removed_key = library_item_key(removed);
    let remaining_keys: std::collections::BTreeSet<String> =
        remaining.iter().map(library_item_key).collect();

    // 1) JSON individual (match por id ou por chave de mesclagem; nunca apagar se ainda usado).
    let kind_dir = base_dir.join(removed.kind.folder_name());
    if kind_dir.is_dir() {
        match std::fs::read_dir(&kind_dir) {
            Ok(entries) => {
                let mut paths: Vec<PathBuf> = entries
                    .filter_map(|e| e.ok().map(|e| e.path()))
                    .filter(|path| {
                        path.is_file()
                            && path
                                .extension()
                                .and_then(|ext| ext.to_str())
                                .is_some_and(|ext| ext.eq_ignore_ascii_case("json"))
                            && path.file_name().and_then(|name| name.to_str())
                                != Some("download_state.json")
                            && path.file_name().and_then(|name| name.to_str())
                                != Some("biblioteca.json")
                    })
                    .collect();
                paths.sort();
                for path in paths {
                    match load_library_item_file(&path) {
                        Ok(item) => {
                            let key = library_item_key(&item);
                            let matches_removed = item.id == removed.id || key == removed_key;
                            let still_used = remaining_keys.contains(&key);
                            if matches_removed
                                && !still_used
                                && let Err(err) = std::fs::remove_file(&path)
                                && err.kind() != std::io::ErrorKind::NotFound
                            {
                                errors.push(format!(
                                    "Não foi possível excluir \"{}\": {err}",
                                    path.display()
                                ));
                            }
                        }
                        Err(_) => {
                            // arquivo inválido/ilegível: ignora (não é seguro assumir identidade)
                        }
                    }
                }
            }
            Err(err) => {
                errors.push(format!(
                    "Não foi possível ler \"{}\": {err}",
                    kind_dir.display()
                ));
            }
        }
    }

    // 2) Imagens referenciadas pelo conteúdo removido.
    let removed_refs = collect_image_refs(&removed.content);
    if !removed_refs.is_empty() {
        let base_canon = canonical_or(base_dir);
        let images_dir = base_dir.join("imagens");
        let images_canon = canonical_or(&images_dir);

        // Referências ainda usadas por itens restantes.
        let mut remaining_refs: std::collections::BTreeSet<String> =
            std::collections::BTreeSet::new();
        for item in remaining {
            for r in collect_image_refs(&item.content) {
                remaining_refs.insert(r.replace('\\', "/"));
            }
        }

        // Agrupa por pasta imediata sob imagens/ (imagens/<folder>/...).
        use std::collections::BTreeMap;
        let mut by_folder: BTreeMap<String, Vec<String>> = BTreeMap::new();
        for r in &removed_refs {
            let rel = r.replace('\\', "/");
            let mut parts = rel.split('/').filter(|p| !p.is_empty());
            let first = parts.next().unwrap_or("");
            let second = parts.next();
            if first != "imagens" {
                continue;
            }
            let Some(folder) = second else {
                continue;
            };
            if folder == "." || folder == ".." {
                continue;
            }
            by_folder.entry(folder.to_string()).or_default().push(rel);
        }

        for (folder, refs) in by_folder {
            let folder_rel = format!("imagens/{folder}");
            let folder_still_used = remaining_refs
                .iter()
                .any(|r| r.starts_with(&(folder_rel.clone() + "/")) || r == &folder_rel);
            let folder_path = base_dir.join("imagens").join(&folder);
            let folder_canon = canonical_or(&folder_path);
            if !is_under_dir(&folder_canon, &images_canon)
                || !is_under_dir(&folder_canon, &base_canon)
            {
                continue;
            }

            if !folder_still_used {
                if folder_path.exists()
                    && let Err(err) = std::fs::remove_dir_all(&folder_path)
                    && err.kind() != std::io::ErrorKind::NotFound
                {
                    errors.push(format!(
                        "Não foi possível excluir a pasta \"{}\": {err}",
                        folder_path.display()
                    ));
                }
                continue;
            }

            // Pasta compartilhada: remove apenas arquivos não referenciados por outros itens.
            for r in refs {
                if remaining_refs.contains(&r) {
                    continue;
                }
                let target = resolve_library_image_path_in(base_dir, &r);
                let target_canon = canonical_or(&target);
                if !is_under_dir(&target_canon, &images_canon)
                    || !is_under_dir(&target_canon, &base_canon)
                {
                    continue;
                }
                if target.exists()
                    && let Err(err) = std::fs::remove_file(&target)
                    && err.kind() != std::io::ErrorKind::NotFound
                {
                    errors.push(format!(
                        "Não foi possível excluir \"{}\": {err}",
                        target.display()
                    ));
                }
            }

            // Se a pasta ficou vazia, tenta removê-la (best-effort).
            if folder_path.is_dir()
                && let Ok(mut it) = std::fs::read_dir(&folder_path)
                && it.next().is_none()
            {
                let _ = std::fs::remove_dir(&folder_path);
            }
        }
    }

    if errors.is_empty() {
        Ok(())
    } else {
        Err(errors.join(" "))
    }
}

/// Limpeza de inicialização: remove arquivos órfãos deixados por exclusões anteriores.
///
/// - Apaga imagens em `base_dir/imagens/` não referenciadas por nenhum item.
/// - Apaga JSONs individuais de tipos conhecidos cuja chave não exista nos itens carregados
///   ou que já estejam presentes na biblioteca consolidada (duplicatas).
///
/// Retorna quantos arquivos foram removidos. Nunca apaga fora de `base_dir`.
pub fn cleanup_orphan_files(
    base_dir: &Path,
    items: &[LibraryItem],
    consolidated_keys: &std::collections::BTreeSet<String>,
) -> Result<usize, String> {
    if !base_dir.exists() {
        return Ok(0);
    }
    let base_canon = canonical_or(base_dir);
    let mut removed_count: usize = 0;

    // 1) Imagens órfãs.
    let images_dir = base_dir.join("imagens");
    if images_dir.is_dir() {
        let images_canon = canonical_or(&images_dir);
        let mut referenced: std::collections::BTreeSet<String> = std::collections::BTreeSet::new();
        for item in items {
            for r in collect_image_refs(&item.content) {
                referenced.insert(r.replace('\\', "/"));
            }
        }

        // coleta arquivos recursivamente
        let mut stack: Vec<PathBuf> = vec![images_dir.clone()];
        let mut files: Vec<PathBuf> = Vec::new();
        let mut dirs: Vec<PathBuf> = Vec::new();
        while let Some(dir) = stack.pop() {
            let Ok(entries) = std::fs::read_dir(&dir) else {
                continue;
            };
            for entry in entries.filter_map(|e| e.ok()) {
                let path = entry.path();
                let canon = canonical_or(&path);
                if !is_under_dir(&canon, &images_canon) {
                    continue;
                }
                if path.is_dir() {
                    dirs.push(path.clone());
                    stack.push(path);
                } else if path.is_file() {
                    files.push(path);
                }
            }
        }

        for path in files {
            let canon = canonical_or(&path);
            if !is_under_dir(&canon, &images_canon) {
                continue;
            }
            // relative like imagens/...
            let rel = match canon.strip_prefix(&base_canon) {
                Ok(r) => r.to_string_lossy().replace('\\', "/"),
                Err(_) => match path.strip_prefix(base_dir) {
                    Ok(r) => r.to_string_lossy().replace('\\', "/"),
                    Err(_) => continue,
                },
            };
            if referenced.contains(&rel) {
                continue;
            }
            match std::fs::remove_file(&path) {
                Ok(()) => removed_count += 1,
                Err(err) if err.kind() == std::io::ErrorKind::NotFound => {}
                Err(_) => {
                    // best-effort: ignora falha individual
                }
            }
        }

        // remove dirs vazios (bottom-up)
        dirs.sort();
        dirs.reverse();
        for dir in dirs {
            let canon = canonical_or(&dir);
            if !is_under_dir(&canon, &images_canon) || canon == images_canon {
                continue;
            }
            if let Ok(mut it) = std::fs::read_dir(&dir)
                && it.next().is_none()
            {
                let _ = std::fs::remove_dir(&dir);
            }
        }
    }

    // 2) JSONs individuais órfãos em pastas de tipos conhecidos.
    let known_keys: std::collections::BTreeSet<String> =
        items.iter().map(library_item_key).collect();
    let mut kind_dirs: Vec<(LibraryKind, PathBuf)> = Vec::new();
    for kind in LibraryKind::default_all() {
        for alias in kind.folder_aliases() {
            let dir = base_dir.join(&alias);
            if dir.is_dir() {
                // avoid duplicates
                if !kind_dirs.iter().any(|(_, d)| d == &dir) {
                    kind_dirs.push((kind.clone(), dir));
                }
            }
        }
    }
    for (kind, dir) in kind_dirs {
        let dir_canon = canonical_or(&dir);
        if !is_under_dir(&dir_canon, &base_canon) {
            continue;
        }
        let Ok(entries) = std::fs::read_dir(&dir) else {
            continue;
        };
        let mut paths: Vec<PathBuf> = entries
            .filter_map(|e| e.ok().map(|e| e.path()))
            .filter(|path| {
                path.is_file()
                    && path
                        .extension()
                        .and_then(|ext| ext.to_str())
                        .is_some_and(|ext| ext.eq_ignore_ascii_case("json"))
                    && path.file_name().and_then(|name| name.to_str())
                        != Some("download_state.json")
                    && path.file_name().and_then(|name| name.to_str()) != Some("biblioteca.json")
            })
            .collect();
        paths.sort();
        for path in paths {
            let canon = canonical_or(&path);
            if !is_under_dir(&canon, &dir_canon) {
                continue;
            }
            let Ok(mut parsed) = load_library_item_file(&path) else {
                continue; // ilegível: não toca
            };
            // Normaliza tipo pela pasta conhecida (mesmo comportamento do scan/autoload).
            parsed.kind = kind.clone();
            let key = library_item_key(&parsed);
            if known_keys.contains(&key) && !consolidated_keys.contains(&key) {
                continue;
            }
            match std::fs::remove_file(&path) {
                Ok(()) => removed_count += 1,
                Err(err) if err.kind() == std::io::ErrorKind::NotFound => {}
                Err(_) => {}
            }
        }
    }

    Ok(removed_count)
}

/// Copia as imagens indicadas para uma nova pasta dentro de `base_dir/imagens/<slug>`.
/// Devolve os caminhos relativos à pasta da biblioteca, na mesma ordem das origens.
pub fn copy_images_to_library(
    base_dir: &Path,
    title: &str,
    sources: &[PathBuf],
) -> Result<Vec<String>, String> {
    if sources.is_empty() {
        return Ok(Vec::new());
    }
    let images_root = base_dir.join("imagens");
    std::fs::create_dir_all(&images_root).map_err(|err| {
        format!(
            "Não foi possível criar \"{}\": {err}",
            images_root.display()
        )
    })?;

    let slug = crate::storage::slugify(title);
    let base_name = if slug.is_empty() {
        "item".to_string()
    } else {
        slug
    };
    let mut folder_name = base_name.clone();
    let mut n = 2usize;
    let folder = loop {
        let candidate = images_root.join(&folder_name);
        if candidate.exists() {
            folder_name = format!("{base_name}-{n}");
            n += 1;
            continue;
        }
        match std::fs::create_dir(&candidate) {
            Ok(()) => break candidate,
            Err(err) if err.kind() == std::io::ErrorKind::AlreadyExists => {
                folder_name = format!("{base_name}-{n}");
                n += 1;
            }
            Err(err) => {
                return Err(format!(
                    "Não foi possível criar \"{}\": {err}",
                    candidate.display()
                ));
            }
        }
    };

    let mut relatives = Vec::with_capacity(sources.len());
    for source in sources {
        match copy_image_into(&folder, source) {
            Ok(file_name) => {
                relatives.push(format!("imagens/{folder_name}/{file_name}"));
            }
            Err(err) => {
                let _ = std::fs::remove_dir_all(&folder);
                return Err(err);
            }
        }
    }
    Ok(relatives)
}

fn copy_image_into(folder: &Path, source: &Path) -> Result<String, String> {
    if !source.is_file() {
        return Err(format!("Imagem não encontrada: {}", source.display()));
    }
    let original_name = source
        .file_name()
        .and_then(|name| name.to_str())
        .unwrap_or("imagem.png");
    let stem = Path::new(original_name)
        .file_stem()
        .and_then(|name| name.to_str())
        .unwrap_or("imagem");
    let ext = Path::new(original_name)
        .extension()
        .and_then(|name| name.to_str())
        .unwrap_or("png");
    let mut candidate = original_name.to_string();
    let mut n = 2usize;
    while folder.join(&candidate).exists() {
        candidate = format!("{stem}-{n}.{ext}");
        n += 1;
    }
    let dest = folder.join(&candidate);
    std::fs::copy(source, &dest).map_err(|err| {
        format!(
            "Não foi possível copiar \"{}\" para \"{}\": {err}",
            source.display(),
            dest.display()
        )
    })?;
    Ok(candidate)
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

/// Retorna a pasta de suporte ao lado do executável (ou cwd como fallback).
pub fn default_app_data_dir() -> PathBuf {
    if let Ok(exe) = std::env::current_exe()
        && let Some(dir) = exe.parent()
    {
        return dir.to_path_buf();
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

        let first_run = initialize_support_files_at(&root).unwrap();
        assert!(first_run, "primeira inicialização deveria ser detectada");

        for directory in [
            "biblioteca/musicas",
            "biblioteca/oracoes",
            "biblioteca/preces",
            "biblioteca/missas",
        ] {
            assert!(root.join(directory).is_dir(), "missing {directory}");
        }
        // A pasta "missas" oficial fica dentro de `biblioteca/`; a da raiz
        // não deve ser criada (era uma pasta órfã, sem uso).
        assert!(
            !root.join("missas").exists(),
            "pasta missas da raiz não deveria ser criada"
        );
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

        // Segunda inicialização: nada é recriado e não é mais "primeira instalação".
        let second_run = initialize_support_files_at(&root).unwrap();
        assert!(
            !second_run,
            "segunda inicialização não deve ser tratada como primeira instalação"
        );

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

        let items = scan_library_folder(&dir, LibraryKind::musica());
        let _ = std::fs::remove_dir_all(&dir);

        assert_eq!(items.len(), 2);
        assert_eq!(items[0].title, "Primeira");
        assert_eq!(items[1].title, "Segunda");
        assert_eq!(items[0].kind, LibraryKind::musica());
    }

    #[test]
    fn split_blocks_by_blank_lines() {
        let content = "A\nB\n\nC\n\n\nD\nE";
        assert_eq!(split_content_blocks(content), vec!["A\nB", "C", "D\nE"]);
    }

    #[test]
    fn legacy_library_json_loads_without_favorite_field() {
        let item: LibraryItem = serde_json::from_str(
            r#"{"id":3,"title":"Pai Nosso","kind":"oracao","content":"Pai nosso","tags":"","suggested_section":""}"#,
        )
        .unwrap();
        assert!(!item.favorite);
        assert_eq!(item.title, "Pai Nosso");
    }

    #[test]
    fn library_groups_match_tags_section_and_favorites() {
        let mut item = LibraryItem::new(1, LibraryKind::musica());
        item.title = "Eu sou o pão da vida".into();
        item.tags = "Comunhão, Eucaristia".into();
        item.suggested_section = "Comunhão".into();
        assert!(LibraryGroup::All.matches(&item));
        assert!(LibraryGroup::Comunhao.matches(&item));
        assert!(!LibraryGroup::Entrada.matches(&item));
        assert!(!LibraryGroup::Final.matches(&item));
        assert!(!LibraryGroup::Favorites.matches(&item));
        item.favorite = true;
        assert!(LibraryGroup::Favorites.matches(&item));

        let mut lib = Library::new_empty();
        lib.items.push(item);
        assert_eq!(
            lib.search_with_filters("", &LibraryKind::musica(), LibraryGroup::Comunhao),
            vec![0]
        );
        assert!(
            lib.search_with_filters("", &LibraryKind::oracao(), LibraryGroup::Favorites)
                .is_empty()
        );
        for group in LibraryGroup::ALL {
            assert!(!group.label().is_empty());
        }
    }

    #[test]
    fn insert_block_plan_adjusts_without_touching_item_content() {
        let mut item = LibraryItem::new(1, LibraryKind::musica());
        item.content = "Bloco A\n\nBloco B\n\nBloco C".into();
        let mut plan = InsertBlockPlan::for_item(&item);
        assert_eq!(plan.visible_blocks(), vec!["Bloco A", "Bloco B", "Bloco C"]);

        plan.move_down(0); // [B, A, C]
        assert_eq!(plan.visible_blocks(), vec!["Bloco B", "Bloco A", "Bloco C"]);
        plan.toggle_hidden(1); // A oculto
        assert_eq!(plan.visible_blocks(), vec!["Bloco B", "Bloco C"]);
        plan.duplicate(0); // [B, B, A(oculto), C]
        assert_eq!(plan.visible_blocks(), vec!["Bloco B", "Bloco B", "Bloco C"]);
        plan.toggle_hidden(1); // segunda cópia de B oculta
        plan.move_up(2); // permuta dois blocos ocultos
        assert_eq!(plan.visible_blocks(), vec!["Bloco B", "Bloco C"]);
        plan.toggle_hidden(1); // A volta a ficar visível
        assert_eq!(plan.visible_blocks(), vec!["Bloco B", "Bloco A", "Bloco C"]);
        assert_eq!(
            item.content, "Bloco A\n\nBloco B\n\nBloco C",
            "o texto original não deve ser alterado"
        );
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
        let mut a = LibraryItem::new(1, LibraryKind::musica());
        a.title = "Gloria a Deus Nas Alturas".into();
        a.content = "Glória a Deus, glória a Deus nas alturas".into();
        lib.add_item(a);
        let mut b = LibraryItem::new(2, LibraryKind::oracao());
        b.title = "Pai Nosso".into();
        b.content = "Pai nosso que estais no céu".into();
        lib.add_item(b);
        assert_eq!(lib.search("gloria"), vec![0]);
        assert_eq!(lib.search("pai nosso"), vec![1]);
        assert_eq!(lib.search("alturas"), vec![0]);
        assert!(lib.search("inexistente").is_empty());
    }

    #[test]
    fn search_filters_by_content_and_eliminates_partial_matches() {
        let mut lib = Library::new_empty();
        let mut a = LibraryItem::new(1, LibraryKind::musica());
        a.title = "Hino da Manhã".into();
        a.content = "O sol se levanta sobre a terra".into();
        lib.add_item(a);
        let mut b = LibraryItem::new(2, LibraryKind::musica());
        b.title = "Creio Senhor".into();
        b.content = "letra qualquer".into();
        lib.add_item(b);
        let mut c = LibraryItem::new(3, LibraryKind::musica());
        c.title = "Outro Cântico".into();
        c.content = "creio em um só Deus poderoso".into();
        lib.add_item(c);
        let mut d = LibraryItem::new(4, LibraryKind::oracao());
        d.title = "Profissão de Fé".into();
        d.content = "Creio em um só Deus".into();
        lib.add_item(d);

        // Título tem prioridade sobre ocorrência só no conteúdo.
        assert_eq!(lib.search("creio"), vec![1, 2, 3]);
        // Com dois termos, só fica quem tem os dois (título e/ou conteúdo).
        assert_eq!(lib.search("creio deus"), vec![2, 3]);
        // Busca dentro do conteúdo, mesmo sem o termo no título.
        assert_eq!(lib.search("terra"), vec![0]);
        // Sem acento na digitação, encontra título acentuado.
        assert_eq!(lib.search("profissao"), vec![3]);
        // Termo inexistente elimina tudo.
        assert!(lib.search("xilofone").is_empty());
    }

    #[test]
    fn extract_url_and_find_duplicates() {
        assert_eq!(
            extract_url("https://www.letras.mus.br/catolicas/1169040/ · Católicas"),
            Some("https://www.letras.mus.br/catolicas/1169040/".to_string())
        );
        assert_eq!(extract_url("Com. da Vila da Penha"), None);

        let mut lib = Library::new_empty();
        let mut a = LibraryItem::new(1, LibraryKind::musica());
        a.title = "Glória a Deus".into();
        a.content = "Glória a Deus nas alturas".into();
        a.source = "https://www.letras.mus.br/catolicas/gloria/ · Católicas".into();
        lib.add_item(a);

        // Mesmo link (sem a barra final) = duplicado por link.
        let dup = find_duplicate_item(
            &lib.items,
            None,
            "https://www.letras.mus.br/catolicas/gloria",
            "Outro título",
            "outra letra",
        )
        .unwrap();
        assert_eq!(dup, (0, "link"));

        // Mesmo título normalizado (sem acento/caixa).
        let dup = find_duplicate_item(&lib.items, None, "https://x.com/y", "gloria a deus", "zz")
            .unwrap();
        assert_eq!(dup, (0, "título"));

        // Mesmo conteúdo normalizado.
        let dup = find_duplicate_item(
            &lib.items,
            None,
            "https://x.com/z",
            "Título novo",
            "GLÓRIA A DEUS NAS ALTURAS",
        )
        .unwrap();
        assert_eq!(dup, (0, "conteúdo"));

        // Excluindo o próprio item, nada é duplicado.
        assert!(
            find_duplicate_item(
                &lib.items,
                Some(0),
                "https://www.letras.mus.br/catolicas/gloria/",
                "Glória a Deus",
                "Glória a Deus nas alturas",
            )
            .is_none()
        );
    }

    #[test]
    fn roundtrip_json() {
        let mut lib = Library::new_empty();
        let mut item = LibraryItem::new(1, LibraryKind::prece());
        item.title = "Preces".into();
        item.content = "Pelo povo de Deus.".into();
        lib.add_item(item);
        let json = serde_json::to_string(&lib).unwrap();
        let back: Library = serde_json::from_str(&json).unwrap();
        assert_eq!(lib, back);
    }

    #[test]
    fn image_blocks_roundtrip_and_resolve_paths() {
        let block = image_block("imagens/gloria/slide-01.png");
        assert_eq!(
            image_block_path(&block),
            Some("imagens/gloria/slide-01.png")
        );
        assert_eq!(image_block_path("Texto comum"), None);
        assert_eq!(image_block_path("@imagem:   "), None);

        let base = Path::new("C:/dados/biblioteca");
        assert_eq!(
            resolve_library_image_path_in(base, "imagens/gloria/slide-01.png"),
            PathBuf::from("C:/dados/biblioteca/imagens/gloria/slide-01.png")
        );
        assert_eq!(
            resolve_library_image_path_in(base, "C:/fora/slide.png"),
            PathBuf::from("C:/fora/slide.png")
        );
    }

    #[test]
    fn copy_images_creates_new_folder_inside_library() {
        let root =
            std::env::temp_dir().join(format!("slides-copy-images-test-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        let originals = root.join("origem");
        std::fs::create_dir_all(&originals).unwrap();
        let first = originals.join("Slide1.PNG");
        let second = originals.join("Slide2.PNG");
        std::fs::write(&first, b"imagem-1").unwrap();
        std::fs::write(&second, b"imagem-2").unwrap();

        let library_base = root.join("biblioteca");
        let slug = crate::storage::slugify("Símbolo dos Apóstolos");
        let relatives = copy_images_to_library(
            &library_base,
            "Símbolo dos Apóstolos",
            &[first.clone(), second.clone()],
        )
        .unwrap();
        assert_eq!(relatives.len(), 2);
        let folder_prefix = format!("imagens/{slug}/");
        assert!(relatives[0].starts_with(&folder_prefix));
        assert!(relatives[1].starts_with(&folder_prefix));
        assert_eq!(
            std::fs::read(library_base.join(&relatives[0])).unwrap(),
            b"imagem-1"
        );
        assert_eq!(
            std::fs::read(library_base.join(&relatives[1])).unwrap(),
            b"imagem-2"
        );

        // Um segundo salvamento com o mesmo título cria uma nova pasta (-2).
        let relatives_again = copy_images_to_library(
            &library_base,
            "Símbolo dos Apóstolos",
            std::slice::from_ref(&first),
        )
        .unwrap();
        assert!(relatives_again[0].starts_with(&format!("imagens/{slug}-2/")));

        // Uma origem inexistente falha e não deixa pasta vazia para trás.
        let missing = originals.join("nao-existe.png");
        let err = copy_images_to_library(&library_base, "Nova", &[missing]).unwrap_err();
        assert!(err.contains("Imagem não encontrada"));
        assert!(!library_base.join("imagens/nova").exists());

        let _ = std::fs::remove_dir_all(&root);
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

    #[test]
    fn library_kind_serde_keeps_old_names_and_maps_folders() {
        // Arquivos antigos usam "musica", "oracao", "prece".
        let musica: LibraryKind = serde_json::from_str("\"musica\"").unwrap();
        assert_eq!(musica, LibraryKind::musica());
        let oracao: LibraryKind = serde_json::from_str("\"oracao\"").unwrap();
        assert_eq!(oracao, LibraryKind::oracao());
        let prece: LibraryKind = serde_json::from_str("\"prece\"").unwrap();
        assert_eq!(prece, LibraryKind::prece());
        // Grava o nome exibido (canônico plural).
        assert_eq!(serde_json::to_string(&musica).unwrap(), "\"Músicas\"");

        // Tipo personalizado.
        let custom: LibraryKind = serde_json::from_str("\"Avisos\"").unwrap();
        assert_eq!(custom.label(), "Avisos");

        // Pastas por tipo.
        assert_eq!(LibraryKind::musica().folder_name(), "musicas");
        assert_eq!(LibraryKind::oracao().folder_name(), "oracoes");
        assert_eq!(LibraryKind::prece().folder_name(), "preces");
        assert_eq!(custom.folder_name(), "avisos");
        assert_eq!(
            LibraryKind::musica().folder_aliases(),
            vec!["musicas".to_string(), "musica".to_string()]
        );
        assert_eq!(custom.folder_aliases(), vec!["avisos".to_string()]);
    }

    #[test]
    fn library_kinds_config_adds_rejects_duplicates_and_roundtrips() {
        let mut config = LibraryKindsConfig::default();
        assert_eq!(config.kinds, LibraryKind::default_all());
        let index = config.add("Aviso").unwrap();
        assert_eq!(index, 3);
        assert_eq!(config.kinds[3].label(), "Aviso");

        // Duplicado (ignorando acentos e caixa) e vazio são rejeitados.
        assert!(config.add("aviso").is_err());
        assert!(config.add("Oração").is_err());
        assert!(config.add("   ").is_err());

        let mut item = LibraryItem::new(1, LibraryKind::from_stored("Aviso"));
        item.title = "Aviso paroquial".into();
        item.content = "Reunião após a missa".into();
        let path = std::env::temp_dir().join(format!(
            "slides-kinds-config-{}-{}.json",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        config.save(&path).unwrap();
        let loaded = LibraryKindsConfig::load(&path).unwrap();
        let _ = std::fs::remove_file(&path);
        assert_eq!(loaded.kinds, config.kinds);

        // Item de tipo personalizado grava e relê o tipo.
        let json = serde_json::to_string(&item).unwrap();
        assert!(json.contains("\"kind\":\"Aviso\""));
        let back: LibraryItem = serde_json::from_str(&json).unwrap();
        assert_eq!(back.kind.label(), "Aviso");
    }

    #[test]
    fn delete_library_item_files_removes_json_and_images_by_id() {
        let base = std::env::temp_dir().join(format!(
            "slides-delete-item-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        let _ = std::fs::remove_dir_all(&base);
        let kind = LibraryKind::musica();
        let kind_dir = base.join(kind.folder_name());
        let img_dir = base.join("imagens").join("ave-maria");
        std::fs::create_dir_all(&kind_dir).unwrap();
        std::fs::create_dir_all(&img_dir).unwrap();

        let mut removed = LibraryItem::new(10, kind.clone());
        removed.title = "Ave Maria".into();
        removed.content = "@imagem: imagens/ave-maria/a.png\n\nTexto".into();
        let img_a = img_dir.join("a.png");
        std::fs::write(&img_a, b"img").unwrap();
        let json_path = kind_dir.join("ave-maria.json");
        save_library_item_file(&json_path, &removed).unwrap();

        delete_library_item_files(&base, &removed, &[]).unwrap();

        assert!(!json_path.exists(), "json do item deve ser removido");
        assert!(!img_dir.exists(), "pasta de imagens deve ser removida");
        let _ = std::fs::remove_dir_all(&base);
    }

    #[test]
    fn delete_library_item_files_preserves_shared_folder_and_shared_file() {
        let base = std::env::temp_dir().join(format!(
            "slides-delete-shared-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        let _ = std::fs::remove_dir_all(&base);
        let kind = LibraryKind::musica();
        let kind_dir = base.join(kind.folder_name());
        let img_dir = base.join("imagens").join("shared");
        std::fs::create_dir_all(&kind_dir).unwrap();
        std::fs::create_dir_all(&img_dir).unwrap();

        let mut removed = LibraryItem::new(1, kind.clone());
        removed.title = "Removida".into();
        removed.content = "@imagem: imagens/shared/a.png\n\n@imagem: imagens/shared/b.png".into();
        let mut remaining = LibraryItem::new(2, kind.clone());
        remaining.title = "Fica".into();
        remaining.content = "@imagem: imagens/shared/a.png".into();

        let a = img_dir.join("a.png");
        let b = img_dir.join("b.png");
        std::fs::write(&a, b"a").unwrap();
        std::fs::write(&b, b"b").unwrap();
        save_library_item_file(&kind_dir.join("removida.json"), &removed).unwrap();
        save_library_item_file(&kind_dir.join("fica.json"), &remaining).unwrap();

        delete_library_item_files(&base, &removed, &[remaining.clone()]).unwrap();

        assert!(!kind_dir.join("removida.json").exists());
        assert!(kind_dir.join("fica.json").exists());
        assert!(a.exists(), "arquivo compartilhado deve permanecer");
        assert!(!b.exists(), "arquivo não compartilhado deve ser removido");
        assert!(img_dir.exists(), "pasta compartilhada deve permanecer");
        let _ = std::fs::remove_dir_all(&base);
    }

    #[test]
    fn delete_library_item_files_preserves_json_with_different_key() {
        let base = std::env::temp_dir().join(format!(
            "slides-delete-diffkey-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        let _ = std::fs::remove_dir_all(&base);
        let kind = LibraryKind::musica();
        let kind_dir = base.join(kind.folder_name());
        std::fs::create_dir_all(&kind_dir).unwrap();

        let mut removed = LibraryItem::new(1, kind.clone());
        removed.title = "X".into();
        removed.source = "src-x".into();
        let mut other = LibraryItem::new(2, kind.clone());
        other.title = "Y".into();
        other.source = "src-y".into();
        let other_path = kind_dir.join("outro.json");
        save_library_item_file(&other_path, &other).unwrap();

        delete_library_item_files(&base, &removed, &[]).unwrap();

        assert!(other_path.exists(), "json de outro item deve permanecer");
        let _ = std::fs::remove_dir_all(&base);
    }

    #[test]
    fn cleanup_orphan_files_removes_orphans_and_keeps_referenced() {
        let base = std::env::temp_dir().join(format!(
            "slides-cleanup-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        let _ = std::fs::remove_dir_all(&base);
        let kind = LibraryKind::musica();
        let kind_dir = base.join(kind.folder_name());
        let img_keep = base.join("imagens").join("keep");
        let img_orphan = base.join("imagens").join("orphan");
        std::fs::create_dir_all(&kind_dir).unwrap();
        std::fs::create_dir_all(&img_keep).unwrap();
        std::fs::create_dir_all(&img_orphan).unwrap();

        let mut kept = LibraryItem::new(1, kind.clone());
        kept.title = "Mantida".into();
        kept.content = "@imagem: imagens/keep/a.png".into();
        std::fs::write(img_keep.join("a.png"), b"a").unwrap();
        std::fs::write(img_orphan.join("old.png"), b"old").unwrap();
        // json correspondente ao item mantido
        save_library_item_file(&kind_dir.join("mantida.json"), &kept).unwrap();
        // json órfão (chave não existe)
        let mut orphan_item = LibraryItem::new(99, kind.clone());
        orphan_item.title = "Orfao".into();
        orphan_item.source = "fonte-x".into();
        save_library_item_file(&kind_dir.join("orfao.json"), &orphan_item).unwrap();
        // download state preservado
        std::fs::write(kind_dir.join("download_state.json"), b"{}").unwrap();

        let removed = cleanup_orphan_files(&base, &[kept], &Default::default()).unwrap();
        assert!(
            removed >= 2,
            "deve remover ao menos imagem orfa e json orfao"
        );
        assert!(img_keep.join("a.png").exists());
        assert!(!img_orphan.join("old.png").exists());
        assert!(!img_orphan.exists(), "pasta vazia deve ser removida");
        assert!(kind_dir.join("mantida.json").exists());
        assert!(!kind_dir.join("orfao.json").exists());
        assert!(kind_dir.join("download_state.json").exists());
        let _ = std::fs::remove_dir_all(&base);
    }

    #[test]
    fn cleanup_orphan_files_removes_duplicate_individual_json() {
        let base = std::env::temp_dir().join(format!(
            "slides-cleanup-dup-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        let _ = std::fs::remove_dir_all(&base);
        let kind = LibraryKind::musica();
        let kind_dir = base.join(kind.folder_name());
        std::fs::create_dir_all(&kind_dir).unwrap();

        let mut item = LibraryItem::new(1, kind.clone());
        item.title = "Ave Maria".into();
        let dup_path = kind_dir.join("ave-maria.json");
        save_library_item_file(&dup_path, &item).unwrap();

        let keys = std::collections::BTreeSet::from([library_item_key(&item)]);
        let removed = cleanup_orphan_files(&base, &[item], &keys).unwrap();
        assert_eq!(removed, 1);
        assert!(
            !dup_path.exists(),
            "json duplicado do consolidado deve ser removido"
        );
        let _ = std::fs::remove_dir_all(&base);
    }

    #[test]
    fn library_base_dir_config_resolves_custom_and_relative_paths() {
        let root = std::env::temp_dir().join(format!(
            "slides-library-base-config-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        std::fs::create_dir_all(&root).unwrap();

        // Sem config, usa a pasta “biblioteca” ao lado do app_dir.
        assert_eq!(library_base_dir_for(&root), root.join("biblioteca"));

        // Caminho absoluto personalizado.
        let custom = root.join("dados").join("minha-biblioteca");
        let config = LibraryBaseConfig {
            caminho: Some(custom.display().to_string()),
        };
        std::fs::write(
            root.join(LIBRARY_BASE_CONFIG_FILE),
            serde_json::to_string_pretty(&config).unwrap(),
        )
        .unwrap();
        assert_eq!(library_base_dir_for(&root), custom);

        // Caminho relativo é resolvido a partir do app_dir.
        let config = LibraryBaseConfig {
            caminho: Some("dados/relativa".to_string()),
        };
        std::fs::write(
            root.join(LIBRARY_BASE_CONFIG_FILE),
            serde_json::to_string_pretty(&config).unwrap(),
        )
        .unwrap();
        assert_eq!(
            library_base_dir_for(&root),
            root.join("dados").join("relativa")
        );

        // A inicialização usa a pasta personalizada.
        initialize_support_files_at(&root).unwrap();
        assert!(root.join("dados/relativa/musicas").is_dir());
        assert!(root.join("dados/relativa/avisos.json").exists());

        let _ = std::fs::remove_dir_all(&root);
    }
}
