//! Registro de uso da biblioteca e relatório de itens mais projetados.
//!
//! Cada vez que uma apresentação é projetada, os itens da biblioteca identificados
//! pelos títulos dos slides são registrados em `usage.json` ao lado do executável.
//! O arquivo é independente de `historico.json` (que mantém as 5 últimas projeções)
//! e usa `#[serde(default)]` em todos os campos para tolerar versões antigas.

use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

use serde::{Deserialize, Serialize};

use crate::library::Library;
use crate::model::Presentation;

/// Limite de eventos mantidos no arquivo (evita crescimento indefinido).
pub const MAX_EVENTS: usize = 5000;

/// Um item da biblioteca projetado em uma apresentação.
#[derive(Serialize, Deserialize, Clone, Debug, Default, PartialEq, Eq)]
pub struct UsageEvent {
    /// Título canônico do item na biblioteca (ou do slide, se não cadastrado).
    #[serde(default)]
    pub item: String,
    /// Tipo do item (`Músicas`, `Orações`, `Preces`), quando identificado.
    #[serde(default)]
    pub kind: String,
    /// Título da apresentação projetada.
    #[serde(default)]
    pub presentation: String,
    /// Seção do slide na apresentação.
    #[serde(default)]
    pub section: String,
    /// Data/hora local da projeção, `dd/mm/aaaa hh:mm`.
    #[serde(default)]
    pub presented_at: String,
}

/// Total de usos de um item, para relatório.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct UsageCount {
    pub item: String,
    pub kind: String,
    pub count: usize,
    /// Data/hora do uso mais recente (`dd/mm/aaaa hh:mm`).
    pub last_used: String,
}

/// Normaliza um título para comparação (sem espaços nas pontas, sem caixa).
pub fn normalize_title(title: &str) -> String {
    title.trim().to_lowercase()
}

/// Índice de títulos normalizados da biblioteca → (título original, tipo).
fn library_index(library: &Library) -> BTreeMap<String, (String, String)> {
    let mut map = BTreeMap::new();
    for item in &library.items {
        let title = item.title.trim();
        if title.is_empty() {
            continue;
        }
        map.entry(normalize_title(title))
            .or_insert_with(|| (title.to_string(), item.kind.label().to_string()));
    }
    map
}

/// Identifica os itens da biblioteca usados em `presentation` (sem repetir um
/// mesmo item entre os blocos de uma mesma música) e devolve os eventos.
pub fn events_for_presentation(
    presentation: &Presentation,
    library: &Library,
    presented_at: &str,
) -> Vec<UsageEvent> {
    let index = library_index(library);
    let presentation_title = presentation.title.trim().to_string();
    let mut seen: BTreeSet<String> = BTreeSet::new();
    let mut events = Vec::new();

    for slide in &presentation.slides {
        let title = normalize_title(&slide.title);
        if title.is_empty() || !seen.insert(title.clone()) {
            continue;
        }
        if let Some((canonical, kind)) = index.get(&title) {
            events.push(UsageEvent {
                item: canonical.clone(),
                kind: kind.clone(),
                presentation: presentation_title.clone(),
                section: slide.section.clone(),
                presented_at: presented_at.to_string(),
            });
        }
    }
    events
}

/// Agrega eventos por item e ordena do mais usado para o menos usado.
///
/// `date_filter` filtra pela data/hora (`""` para todos, `"dd/mm/aaaa"` para
/// uma celebração específica ou `"mm/aaaa"` para o mês).
pub fn report(events: &[UsageEvent], date_filter: &str) -> Vec<UsageCount> {
    let mut totals: BTreeMap<String, UsageCount> = BTreeMap::new();
    let filter = date_filter.trim();
    for event in events {
        if !filter.is_empty() && !event.presented_at.contains(filter) {
            continue;
        }
        let item = event.item.trim();
        if item.is_empty() {
            continue;
        }
        let entry = totals
            .entry(normalize_title(item))
            .or_insert_with(|| UsageCount {
                item: item.to_string(),
                kind: event.kind.clone(),
                ..UsageCount::default()
            });
        entry.count += 1;
        if event.presented_at > entry.last_used {
            entry.last_used = event.presented_at.clone();
        }
        if entry.kind.is_empty() {
            entry.kind = event.kind.clone();
        }
    }
    let mut result: Vec<UsageCount> = totals.into_values().collect();
    result.sort_by(|a, b| {
        b.count
            .cmp(&a.count)
            .then_with(|| a.item.to_lowercase().cmp(&b.item.to_lowercase()))
    });
    result
}

/// Número de usos de um item específico (para exibir ao lado da biblioteca).
pub fn count_for_item(events: &[UsageEvent], title: &str) -> usize {
    let key = normalize_title(title);
    if key.is_empty() {
        return 0;
    }
    events
        .iter()
        .filter(|e| normalize_title(&e.item) == key)
        .count()
}

/// Carrega eventos salvos; arquivo ausente ou inválido produz lista vazia.
pub fn load(path: &Path) -> Vec<UsageEvent> {
    match std::fs::read_to_string(path) {
        Ok(text) => serde_json::from_str(&text).unwrap_or_default(),
        Err(_) => Vec::new(),
    }
}

/// Salva os eventos, mantendo no máximo [`MAX_EVENTS`] (os mais recentes).
pub fn save(path: &Path, events: &[UsageEvent]) -> Result<(), String> {
    let trimmed = if events.len() > MAX_EVENTS {
        &events[events.len() - MAX_EVENTS..]
    } else {
        events
    };
    let json = serde_json::to_string_pretty(trimmed)
        .map_err(|err| format!("Não foi possível serializar o uso da biblioteca: {err}"))?;
    std::fs::write(path, json)
        .map_err(|err| format!("Não foi possível salvar {}: {err}", path.display()))
}

/// Escapa um campo de texto para CSV com aspas duplas (padrão Excel pt-BR).
fn csv_field(value: &str) -> String {
    format!("\"{}\"", value.replace('"', "\"\""))
}

/// Gera conteúdo CSV (separado por `;`, compatível com Excel em pt-BR).
pub fn csv(report: &[UsageCount]) -> String {
    let mut out = String::from("item;tipo;usos;ultimo_uso\n");
    for entry in report {
        out.push_str(&format!(
            "{};{};{};{}\n",
            csv_field(&entry.item),
            csv_field(&entry.kind),
            entry.count,
            csv_field(&entry.last_used)
        ));
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::library::{LibraryItem, LibraryKind};

    fn library() -> Library {
        Library {
            schema: crate::library::LIBRARY_SCHEMA_VERSION,
            items: vec![
                LibraryItem {
                    id: 1,
                    title: "Pão de cada dia".into(),
                    kind: LibraryKind::musica(),
                    ..LibraryItem::default()
                },
                LibraryItem {
                    id: 2,
                    title: "Pai Nosso".into(),
                    kind: LibraryKind::oracao(),
                    ..LibraryItem::default()
                },
            ],
        }
    }

    fn presentation(titles: &[&str]) -> Presentation {
        let mut p = Presentation::demo();
        p.slides = titles
            .iter()
            .enumerate()
            .map(|(i, title)| crate::model::Slide {
                id: i as u64 + 1,
                title: (*title).into(),
                ..crate::model::Slide::default()
            })
            .collect();
        p
    }

    #[test]
    fn events_identify_library_items_and_deduplicate_blocks() {
        let p = presentation(&[
            "Pão de cada dia",
            "",
            "",
            "Pai Nosso",
            "Leitura do Evangelho",
        ]);
        let events = events_for_presentation(&p, &library(), "27/12/2026 10:00");
        assert_eq!(events.len(), 2);
        assert_eq!(events[0].item, "Pão de cada dia");
        assert_eq!(events[0].kind, "Músicas");
        assert_eq!(events[0].presented_at, "27/12/2026 10:00");
        assert_eq!(events[1].item, "Pai Nosso");
        assert_eq!(events[1].kind, "Orações");
    }

    #[test]
    fn events_match_titles_case_insensitively() {
        let p = presentation(&["  pão de CADA dia  "]);
        let events = events_for_presentation(&p, &library(), "27/12/2026 10:00");
        assert_eq!(events.len(), 1);
        assert_eq!(events[0].item, "Pão de cada dia");
    }

    #[test]
    fn report_orders_by_usage_and_filters_by_date() {
        let events = vec![
            UsageEvent {
                item: "Pão de cada dia".into(),
                kind: "Músicas".into(),
                presented_at: "20/12/2026 10:00".into(),
                ..UsageEvent::default()
            },
            UsageEvent {
                item: "Pai Nosso".into(),
                kind: "Orações".into(),
                presented_at: "27/12/2026 10:30".into(),
                ..UsageEvent::default()
            },
            UsageEvent {
                item: "Pão de cada dia".into(),
                kind: "Músicas".into(),
                presented_at: "27/12/2026 09:00".into(),
                ..UsageEvent::default()
            },
        ];
        let all = report(&events, "");
        assert_eq!(all.len(), 2);
        assert_eq!(all[0].item, "Pão de cada dia");
        assert_eq!(all[0].count, 2);
        assert_eq!(all[0].last_used, "27/12/2026 09:00");

        let today = report(&events, "27/12/2026");
        assert_eq!(today.len(), 2);
        assert_eq!(today[0].item, "Pai Nosso");
        assert_eq!(today[0].count, 1);

        let month = report(&events, "12/2026");
        assert_eq!(month.len(), 2);
        assert!(report(&events, "28/12/2026").is_empty());
    }

    #[test]
    fn count_for_item_is_case_insensitive() {
        let events = vec![
            UsageEvent {
                item: "Pai Nosso".into(),
                ..UsageEvent::default()
            },
            UsageEvent {
                item: "pai nosso".into(),
                ..UsageEvent::default()
            },
        ];
        assert_eq!(count_for_item(&events, " PAI NOSSO "), 2);
        assert_eq!(count_for_item(&events, "Ave Maria"), 0);
    }

    #[test]
    fn save_and_load_roundtrip_and_caps_events() {
        let dir =
            std::env::temp_dir().join(format!("catholic-lyrics-usage-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("usage.json");
        let events: Vec<UsageEvent> = (0..(MAX_EVENTS + 10))
            .map(|i| UsageEvent {
                item: format!("Item {i}"),
                ..UsageEvent::default()
            })
            .collect();

        save(&path, &events).unwrap();
        let loaded = load(&path);
        assert_eq!(loaded.len(), MAX_EVENTS);
        assert_eq!(loaded[0].item, "Item 10");
        assert_eq!(
            loaded[MAX_EVENTS - 1].item,
            format!("Item {}", MAX_EVENTS + 9)
        );
        assert!(load(&dir.join("inexistente.json")).is_empty());
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn csv_escapes_separators_and_quotes() {
        let report = vec![UsageCount {
            item: "Ave; \"Maria\"".into(),
            kind: "Músicas".into(),
            count: 3,
            last_used: "27/12/2026 10:00".into(),
        }];
        let text = csv(&report);
        assert!(text.starts_with("item;tipo;usos;ultimo_uso\n"));
        assert!(text.contains("\"Ave; \"\"Maria\"\"\";\"Músicas\";3;\"27/12/2026 10:00\""));
    }
}
