//! Estado da aplicação e ações de alto nível (arquivos, navegação de modo, etc.).

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};
#[cfg(not(windows))]
use std::time::{SystemTime, UNIX_EPOCH};

use crate::library::{
    Library, LibraryItem, LibraryItemKind, load_library, save_library, split_content_blocks,
};
use crate::model::{Presentation, Slide, StructurePreset, ValidationIssue};
use crate::presenter_state::PresenterState;
use crate::storage;

/// Modo de operação principal da aplicação.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Mode {
    /// Edição da apresentação.
    Editor,
    /// Apresentação em andamento (com janela de exibição).
    Presenter,
    /// Apresentação manual da lista de avisos.
    Avisos,
    /// Imagem estática com relógio ao vivo.
    ImagemRelogio,
    /// Sorteio numérico configurável.
    Sorteio,
    /// Bingo com chamadas automáticas ou manuais.
    Bingo,
}

/// Registro de uma apresentação projetada (histórico da aba Principal).
#[derive(Clone, Debug, Default, serde::Serialize, serde::Deserialize, PartialEq, Eq)]
pub struct PresentationHistoryEntry {
    /// Título da apresentação no momento da projeção.
    #[serde(default)]
    pub title: String,
    /// Caminho do arquivo JSON (vazio se nunca foi salva).
    #[serde(default)]
    pub path: String,
    /// Data/hora local da projeção, `dd/mm/aaaa hh:mm`.
    #[serde(default)]
    pub presented_at: String,
    /// Quantidade de slides da apresentação.
    #[serde(default)]
    pub slide_count: usize,
}

/// Aba ativa do editor.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum EditorTab {
    /// Tela principal (abertura, histórico e ajuda rápida).
    #[default]
    Principal,
    /// Montagem dos slides (lista + edição em tela cheia).
    Montagem,
    /// Cadastro de músicas, orações e preces.
    Biblioteca,
    /// Informações sobre o sistema e o código-fonte.
    Sobre,
    /// Cadastro da lista de avisos e imagem do relógio.
    Avisos,
    /// Configuração do sorteio numérico.
    Sorteio,
    /// Configuração e início do bingo.
    Bingo,
    /// Configurações do aplicativo e backup.
    Configuracoes,
}

impl EditorTab {
    pub fn label(self) -> &'static str {
        match self {
            EditorTab::Principal => "Principal",
            EditorTab::Montagem => "Montagem",
            EditorTab::Biblioteca => "Biblioteca",
            EditorTab::Sobre => "Sobre",
            EditorTab::Avisos => "Avisos",
            EditorTab::Sorteio => "Sorteio",
            EditorTab::Bingo => "Bingo",
            EditorTab::Configuracoes => "Configurações",
        }
    }
}

/// Ação que depende de confirmação quando há alterações não salvas.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum PendingAction {
    /// Criar uma apresentação nova.
    New,
    /// Criar uma apresentação nova já com uma estrutura de seções.
    NewWithStructure(StructurePreset),
    /// Abrir o diálogo de escolha de arquivo.
    Open,
    /// Abrir um arquivo específico (ex.: arrastado para a janela).
    OpenPath(PathBuf),
    /// Abrir o diálogo de importação do PowerPoint.
    Import,
    /// Importar um arquivo específico do PowerPoint (ex.: arrastado para a janela).
    ImportPath(PathBuf),
}

/// Mensagem temporária exibida na parte inferior da janela.
#[derive(Clone, Debug)]
pub struct Toast {
    pub text: String,
    pub error: bool,
    pub created_at: Instant,
}

const TOAST_DURATION: Duration = Duration::from_secs(5);

#[derive(Clone, Debug)]
pub struct LibraryExportDraft {
    pub title: String,
    pub kind: LibraryItemKind,
    pub indices: Vec<usize>,
}

/// Estado e ações da aplicação Catholic Lyrics.
pub struct CatholicLyricsApp {
    /// Apresenta??o atualmente aberta.
    pub presentation: Presentation,
    /// Caminho do arquivo associado (se houver).
    pub file_path: Option<PathBuf>,
    /// Se h? altera??es n?o salvas.
    pub dirty: bool,
    /// Modo atual.
    pub mode: Mode,
    /// Slide selecionado no editor.
    pub selected_slide: usize,
    /// Slides selecionados na montagem (multi-seleção).
    pub selected_slides: BTreeSet<usize>,
    /// Âncora para seleção por Shift.
    pub selection_anchor: usize,
    /// Rascunho de exportação de slides selecionados para a biblioteca.
    pub library_export: Option<LibraryExportDraft>,
    /// Alternativa pr?-visualizada no editor (para slides de sele??o).
    pub preview_option: Option<usize>,
    /// Estado do modo apresentador.
    pub presenter: PresenterState,
    /// Problemas aguardando confirma??o antes de apresentar.
    pub pending_issues: Option<Vec<ValidationIssue>>,
    /// Se a janela de ajuda est? vis?vel.
    pub show_help: bool,
    /// Mensagem tempor?ria.
    pub toast: Option<Toast>,
    /// A??o aguardando decis?o sobre altera??es n?o salvas.
    pub pending_action: Option<PendingAction>,
    /// Estrutura de se??es selecionada na interface (aplicada ao clicar em ?Aplicar?).
    pub structure: StructurePreset,
    /// Biblioteca local (m?sicas, ora??es, preces).
    pub library: Library,
    /// Caminho do arquivo da biblioteca (se houver).
    pub library_path: Option<PathBuf>,
    /// Se h? altera??es n?o salvas na biblioteca.
    pub library_dirty: bool,
    /// Item selecionado na biblioteca.
    pub library_selected: usize,
    /// Busca na biblioteca.
    pub library_query: String,
    /// Categoria ativa na aba Biblioteca.
    pub library_kind: LibraryItemKind,
    /// Se a janela da biblioteca est? vis?vel.
    pub show_library: bool,
    /// Aba ativa no editor.
    pub editor_tab: EditorTab,
    /// Histórico das últimas apresentações projetadas (máx. 5).
    pub presentation_history: Vec<PresentationHistoryEntry>,
    /// Lista persistida de avisos e imagem estática do relógio.
    pub avisos: crate::avisos::AvisosDeck,
    pub avisos_path: PathBuf,
    pub avisos_selected: Option<usize>,
    pub youtube_input: String,
    pub avisos_player: crate::avisos::AvisosPlayer,
    /// Instância WebView do viewport raiz para reprodução integrada.
    pub avisos_webview: Option<egui_webview::WebViewInstance>,
    pub avisos_embedded_views: Option<eframe::EmbeddedViews>,
    pub avisos_webview_error: Option<String>,
    pub avisos_webview_item: Option<String>,
    pub avisos_stage_configured: bool,
    /// Preferências persistentes dos módulos Sorteio e Bingo.
    pub modulos: crate::sorteio::ModulosConfig,
    pub modulos_path: PathBuf,
    pub sorteio_draw: Option<crate::sorteio::NumberDraw>,
    pub bingo_draw: Option<crate::sorteio::NumberDraw>,
    pub bingo_auto: bool,
    pub bingo_manual_input: String,
    pub module_control_error: Option<String>,
    pub module_stage_open: bool,
    pub module_history_page: usize,
}

/// Caminhos de destino sem sobrescrever uma importação anterior.
fn powerpoint_import_paths(
    library_base: &Path,
    source: &Path,
    year: u32,
    month: u32,
) -> (PathBuf, PathBuf) {
    let month_dir = library_base
        .join("missas")
        .join(format!("{year:04}"))
        .join(format!("{:02}", month.clamp(1, 12)));
    let stem = source
        .file_stem()
        .and_then(|name| name.to_str())
        .map(storage::slugify)
        .unwrap_or_else(|| "apresentacao".to_string());

    for suffix in 1u32.. {
        let name = if suffix == 1 {
            stem.clone()
        } else {
            format!("{stem}-{suffix}")
        };
        let json_path = month_dir.join(format!("{name}.json"));
        let images_dir = month_dir.join(format!("{name}_slides"));
        if !json_path.exists() && !images_dir.exists() {
            return (json_path, images_dir);
        }
    }

    unreachable!("há sempre um nome de arquivo disponível")
}

/// Ano e mês locais no Windows, onde a importação PowerPoint via COM é suportada.
#[cfg(windows)]
fn current_year_month() -> (u32, u32) {
    #[repr(C)]
    struct WinSystemTime {
        year: u16,
        month: u16,
        day_of_week: u16,
        day: u16,
        hour: u16,
        minute: u16,
        second: u16,
        milliseconds: u16,
    }

    #[link(name = "kernel32")]
    unsafe extern "system" {
        fn GetLocalTime(system_time: *mut WinSystemTime);
    }

    let mut time = WinSystemTime {
        year: 0,
        month: 0,
        day_of_week: 0,
        day: 0,
        hour: 0,
        minute: 0,
        second: 0,
        milliseconds: 0,
    };
    // SAFETY: GetLocalTime writes a WinSystemTime into the valid pointer provided.
    unsafe { GetLocalTime(&mut time) };
    (u32::from(time.year), u32::from(time.month))
}

/// Fallback UTC date for platforms where image import is not available via COM.
#[cfg(not(windows))]
fn current_year_month() -> (u32, u32) {
    let days = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs()
        / 86_400;
    let mut remaining_days = days;
    let mut year = 1970u32;
    loop {
        let leap = year % 4 == 0 && (year % 100 != 0 || year % 400 == 0);
        let days_in_year = if leap { 366 } else { 365 };
        if remaining_days < days_in_year {
            break;
        }
        remaining_days -= days_in_year;
        year += 1;
    }
    let leap = year % 4 == 0 && (year % 100 != 0 || year % 400 == 0);
    let month_lengths = [
        31,
        if leap { 29 } else { 28 },
        31,
        30,
        31,
        30,
        31,
        31,
        30,
        31,
        30,
        31,
    ];
    let mut month = 1u32;
    for month_days in month_lengths {
        if remaining_days < month_days {
            break;
        }
        remaining_days -= month_days;
        month += 1;
    }
    (year, month)
}

impl CatholicLyricsApp {
    /// Cria a aplicação a partir de uma apresentação carregada.
    pub fn new(
        cc: &eframe::CreationContext<'_>,
        presentation: Presentation,
        file_path: Option<PathBuf>,
        start_presenting: bool,
    ) -> Self {
        configure_style(&cc.egui_ctx);
        let structure = presentation.structure;
        let avisos_path = crate::avisos::default_avisos_path();
        let (avisos, avisos_load_error) = match crate::avisos::AvisosDeck::load(&avisos_path) {
            Ok(deck) => (deck, None),
            Err(error) => (crate::avisos::AvisosDeck::default(), Some(error)),
        };
        let modulos_path = crate::sorteio::default_modules_path();
        let (modulos, modulos_load_error) = match crate::sorteio::ModulosConfig::load(&modulos_path)
        {
            Ok(config) => (config, None),
            Err(error) => (crate::sorteio::ModulosConfig::default(), Some(error)),
        };
        let avisos_embedded_views = Some(cc.embedded_views().clone());
        let mut app = Self {
            presentation,
            file_path,
            dirty: false,
            mode: Mode::Editor,
            selected_slide: 0,
            selected_slides: BTreeSet::new(),
            selection_anchor: 0,
            library_export: None,
            preview_option: None,
            presenter: PresenterState::start(&Presentation::default(), 0),
            pending_issues: None,
            show_help: false,
            toast: None,
            pending_action: None,
            structure,
            library: Library::new_empty(),
            library_path: None,
            library_dirty: false,
            library_selected: 0,
            library_query: String::new(),
            library_kind: LibraryItemKind::Musica,
            show_library: false,
            editor_tab: EditorTab::default(),
            presentation_history: Vec::new(),
            avisos,
            avisos_path,
            avisos_selected: None,
            youtube_input: String::new(),
            avisos_player: crate::avisos::AvisosPlayer::default(),
            avisos_webview: None,
            avisos_embedded_views,
            avisos_webview_error: None,
            avisos_webview_item: None,
            avisos_stage_configured: false,
            modulos,
            modulos_path,
            sorteio_draw: None,
            bingo_draw: None,
            bingo_auto: true,
            bingo_manual_input: String::new(),
            module_control_error: None,
            module_stage_open: false,
            module_history_page: 0,
        };
        app.try_autoload_library();
        app.load_history();
        if let Some(error) = avisos_load_error {
            app.toast(error, true);
        }
        if let Some(error) = modulos_load_error {
            app.toast(error, true);
        }
        if start_presenting {
            app.enter_presenter();
        }
        app
    }

    /// Exibe uma mensagem temporária.
    pub fn toast(&mut self, text: impl Into<String>, error: bool) {
        self.toast = Some(Toast {
            text: text.into(),
            error,
            created_at: Instant::now(),
        });
    }

    /// Entra no modo apresentador (sem validação: chamado após confirmação).
    pub fn enter_presenter(&mut self) {
        if self.presentation.slides.is_empty() {
            self.toast("Adicione pelo menos um slide antes de apresentar.", true);
            return;
        }
        let index = self
            .selected_slide
            .min(self.presentation.slides.len().saturating_sub(1));
        self.presenter = PresenterState::start(&self.presentation, index);
        self.pending_issues = None;
        self.mode = Mode::Presenter;
        self.record_history();
    }

    /// Sai do modo apresentador e volta ao editor no slide que estava ativo.
    pub fn exit_presenter(&mut self) {
        self.presenter.stage_open = false;
        self.selected_slide = self
            .presenter
            .active_index
            .min(self.presentation.slides.len().saturating_sub(1));
        self.preview_option = None;
        self.mode = Mode::Editor;
    }

    pub fn start_avisos(&mut self) {
        if self.avisos.items.is_empty() {
            self.toast("Cadastre pelo menos um aviso antes de apresentar.", true);
            return;
        }
        self.avisos_player = crate::avisos::AvisosPlayer::new(self.avisos.items.len());
        self.avisos_webview_item = None;
        self.avisos_stage_configured = false;
        self.mode = Mode::Avisos;
    }

    pub fn start_image_clock(&mut self) {
        if self
            .avisos
            .clock_image_path
            .as_deref()
            .is_none_or(|path| !Path::new(path).is_file())
        {
            self.toast(
                "Selecione uma imagem existente para o módulo Imagem + Relógio.",
                true,
            );
            self.editor_tab = EditorTab::Avisos;
            return;
        }
        self.avisos_stage_configured = false;
        self.mode = Mode::ImagemRelogio;
    }

    pub fn exit_avisos(&mut self) {
        self.avisos_stage_configured = false;
        self.avisos_webview_item = None;
        self.mode = Mode::Editor;
    }

    pub fn save_avisos(&mut self) -> bool {
        match self.avisos.save(&self.avisos_path) {
            Ok(()) => {
                self.toast(
                    format!("Avisos salvos em {}", self.avisos_path.display()),
                    false,
                );
                true
            }
            Err(error) => {
                self.toast(error, true);
                false
            }
        }
    }

    pub fn save_modulos(&mut self) -> bool {
        match self.modulos.save(&self.modulos_path) {
            Ok(()) => true,
            Err(error) => {
                self.toast(error, true);
                false
            }
        }
    }

    pub fn start_sorteio(&mut self) {
        let numbers = match self.modulos.sorteio.pool() {
            Ok(numbers) => numbers,
            Err(error) => {
                self.toast(error, true);
                return;
            }
        };
        match crate::sorteio::NumberDraw::new(numbers, self.modulos.sorteio.quantidade) {
            Ok(draw) => {
                self.sorteio_draw = Some(draw);
                self.module_control_error = None;
                self.editor_tab = EditorTab::Sorteio;
                self.module_stage_open = true;
                self.module_history_page = 0;
                self.mode = Mode::Sorteio;
            }
            Err(error) => self.toast(error, true),
        }
    }

    pub fn start_bingo(&mut self, automatic: bool) {
        match crate::sorteio::NumberDraw::new(
            crate::sorteio::bingo_pool(),
            crate::sorteio::BINGO_MAX as usize,
        ) {
            Ok(draw) => {
                self.bingo_draw = Some(draw);
                self.bingo_auto = automatic;
                self.bingo_manual_input.clear();
                self.module_control_error = None;
                self.editor_tab = EditorTab::Bingo;
                self.module_stage_open = true;
                self.module_history_page = 0;
                self.mode = Mode::Bingo;
            }
            Err(error) => self.toast(error, true),
        }
    }

    pub fn exit_number_module(&mut self) {
        self.module_stage_open = false;
        self.mode = Mode::Editor;
    }

    pub fn draw_next_sorteio_number(&mut self) -> Option<u32> {
        let number = self.sorteio_draw.as_mut()?.draw_next();
        if number.is_some() {
            self.module_history_page = self
                .sorteio_draw
                .as_ref()
                .map_or(0, |draw| draw.drawn().len().saturating_sub(1) / 90);
        }
        number
    }

    pub fn draw_next_bingo_number(&mut self) -> Option<u32> {
        let number = self.bingo_draw.as_mut()?.draw_next();
        if number.is_some() {
            self.module_history_page = self
                .bingo_draw
                .as_ref()
                .map_or(0, |draw| draw.drawn().len().saturating_sub(1) / 90);
        }
        number
    }

    pub fn draw_manual_bingo_number(&mut self) -> Result<u32, String> {
        let raw = self.bingo_manual_input.trim();
        let number = raw
            .parse::<u32>()
            .map_err(|_| "Digite um número inteiro entre 1 e 90.".to_string())?;
        let result = self
            .bingo_draw
            .as_mut()
            .ok_or_else(|| "Inicie uma partida de bingo antes de registrar números.".to_string())?
            .draw_manual(number);
        if result.is_ok() {
            self.bingo_manual_input.clear();
            self.module_control_error = None;
            self.module_history_page = self
                .bingo_draw
                .as_ref()
                .map_or(0, |draw| draw.drawn().len().saturating_sub(1) / 90);
        }
        result
    }

    /// Valida a apresentação e entra no modo apresentador (pedindo confirmação se houver problemas).
    pub fn request_present(&mut self) {
        if self.presentation.slides.is_empty() {
            self.toast("Adicione pelo menos um slide antes de apresentar.", true);
            return;
        }
        let issues = self.presentation.validate();
        if issues.is_empty() {
            self.enter_presenter();
        } else {
            self.pending_issues = Some(issues);
        }
    }

    /// Adiciona um slide novo logo após o slide selecionado.
    pub fn add_slide(&mut self) {
        let id = self.presentation.next_slide_id();
        let insert_at = if self.presentation.slides.is_empty() {
            0
        } else {
            (self.selected_slide + 1).min(self.presentation.slides.len())
        };
        let index = self
            .presentation
            .insert_slide(insert_at, Slide::new_normal(id));
        self.selected_slide = index;
        self.selection_anchor = index;
        self.selected_slides.clear();
        self.selected_slides.insert(index);
        self.preview_option = None;
        self.dirty = true;
    }

    /// Duplica o slide selecionado.
    pub fn duplicate_slide(&mut self) {
        if self.presentation.slides.is_empty() {
            return;
        }
        if let Some(index) = self.presentation.duplicate_slide(self.selected_slide) {
            self.selected_slide = index;
            self.selection_anchor = index;
            self.selected_slides.clear();
            self.selected_slides.insert(index);
            self.preview_option = None;
            self.dirty = true;
        }
    }

    pub fn select_slide_only(&mut self, index: usize) {
        if self.presentation.slides.is_empty() {
            self.selected_slide = 0;
            self.selected_slides.clear();
            self.selection_anchor = 0;
            return;
        }
        let index = index.min(self.presentation.slides.len() - 1);
        self.selected_slide = index;
        self.selection_anchor = index;
        self.selected_slides.clear();
        self.selected_slides.insert(index);
        self.preview_option = None;
    }

    pub fn toggle_slide_selection(&mut self, index: usize) {
        if self.presentation.slides.is_empty() {
            return;
        }
        let index = index.min(self.presentation.slides.len() - 1);
        if self.selected_slides.is_empty() {
            self.selected_slides
                .insert(self.selected_slide.min(self.presentation.slides.len() - 1));
        }
        if self.selected_slides.contains(&index) && self.selected_slides.len() > 1 {
            self.selected_slides.remove(&index);
            if self.selected_slide == index
                && let Some(&next) = self.selected_slides.iter().next()
            {
                self.selected_slide = next;
            }
        } else {
            self.selected_slides.insert(index);
            self.selected_slide = index;
        }
        self.selection_anchor = index;
        self.preview_option = None;
    }

    pub fn extend_slide_selection(&mut self, index: usize) {
        if self.presentation.slides.is_empty() {
            return;
        }
        let anchor = self
            .selection_anchor
            .min(self.presentation.slides.len() - 1);
        let end = index.min(self.presentation.slides.len() - 1);
        let start = anchor.min(end);
        let stop = anchor.max(end);
        self.selected_slides.clear();
        for item in start..=stop {
            self.selected_slides.insert(item);
        }
        self.selected_slide = end;
        self.preview_option = None;
    }

    pub fn selected_slide_indices(&self) -> Vec<usize> {
        let mut indices = if self.selected_slides.is_empty() {
            vec![self.selected_slide]
        } else {
            self.selected_slides.iter().copied().collect()
        };
        indices.retain(|index| *index < self.presentation.slides.len());
        if indices.is_empty() && !self.presentation.slides.is_empty() {
            indices.push(self.selected_slide.min(self.presentation.slides.len() - 1));
        }
        indices
    }

    pub fn library_item_from_slides(
        &self,
        indices: &[usize],
        kind: LibraryItemKind,
    ) -> Option<LibraryItem> {
        let mut indices = indices.to_vec();
        indices.sort_unstable();
        indices.dedup();
        indices.retain(|index| *index < self.presentation.slides.len());
        let first = self.presentation.slides.get(*indices.first()?)?;
        let title = if !first.title.trim().is_empty() {
            first.title.trim().to_string()
        } else {
            kind.label().to_string()
        };
        let mut blocks = Vec::new();
        for index in indices {
            if let Some(slide) = self.presentation.slides.get(index) {
                let text = slide.body.trim();
                if !text.is_empty() {
                    blocks.push(text.to_string());
                }
            }
        }
        let mut item = LibraryItem::new(self.library.next_id(), kind);
        item.title = title;
        item.content = blocks.join("\n\n");
        item.suggested_section = first.section.clone();
        Some(item)
    }

    pub fn backup_project_files(&mut self) {
        let default_name = format!(
            "catholic-lyrics-backup-{}.zip",
            crate::presenter::local_datetime_br()
                .replace(':', "-")
                .replace(' ', "_")
        );
        let Some(dest) = storage::save_backup_dialog(&default_name) else {
            return;
        };

        let mut roots: Vec<(String, PathBuf)> = Vec::new();
        let data_dir = crate::library::default_app_data_dir();
        if data_dir.exists() {
            roots.push(("CatholicLyrics".to_string(), data_dir));
        }

        if let Some(path) = &self.file_path
            && path.exists()
        {
            roots.push(("apresentacao-atual".to_string(), path.clone()));
        }

        if roots.is_empty() {
            self.toast("Nenhum arquivo encontrado para backup.".to_string(), true);
            return;
        }

        match storage::write_backup_zip(&dest, &roots) {
            Ok(count) => self.toast(
                format!("Backup criado com {count} arquivo(s): {}", dest.display()),
                false,
            ),
            Err(err) => self.toast(err, true),
        }
    }

    pub fn save_selected_slides_as_library_item(
        &mut self,
        indices: &[usize],
        kind: LibraryItemKind,
        title: &str,
    ) -> Result<PathBuf, String> {
        let mut item = self
            .library_item_from_slides(indices, kind)
            .ok_or_else(|| "Selecione ao menos um slide para salvar.".to_string())?;
        if !title.trim().is_empty() {
            item.title = title.trim().to_string();
        }
        let base_dir = crate::library::default_library_base_dir();
        let mut path = crate::library::library_item_path(&base_dir, kind, &item.title);
        if path.exists() {
            let stem = path
                .file_stem()
                .and_then(|name| name.to_str())
                .unwrap_or("item")
                .to_string();
            let mut n = 2usize;
            loop {
                let candidate = path
                    .parent()
                    .unwrap_or(&base_dir)
                    .join(format!("{stem}-{n}.json"));
                if !candidate.exists() {
                    path = candidate;
                    break;
                }
                n += 1;
            }
        }
        crate::library::save_library_item_file(&path, &item)?;

        // Mantém a biblioteca em memória atualizada.
        let mut loaded = item.clone();
        loaded.kind = kind;
        let exists = self.library.items.iter().any(|existing| {
            existing.title.trim() == loaded.title.trim() && existing.kind == loaded.kind
        });
        if !exists {
            self.library.items.push(loaded);
            self.library_dirty = false;
        }
        Ok(path)
    }

    pub fn is_slide_selected(&self, index: usize) -> bool {
        if self.selected_slides.is_empty() {
            self.selected_slide == index
        } else {
            self.selected_slides.contains(&index)
        }
    }

    /// Remove o(s) slide(s) selecionado(s).
    pub fn remove_slide(&mut self) {
        if self.presentation.slides.is_empty() {
            return;
        }
        let mut indices = self.selected_slide_indices();
        if indices.is_empty() {
            return;
        }
        indices.sort_unstable();
        indices.reverse();
        let mut removed = false;
        for index in indices {
            if self.presentation.remove_slide(index).is_some() {
                removed = true;
            }
        }
        if removed {
            if self.presentation.slides.is_empty() {
                self.selected_slide = 0;
                self.selection_anchor = 0;
                self.selected_slides.clear();
            } else {
                let next = self
                    .selected_slide
                    .min(self.presentation.slides.len().saturating_sub(1));
                self.select_slide_only(next);
            }
            self.preview_option = None;
            self.dirty = true;
        }
    }

    /// Move o slide selecionado `delta` posições.
    /// Quando o slide faz parte de um grupo, move o grupo inteiro.
    pub fn move_slide(&mut self, delta: i32) {
        if self.presentation.slides.is_empty() || delta == 0 {
            return;
        }
        let groups = crate::model::group_slides(&self.presentation.slides);
        let Some(group) = groups
            .iter()
            .find(|group| group.indices.contains(&self.selected_slide))
            .cloned()
        else {
            return;
        };

        if group.indices.len() <= 1 {
            if let Some(new_index) = self.presentation.move_slide(self.selected_slide, delta)
                && new_index != self.selected_slide
            {
                self.selected_slide = new_index;
                self.selection_anchor = new_index;
                self.selected_slides.clear();
                self.selected_slides.insert(new_index);
                self.preview_option = None;
                self.dirty = true;
            }
            return;
        }

        let start = *group.indices.first().unwrap_or(&self.selected_slide);
        let end = *group.indices.last().unwrap_or(&self.selected_slide);
        let block_len = end - start + 1;
        let selected_offset = self.selected_slide.saturating_sub(start);

        let target_start = if delta < 0 {
            if start == 0 {
                return;
            }
            let prev_index = start - 1;
            groups
                .iter()
                .find(|candidate| candidate.indices.contains(&prev_index))
                .and_then(|candidate| candidate.indices.first().copied())
                .unwrap_or(prev_index)
        } else {
            if end + 1 >= self.presentation.slides.len() {
                return;
            }
            let next_index = end + 1;
            let next_group = groups
                .iter()
                .find(|candidate| candidate.indices.contains(&next_index));
            let next_len = next_group
                .map(|candidate| candidate.indices.len())
                .unwrap_or(1);
            start + next_len
        };

        let block: Vec<_> = self.presentation.slides.drain(start..=end).collect();
        let insert_at = target_start.min(self.presentation.slides.len());
        for (offset, slide) in block.into_iter().enumerate() {
            self.presentation.slides.insert(insert_at + offset, slide);
        }

        self.selected_slide = insert_at + selected_offset.min(block_len.saturating_sub(1));
        self.selection_anchor = self.selected_slide;
        self.selected_slides.clear();
        self.selected_slides.insert(self.selected_slide);
        self.preview_option = None;
        self.dirty = true;
    }

    /// Move o slide de `from` para a posição final `to` (usado pelo
    /// arrastar-e-soltar da lista de slides). Devolve `true` se mudou.
    pub fn move_slide_to(&mut self, from: usize, to: usize) -> bool {
        let len = self.presentation.slides.len();
        if from >= len || to >= len || from == to {
            return false;
        }
        let slide = self.presentation.slides.remove(from);
        self.presentation.slides.insert(to, slide);
        self.selected_slide = to;
        self.preview_option = None;
        self.dirty = true;
        true
    }

    /// Nome sugerido para o arquivo JSON.
    pub fn default_json_name(&self) -> String {
        format!("{}.json", storage::slugify(&self.presentation.title))
    }

    /// Nome sugerido para o arquivo HTML.
    pub fn default_html_name(&self) -> String {
        format!("{}.html", storage::slugify(&self.presentation.title))
    }

    /// Nova apresentação (um slide em branco).
    pub fn action_new(&mut self) {
        self.presentation = Presentation::new_empty();
        self.structure = self.presentation.structure;
        self.file_path = None;
        self.dirty = false;
        self.selected_slide = 0;
        self.preview_option = None;
        self.pending_issues = None;
        self.pending_action = None;
        self.mode = Mode::Editor;
        self.toast("Nova apresentação criada.", false);
    }

    /// Nova apresentação com um slide-esqueleto por seção da estrutura escolhida.
    pub fn action_new_with_structure(&mut self, preset: StructurePreset) {
        self.presentation = Presentation::new_with_structure(preset);
        self.structure = preset;
        self.file_path = None;
        self.dirty = false;
        self.selected_slide = 0;
        self.preview_option = None;
        self.pending_issues = None;
        self.pending_action = None;
        self.mode = Mode::Editor;
        self.toast(
            format!("Nova apresentação com a estrutura: {}", preset.label()),
            false,
        );
    }

    /// Pede uma nova apresentação com estrutura; pergunta antes se houver alterações
    /// não salvas.
    pub fn request_new_with_structure(&mut self, preset: StructurePreset) {
        if self.dirty {
            self.pending_action = Some(PendingAction::NewWithStructure(preset));
        } else {
            self.action_new_with_structure(preset);
        }
    }

    /// Aplica a estrutura selecionada (`self.structure`) aos slides atuais,
    /// reclassificando-os nas seções por palavras-chave.
    pub fn apply_structure(&mut self) {
        if self.presentation.slides.is_empty() {
            self.toast(
                "Adicione pelo menos um slide antes de aplicar a estrutura.",
                true,
            );
            return;
        }
        let report = self.presentation.apply_structure(self.structure);
        self.dirty = true;
        self.preview_option = None;
        self.toast(format!("Estrutura aplicada: {}", report.summary()), false);
    }

    /// Abre o diálogo de escolha de arquivo e carrega a apresentação.
    pub fn action_open(&mut self) {
        if let Some(path) = storage::open_dialog() {
            self.open_path(&path);
        }
    }

    /// Pede uma nova apresentação; se houver alterações não salvas, pergunta antes.
    pub fn request_new(&mut self) {
        if self.dirty {
            self.pending_action = Some(PendingAction::New);
        } else {
            self.action_new();
        }
    }

    /// Pede para abrir um arquivo; se houver alterações não salvas, pergunta antes.
    pub fn request_open(&mut self) {
        if self.dirty {
            self.pending_action = Some(PendingAction::Open);
        } else {
            self.action_open();
        }
    }

    /// Pede para abrir um arquivo específico (ex.: arrastado para a janela).
    pub fn request_open_path(&mut self, path: PathBuf) {
        if self.dirty {
            self.pending_action = Some(PendingAction::OpenPath(path));
        } else {
            self.open_path(&path);
        }
    }

    /// Pede para importar uma apresentação do PowerPoint; pergunta antes se houver
    /// alterações não salvas.
    pub fn request_import(&mut self) {
        if self.dirty {
            self.pending_action = Some(PendingAction::Import);
        } else {
            self.action_import();
        }
    }

    /// Pede para importar um arquivo específico do PowerPoint (ex.: arrastado).
    pub fn request_import_path(&mut self, path: PathBuf) {
        if self.dirty {
            self.pending_action = Some(PendingAction::ImportPath(path));
        } else {
            self.import_path(&path);
        }
    }

    /// Abre o diálogo de escolha de arquivo do PowerPoint e importa o escolhido.
    pub fn action_import(&mut self) {
        if let Some(path) = storage::open_pptx_dialog() {
            self.import_path(&path);
        }
    }

    /// Importa um arquivo `.pptx`/`.ppt`, substituindo a apresentação atual.
    /// A apresentação importada fica marcada como não salva e sem arquivo associado.
    /// Os slides são classificados nas seções da estrutura selecionada (`self.structure`).
    pub fn import_path(&mut self, path: &Path) {
        match crate::import::import_file_with_structure(path, self.structure) {
            Ok(imported) => {
                self.presentation = imported.presentation;
                self.structure = self.presentation.structure;
                self.file_path = None;
                self.dirty = true;
                self.selected_slide = 0;
                self.preview_option = None;
                self.pending_issues = None;
                self.pending_action = None;
                self.mode = Mode::Editor;
                self.toast(
                    format!("PowerPoint importado: {}", imported.report.summary()),
                    false,
                );
            }
            Err(err) => self.toast(err, true),
        }
    }

    /// Executa a ação pendente, salvando antes se solicitado.
    /// Se o salvamento for cancelado ou falhar, a decisão continua pendente.
    pub fn resolve_pending_action(&mut self, save_first: bool) {
        let Some(action) = self.pending_action.take() else {
            return;
        };
        if save_first && !self.action_save() {
            self.pending_action = Some(action);
            return;
        }
        match action {
            PendingAction::New => self.action_new(),
            PendingAction::NewWithStructure(preset) => self.action_new_with_structure(preset),
            PendingAction::Open => self.action_open(),
            PendingAction::OpenPath(path) => self.open_path(&path),
            PendingAction::Import => self.action_import(),
            PendingAction::ImportPath(path) => self.import_path(&path),
        }
    }

    /// Cancela a ação pendente.
    pub fn cancel_pending_action(&mut self) {
        self.pending_action = None;
    }

    /// Carrega uma apresentação de um caminho.
    ///
    /// Arquivos `.ppt`/`.pptx` escolhidos em **Abrir** são importados com cada
    /// slide em imagem (PNG), exibidos na íntegra.
    pub fn open_path(&mut self, path: &Path) {
        if crate::import::is_importable_path(path) {
            self.open_powerpoint_as_images(path);
            return;
        }
        match storage::load_presentation(path) {
            Ok(presentation) => {
                self.presentation = presentation;
                self.structure = self.presentation.structure;
                self.file_path = Some(path.to_path_buf());
                self.dirty = false;
                self.selected_slide = 0;
                self.preview_option = None;
                self.pending_issues = None;
                self.mode = Mode::Editor;
                self.toast(format!("Aberta: {}", path.display()), false);
            }
            Err(err) => self.toast(err, true),
        }
    }

    /// Pasta das imagens de um PowerPoint importado dentro de
    /// `biblioteca/missas/AAAA/MM`.
    pub fn images_dir_for_source(path: &Path) -> PathBuf {
        let (year, month) = current_year_month();
        let (_, images_dir) = powerpoint_import_paths(
            &crate::library::default_library_base_dir(),
            path,
            year,
            month,
        );
        images_dir
    }

    /// Importa um `.ppt`/`.pptx` com cada slide em imagem (PNG), substituindo a
    /// apresentação atual e salvando o JSON junto das imagens na biblioteca de missas.
    pub fn open_powerpoint_as_images(&mut self, path: &Path) {
        let (year, month) = current_year_month();
        let (json_path, images_dir) = powerpoint_import_paths(
            &crate::library::default_library_base_dir(),
            path,
            year,
            month,
        );
        match crate::import::import_file_as_images(path, self.structure, &images_dir) {
            Ok(imported) => {
                self.presentation = imported.presentation;
                self.structure = self.presentation.structure;
                self.file_path = None;
                self.dirty = true;
                self.selected_slide = 0;
                self.preview_option = None;
                self.pending_issues = None;
                self.pending_action = None;
                self.mode = Mode::Editor;
                if self.save_to(&json_path) {
                    self.toast(
                        format!(
                            "PowerPoint importado: {} · JSON em {}",
                            imported.report.summary(),
                            json_path.display()
                        ),
                        false,
                    );
                }
            }
            Err(err) => self.toast(err, true),
        }
    }

    /// Salva (ou abre "Salvar como" se ainda não houver arquivo).
    pub fn action_save(&mut self) -> bool {
        match self.file_path.clone() {
            Some(path) => self.save_to(&path),
            None => self.action_save_as(),
        }
    }

    /// Sempre pergunta o caminho antes de salvar.
    pub fn action_save_as(&mut self) -> bool {
        match storage::save_json_dialog(&self.default_json_name()) {
            Some(path) => self.save_to(&path),
            None => false,
        }
    }

    /// Salva a apresentação em um caminho específico.
    pub fn save_to(&mut self, path: &Path) -> bool {
        match storage::save_presentation(path, &self.presentation) {
            Ok(()) => {
                self.file_path = Some(path.to_path_buf());
                self.dirty = false;
                self.toast(format!("Salvo em {}", path.display()), false);
                true
            }
            Err(err) => {
                self.toast(err, true);
                false
            }
        }
    }

    /// Exporta a apresentação como HTML.
    pub fn action_export_html(&mut self) {
        if let Some(path) = storage::save_html_dialog(&self.default_html_name()) {
            match storage::write_html(&path, &self.presentation) {
                Ok(()) => self.toast(format!("HTML exportado: {}", path.display()), false),
                Err(err) => self.toast(err, true),
            }
        }
    }

    /// Rótulo do arquivo atual com indicação de alterações não salvas.
    pub fn file_label(&self) -> String {
        let name = match &self.file_path {
            Some(path) => path
                .file_name()
                .and_then(|name| name.to_str())
                .unwrap_or("arquivo")
                .to_string(),
            None => "sem arquivo".to_string(),
        };
        if self.dirty {
            format!("{name}  •  alterações não salvas")
        } else {
            name
        }
    }

    /// Arquivo do histórico de apresentações, ao lado do executável.
    fn history_path() -> PathBuf {
        crate::library::default_app_data_dir().join("historico.json")
    }

    /// Carrega as últimas apresentações projetadas (máx. 5), se existirem.
    fn load_history(&mut self) {
        let path = Self::history_path();
        if let Ok(text) = std::fs::read_to_string(&path) {
            if let Ok(mut entries) = serde_json::from_str::<Vec<PresentationHistoryEntry>>(&text) {
                entries.truncate(5);
                self.presentation_history = entries;
            }
        }
    }

    /// Registra a apresentação atual no topo do histórico (máx. 5) e salva.
    fn record_history(&mut self) {
        let title = self.presentation.title.trim().to_string();
        let title = if !title.is_empty() {
            title
        } else if let Some(path) = &self.file_path {
            path.file_stem()
                .and_then(|name| name.to_str())
                .unwrap_or("Sem título")
                .to_string()
        } else {
            "Sem título".to_string()
        };
        let path = self
            .file_path
            .as_ref()
            .map(|p| p.display().to_string())
            .unwrap_or_default();

        self.presentation_history.retain(|entry| {
            if !path.is_empty() {
                entry.path != path
            } else {
                entry.title != title
            }
        });
        self.presentation_history.insert(
            0,
            PresentationHistoryEntry {
                title,
                path,
                presented_at: crate::presenter::local_datetime_br(),
                slide_count: self.presentation.slides.len(),
            },
        );
        self.presentation_history.truncate(5);

        if let Ok(json) = serde_json::to_string_pretty(&self.presentation_history) {
            let _ = std::fs::write(Self::history_path(), json);
        }
    }

    /// Abre um arquivo gerado na montagem e inicia a exibição dele do primeiro slide.
    ///
    /// Usado pelo seletor de arquivos da tela do apresentador.
    pub fn open_presentation_for_presenting(&mut self, path: &Path) {
        match storage::load_presentation(path) {
            Ok(presentation) => {
                if presentation.slides.is_empty() {
                    self.toast(
                        format!("“{}” não tem slides para projetar.", path.display()),
                        true,
                    );
                    return;
                }
                self.presentation = presentation;
                self.file_path = Some(path.to_path_buf());
                self.dirty = false;
                self.selected_slide = 0;
                self.presenter = PresenterState::start(&self.presentation, 0);
                self.record_history();
            }
            Err(err) => self.toast(err, true),
        }
    }

    fn try_autoload_library(&mut self) {
        // Bases procuradas (nesta ordem): pasta da apresentação, cwd, pasta do executável.
        let mut bases: Vec<PathBuf> = Vec::new();
        if let Some(path) = &self.file_path {
            if let Some(parent) = path.parent() {
                bases.push(parent.to_path_buf());
            }
        }
        if let Ok(cwd) = std::env::current_dir() {
            bases.push(cwd);
        }
        if let Ok(exe) = std::env::current_exe() {
            if let Some(dir) = exe.parent() {
                bases.push(dir.to_path_buf());
            }
        }
        bases.dedup();

        // 1) Biblioteca consolidada (primeira encontrada).
        for base in &bases {
            let candidate = base.join("biblioteca.json");
            if candidate.exists() {
                if let Ok(library) = load_library(&candidate) {
                    self.library = library;
                    self.library_path = Some(candidate);
                }
                break;
            }
        }

        // 2) Arquivos individuais em biblioteca/{musicas,oracoes,preces} dessas bases.
        let mut folder_items: Vec<crate::library::LibraryItem> = Vec::new();
        for base in &bases {
            for (subdir, kind) in [
                ("musicas", LibraryItemKind::Musica),
                ("musica", LibraryItemKind::Musica),
                ("oracoes", LibraryItemKind::Oracao),
                ("oracao", LibraryItemKind::Oracao),
                ("preces", LibraryItemKind::Prece),
                ("prece", LibraryItemKind::Prece),
            ] {
                folder_items.extend(crate::library::scan_library_folder(
                    &base.join("biblioteca").join(subdir),
                    kind,
                ));
            }
        }

        if !folder_items.is_empty() {
            // Mescla sem duplicar (mesma fonte ou mesmo título+tipo) e renumera os IDs.
            let key_of = |item: &LibraryItem| {
                let source = item.source.trim().to_lowercase();
                if !source.is_empty() {
                    format!("fonte:{}", source)
                } else {
                    format!(
                        "titulo:{}:{}",
                        item.kind.label(),
                        crate::model::normalize_text(item.title.trim())
                    )
                }
            };
            let mut seen: std::collections::HashSet<String> =
                self.library.items.iter().map(&key_of).collect();
            for item in folder_items {
                if seen.insert(key_of(&item)) {
                    self.library.items.push(item);
                }
            }
            if self.library_path.is_none() {
                if let Some(base) = bases.first() {
                    self.library_path = Some(base.join("biblioteca.json"));
                }
            }
        }

        for (index, item) in self.library.items.iter_mut().enumerate() {
            item.id = index as u64 + 1;
        }
        self.library_dirty = false;
        self.library_selected = 0;
    }

    // ---------------------------------------------------------------------
    // Biblioteca (m?sicas, ora??es, preces)
    // ---------------------------------------------------------------------

    pub fn action_library_new(&mut self) {
        self.library = Library::new_empty();
        self.library_path = None;
        self.library_dirty = false;
        self.library_selected = 0;
        self.library_query.clear();
        self.toast("Nova biblioteca criada.", false);
    }

    pub fn action_library_open(&mut self) {
        if let Some(path) = storage::open_library_dialog() {
            self.library_open_path(&path);
        }
    }

    pub fn library_open_path(&mut self, path: &Path) {
        match load_library(path) {
            Ok(library) => {
                self.library = library;
                self.library_path = Some(path.to_path_buf());
                self.library_dirty = false;
                self.library_selected = 0;
                self.toast(format!("Biblioteca aberta: {}", path.display()), false);
            }
            Err(err) => self.toast(err, true),
        }
    }

    pub fn action_library_save(&mut self) -> bool {
        match self.library_path.clone() {
            Some(path) => self.library_save_to(&path),
            None => self.action_library_save_as(),
        }
    }

    pub fn action_library_save_as(&mut self) -> bool {
        let name = self
            .library_path
            .as_ref()
            .and_then(|p| p.file_name())
            .and_then(|n| n.to_str())
            .unwrap_or("biblioteca.json");
        match storage::save_library_dialog(name) {
            Some(path) => self.library_save_to(&path),
            None => false,
        }
    }

    pub fn library_save_to(&mut self, path: &Path) -> bool {
        match save_library(path, &self.library) {
            Ok(()) => {
                self.library_path = Some(path.to_path_buf());
                self.library_dirty = false;
                self.toast(format!("Biblioteca salva em {}", path.display()), false);
                true
            }
            Err(err) => {
                self.toast(err, true);
                false
            }
        }
    }

    pub fn library_add_item(&mut self, kind: LibraryItemKind) {
        let id = self.library.next_id();
        let index = self.library.add_item(LibraryItem::new(id, kind));
        self.library_selected = index;
        self.library_dirty = true;
    }

    pub fn library_duplicate_item(&mut self) {
        if let Some(index) = self.library.duplicate_item(self.library_selected) {
            self.library_selected = index;
            self.library_dirty = true;
        }
    }

    pub fn library_remove_item(&mut self) {
        if self.library.remove_item(self.library_selected).is_some() {
            self.library_dirty = true;
            if self.library_selected >= self.library.items.len() && self.library_selected > 0 {
                self.library_selected -= 1;
            }
        }
    }

    /// Insere um item da biblioteca na apresenta??o como slide(s).
    /// Para m?sicas/ora??es longas, divide por blocos em branco.
    pub fn insert_library_item_into_presentation(&mut self, index: usize) {
        let Some(item) = self.library.items.get(index).cloned() else {
            self.toast("Selecione um item da biblioteca.", true);
            return;
        };
        let blocks = split_content_blocks(&item.content);
        let blocks = if blocks.is_empty() {
            vec![String::new()]
        } else {
            blocks
        };

        // Se a apresenta??o tem s? um slide vazio (placeholder), substitui em vez de acumular.
        let replace_empty_placeholder = self.presentation.slides.len() == 1 && {
            let s = &self.presentation.slides[0];
            s.title.trim().is_empty()
                && s.body.trim().is_empty()
                && s.options.is_empty()
                && s.notes.trim().is_empty()
                && s.kind == crate::model::SlideKind::Normal
        };
        if replace_empty_placeholder {
            self.presentation.slides.clear();
        }

        let mut insert_at = if self.presentation.slides.is_empty() {
            0
        } else {
            (self.selected_slide + 1).min(self.presentation.slides.len())
        };
        let base_title = if item.title.trim().is_empty() {
            item.kind.label().to_string()
        } else {
            item.title.trim().to_string()
        };
        let section = if item.suggested_section.trim().is_empty() {
            self.presentation
                .slides
                .get(self.selected_slide)
                .map(|s| s.section.clone())
                .unwrap_or_default()
        } else {
            item.suggested_section.trim().to_string()
        };
        let total = blocks.len();
        let mut first_inserted: Option<usize> = None;
        for (i, block) in blocks.into_iter().enumerate() {
            let mut slide = Slide::new_normal(self.presentation.next_slide_id());
            // O título aparece só no primeiro slide do item, sem marcação de
            // quantidade (ex.: "(1/5)"); os blocos seguintes continuam a letra.
            slide.title = if i == 0 {
                base_title.clone()
            } else {
                String::new()
            };
            slide.body = block;
            slide.section = section.clone();
            let idx = self.presentation.insert_slide(insert_at, slide);
            if first_inserted.is_none() {
                first_inserted = Some(idx);
            }
            insert_at = idx + 1;
        }
        if let Some(idx) = first_inserted {
            self.selected_slide = idx;
        }
        self.preview_option = None;
        self.dirty = true;
        let noun = if total == 1 { "slide" } else { "slides" };
        self.toast(
            format!("\"{}\" inserido ({} {}).", base_title, total, noun),
            false,
        );
    }

    /// Resultados da busca na biblioteca: todos os itens que casam
    /// (sem limite fixo de 50 — a lista da Biblioteca mostra os 200+ arquivos).
    pub fn library_search_results(&self) -> Vec<usize> {
        self.library.search(&self.library_query)
    }

    pub fn library_search_results_for_kind(&self, kind: LibraryItemKind) -> Vec<usize> {
        self.library
            .search(&self.library_query)
            .into_iter()
            .filter(|&index| {
                self.library
                    .items
                    .get(index)
                    .is_some_and(|item| item.kind == kind)
            })
            .collect()
    }

    pub fn ensure_library_selection_for_kind(&mut self) {
        let indices = self.library_search_results_for_kind(self.library_kind);
        if indices.is_empty() {
            return;
        }
        if !indices.contains(&self.library_selected) {
            self.library_selected = indices[0];
        }
    }

    pub fn missa_files(&self) -> Vec<PathBuf> {
        let mut roots = vec![
            crate::library::default_library_base_dir().join("missas"),
            crate::library::default_app_data_dir().join("missas"),
        ];
        if let Some(path) = &self.file_path
            && let Some(parent) = path.parent()
        {
            roots.push(parent.join("missas"));
        }
        roots.sort();
        roots.dedup();

        fn collect(dir: &Path, out: &mut Vec<PathBuf>) {
            let Ok(entries) = std::fs::read_dir(dir) else {
                return;
            };
            for entry in entries.flatten() {
                let path = entry.path();
                if path.is_dir() {
                    collect(&path, out);
                } else if path
                    .extension()
                    .and_then(|ext| ext.to_str())
                    .is_some_and(|ext| ext.eq_ignore_ascii_case("json"))
                {
                    out.push(path);
                }
            }
        }

        let mut files = Vec::new();
        for root in roots {
            collect(&root, &mut files);
        }
        files.sort_by(|a, b| {
            let an = a.file_name().and_then(|n| n.to_str()).unwrap_or_default();
            let bn = b.file_name().and_then(|n| n.to_str()).unwrap_or_default();
            an.to_lowercase()
                .cmp(&bn.to_lowercase())
                .then_with(|| a.cmp(b))
        });
        files.dedup();
        files
    }

    /// Importa vários PPT/PPTX em lote e salva cada um como JSON de biblioteca.
    /// Abre um arquivo JSON ou importa um PowerPoint (.pptx/.ppt) arrastado e solto
    /// sobre a janela.
    fn handle_dropped_files(&mut self, ctx: &egui::Context) {
        let dropped: Vec<PathBuf> = ctx.input(|input| {
            input
                .raw
                .dropped_files
                .iter()
                .map(|file| file.path().to_path_buf())
                .collect()
        });
        if let Some(path) = dropped.into_iter().find(|path| {
            path.extension()
                .and_then(|ext| ext.to_str())
                .is_some_and(|ext| ext.eq_ignore_ascii_case("json"))
        }) {
            self.request_open_path(path);
            return;
        }
        let ppt = ctx.input(|input| {
            input
                .raw
                .dropped_files
                .iter()
                .map(|file| file.path().to_path_buf())
                .find(|path| crate::import::is_importable_path(path))
        });
        if let Some(path) = ppt {
            self.request_import_path(path);
        }
    }

    fn show_toast(&mut self, ctx: &egui::Context) {
        let Some(toast) = &self.toast else {
            return;
        };
        let elapsed = toast.created_at.elapsed();
        if elapsed >= TOAST_DURATION {
            self.toast = None;
            return;
        }
        let remaining = TOAST_DURATION - elapsed;
        let (text, fill) = if toast.error {
            (
                toast.text.clone(),
                egui::Color32::from_rgb(0x8B, 0x1E, 0x1E),
            )
        } else {
            (
                toast.text.clone(),
                egui::Color32::from_rgb(0x14, 0x53, 0x2D),
            )
        };

        egui::Area::new(egui::Id::unique("slides-toast"))
            .anchor(egui::Align2::CENTER_BOTTOM, [0.0, -16.0])
            .interactable(false)
            .show(ctx, |ui| {
                egui::Frame::new()
                    .fill(fill)
                    .corner_radius(8.0)
                    .inner_margin(egui::Margin::symmetric(16, 9))
                    .show(ui, |ui| {
                        ui.colored_label(egui::Color32::WHITE, text);
                    });
            });
        ctx.request_repaint_after(remaining);
    }
}

impl eframe::App for CatholicLyricsApp {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        let ctx = ui.ctx().clone();
        self.handle_dropped_files(&ctx);
        match self.mode {
            Mode::Editor => crate::editor::show_editor(self, ui),
            Mode::Presenter => crate::presenter::show_presenter(self, ui),
            Mode::Avisos | Mode::ImagemRelogio => crate::avisos::show_stage(self, ui),
            Mode::Sorteio | Mode::Bingo => crate::sorteio::show_operator(self, ui),
        }
        self.show_toast(&ctx);
    }

    fn output_hook(&mut self, ctx: &egui::Context, output: &mut egui::FullOutput) {
        if let Some(webview) = &mut self.avisos_webview {
            webview.place(ctx, &output.platform_output.embedded_views);
        }
    }
}

/// Aplica o visual escuro e espaçamentos padrão do Catholic Lyrics.
pub fn configure_style(ctx: &egui::Context) {
    let theme = egui::Theme::Dark;
    ctx.set_theme(egui::ThemePreference::Dark);

    let mut visuals = egui::Visuals::dark();
    visuals.panel_fill = egui::Color32::from_rgb(0x16, 0x18, 0x1F);
    visuals.window_fill = egui::Color32::from_rgb(0x1B, 0x1E, 0x27);
    visuals.extreme_bg_color = egui::Color32::from_rgb(0x0E, 0x10, 0x15);
    visuals.window_stroke = egui::Stroke::new(1.0, egui::Color32::from_rgb(0x33, 0x38, 0x45));
    ctx.set_visuals_of(theme, visuals);

    let mut style = (*ctx.style_of(theme)).clone();
    style.spacing.item_spacing = egui::vec2(8.0, 6.0);
    style.spacing.button_padding = egui::vec2(10.0, 5.0);
    ctx.set_style_of(theme, style);

    install_slide_fonts(ctx);
}

/// Registra as famílias serifadas usadas no tema Missal (estilo PowerPoint),
/// a partir de fontes do sistema. Se não encontrar, cai na fonte padrão.
fn install_slide_fonts(ctx: &egui::Context) {
    use std::sync::Arc;

    use egui::{FontData, FontDefinitions, FontFamily};

    use crate::render::{FONT_SERIF, FONT_SERIF_BOLD, FONT_SERIF_BOLD_ITALIC, FONT_SERIF_ITALIC};

    let mut fonts = FontDefinitions::default();
    let fallback = fonts
        .families
        .get(&FontFamily::Proportional)
        .cloned()
        .unwrap_or_default();

    let load = |candidates: &[&str]| -> Option<Vec<u8>> {
        candidates.iter().find_map(|path| std::fs::read(path).ok())
    };

    let serif_bytes = load(&[
        r"C:\Windows\Fonts\times.ttf",
        r"C:\Windows\Fonts\georgia.ttf",
        "/usr/share/fonts/truetype/liberation/LiberationSerif-Regular.ttf",
        "/usr/share/fonts/truetype/dejavu/DejaVuSerif.ttf",
    ]);
    let bold_bytes = load(&[
        r"C:\Windows\Fonts\timesbd.ttf",
        r"C:\Windows\Fonts\georgiab.ttf",
        "/usr/share/fonts/truetype/liberation/LiberationSerif-Bold.ttf",
        "/usr/share/fonts/truetype/dejavu/DejaVuSerif-Bold.ttf",
    ]);
    let italic_bytes = load(&[
        r"C:\Windows\Fonts\timesi.ttf",
        r"C:\Windows\Fonts\georgiai.ttf",
        "/usr/share/fonts/truetype/liberation/LiberationSerif-Italic.ttf",
        "/usr/share/fonts/truetype/dejavu/DejaVuSerif-Italic.ttf",
    ]);
    let bold_italic_bytes = load(&[
        r"C:\Windows\Fonts\timesbi.ttf",
        r"C:\Windows\Fonts\georgiaz.ttf",
        "/usr/share/fonts/truetype/liberation/LiberationSerif-BoldItalic.ttf",
        "/usr/share/fonts/truetype/dejavu/DejaVuSerif-BoldItalic.ttf",
    ]);

    fn add_family(
        fonts: &mut FontDefinitions,
        name: &str,
        bytes: Option<Vec<u8>>,
        fallback_chain: Vec<String>,
    ) -> Vec<String> {
        let chain = if let Some(bytes) = bytes {
            let key = format!("slides-font-{name}");
            fonts
                .font_data
                .insert(key.clone(), Arc::new(FontData::from_owned(bytes)));
            let mut chain = vec![key];
            chain.extend(fallback_chain);
            chain
        } else {
            fallback_chain
        };
        fonts
            .families
            .insert(FontFamily::Name(name.into()), chain.clone());
        chain
    }

    // A família base usa a serifa (se encontrada) + fallback proporcional.
    let base_chain = add_family(&mut fonts, FONT_SERIF, serif_bytes, fallback);
    add_family(&mut fonts, FONT_SERIF_BOLD, bold_bytes, base_chain.clone());
    add_family(
        &mut fonts,
        FONT_SERIF_ITALIC,
        italic_bytes,
        base_chain.clone(),
    );
    add_family(
        &mut fonts,
        FONT_SERIF_BOLD_ITALIC,
        bold_italic_bytes,
        base_chain,
    );

    ctx.set_fonts(fonts);
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::SlideKind;

    /// Cria um estado de aplicação sem GUI para testar as ações de alto nível.
    fn app_fixture() -> CatholicLyricsApp {
        CatholicLyricsApp {
            presentation: Presentation::demo(),
            file_path: None,
            dirty: false,
            mode: Mode::Editor,
            selected_slide: 0,
            selected_slides: BTreeSet::new(),
            selection_anchor: 0,
            library_export: None,
            preview_option: None,
            presenter: PresenterState::start(&Presentation::default(), 0),
            pending_issues: None,
            show_help: false,
            toast: None,
            pending_action: None,
            structure: StructurePreset::Padrao,
            library: Library::new_empty(),
            library_path: None,
            library_dirty: false,
            library_selected: 0,
            library_query: String::new(),
            library_kind: LibraryItemKind::Musica,
            show_library: false,
            editor_tab: EditorTab::default(),
            presentation_history: Vec::new(),
            avisos: crate::avisos::AvisosDeck::default(),
            avisos_path: PathBuf::from("avisos-test.json"),
            avisos_selected: None,
            youtube_input: String::new(),
            avisos_player: crate::avisos::AvisosPlayer::default(),
            avisos_webview: None,
            avisos_embedded_views: None,
            avisos_webview_error: None,
            avisos_webview_item: None,
            avisos_stage_configured: false,
            modulos: crate::sorteio::ModulosConfig::default(),
            modulos_path: PathBuf::from("modulos-test.json"),
            sorteio_draw: None,
            bingo_draw: None,
            bingo_auto: true,
            bingo_manual_input: String::new(),
            module_control_error: None,
            module_stage_open: false,
            module_history_page: 0,
        }
    }

    #[test]
    fn move_slide_to_reorders_and_selects() {
        let mut app = app_fixture();
        let titles: Vec<String> = app
            .presentation
            .slides
            .iter()
            .map(|s| s.title.clone())
            .collect();
        assert!(app.move_slide_to(0, 3));
        assert_eq!(app.selected_slide, 3);
        assert_eq!(app.presentation.slides[3].title, titles[0]);
        assert_eq!(app.presentation.slides[0].title, titles[1]);
        assert!(app.dirty);
        // posições inválidas ou iguais não mudam nada
        assert!(!app.move_slide_to(2, 2));
        assert!(!app.move_slide_to(999, 0));
    }

    #[test]
    fn powerpoint_import_paths_use_library_year_month_and_source_name() {
        let base = std::env::temp_dir().join(format!("slides-ppt-paths-{}", std::process::id()));
        let source = Path::new("Missa de Domingo.pptx");

        let (json, images) = powerpoint_import_paths(&base, source, 2026, 12);

        let month_dir = base.join("missas").join("2026").join("12");
        assert_eq!(json, month_dir.join("missa-de-domingo.json"));
        assert_eq!(images, month_dir.join("missa-de-domingo_slides"));
    }

    #[test]
    fn powerpoint_import_paths_choose_new_name_instead_of_overwriting() {
        let base =
            std::env::temp_dir().join(format!("slides-ppt-collision-{}", std::process::id()));
        let month_dir = base.join("missas").join("2026").join("12");
        std::fs::create_dir_all(&month_dir).unwrap();
        std::fs::write(month_dir.join("missa.json"), "preservar").unwrap();
        let source = Path::new("Missa.ppt");

        let (json, images) = powerpoint_import_paths(&base, source, 2026, 12);

        assert_eq!(json, month_dir.join("missa-2.json"));
        assert_eq!(images, month_dir.join("missa-2_slides"));
        assert_eq!(
            std::fs::read_to_string(month_dir.join("missa.json")).unwrap(),
            "preservar"
        );
        let _ = std::fs::remove_dir_all(&base);
    }

    #[test]
    fn open_path_dispatches_powerpoint_to_image_import() {
        let mut app = app_fixture();
        let missing = std::env::temp_dir()
            .join("nao-existe-slides-teste")
            .join("missa.pptx");
        app.open_path(&missing);
        let toast = app.toast.expect("deveria mostrar erro ao abrir");
        assert!(toast.error);
        // Erro vem da leitura do arquivo na importação de imagens, não do parser JSON.
        assert!(
            toast.text.contains("Não foi possível abrir")
                && !toast.text.contains("não é uma apresentação válida"),
            "toast inesperado: {}",
            toast.text
        );
    }

    #[test]
    fn images_dir_for_source_uses_library_month_folder() {
        let source = Path::new("Missa de Domingo.pptx");
        let images = CatholicLyricsApp::images_dir_for_source(source);
        assert_eq!(
            images.file_name().and_then(|name| name.to_str()),
            Some("missa-de-domingo_slides")
        );
        let year_dir = images.parent().and_then(Path::parent).unwrap();
        let missas_dir = year_dir.parent().unwrap();
        assert_eq!(
            missas_dir.file_name().and_then(|name| name.to_str()),
            Some("missas")
        );
        assert_eq!(year_dir.file_name().unwrap().to_string_lossy().len(), 4);
        assert_eq!(
            images
                .parent()
                .and_then(Path::file_name)
                .unwrap()
                .to_string_lossy()
                .len(),
            2
        );
    }

    #[test]
    fn record_history_dedups_by_title_and_caps_at_five() {
        let mut app = app_fixture();
        app.record_history();
        app.record_history();
        assert_eq!(app.presentation_history.len(), 1);
        assert!(!app.presentation_history[0].presented_at.is_empty());
        for i in 0..7 {
            app.presentation.title = format!("Missa {i}");
            app.record_history();
        }
        assert_eq!(app.presentation_history.len(), 5);
        assert_eq!(app.presentation_history[0].title, "Missa 6");
    }

    #[test]
    fn apply_structure_reclassifies_slides_and_shows_toast() {
        let dir = std::env::temp_dir().join("slides-tests");
        let path = dir.join(format!("app_structure_{}.pptx", std::process::id()));
        use crate::import::test_support::{TestSlide, build_pptx, sp_with_lines};
        std::fs::write(
            &path,
            build_pptx(&[
                TestSlide::new("CANTO DE ABERTURA", &[sp_with_lines(&["Cantemos"])]),
                TestSlide::new("SALMO 23", &[sp_with_lines(&["O Senhor é meu pastor"])]),
                TestSlide::new("ORAÇÃO EUCARÍSTICA", &[]),
                TestSlide::new("BÊNÇÃO FINAL", &[]),
            ]),
        )
        .unwrap();

        let mut app = app_fixture();
        app.import_path(&path);
        assert_eq!(app.structure, StructurePreset::Padrao);

        // Troca para a estrutura completa e aplica.
        app.structure = StructurePreset::Completo;
        app.apply_structure();
        let sections: Vec<&str> = app
            .presentation
            .slides
            .iter()
            .map(|slide| slide.section.as_str())
            .collect();
        assert_eq!(
            sections,
            vec![
                crate::model::SECTION_INICIAIS,
                crate::model::SECTION_PALAVRA,
                crate::model::SECTION_EUCARISTICA,
                crate::model::SECTION_FINAIS,
            ]
        );
        assert!(app.dirty);
        let toast = app.toast.as_ref().unwrap();
        assert!(!toast.error);
        assert!(toast.text.contains("Estrutura aplicada"));
        assert!(toast.text.contains("Liturgia da Palavra (1)"));

        // Alternativo: tudo no meio vira Liturgia da Palavra.
        app.structure = StructurePreset::Alternativo;
        app.apply_structure();
        let sections: Vec<&str> = app
            .presentation
            .slides
            .iter()
            .map(|slide| slide.section.as_str())
            .collect();
        assert_eq!(
            sections,
            vec![
                crate::model::SECTION_INICIAIS,
                crate::model::SECTION_PALAVRA,
                crate::model::SECTION_PALAVRA,
                crate::model::SECTION_FINAIS,
            ]
        );

        let _ = std::fs::remove_file(&path);
    }

    #[test]
    fn apply_structure_without_slides_shows_error() {
        let mut app = app_fixture();
        app.presentation.slides.clear();
        app.apply_structure();
        assert!(app.toast.as_ref().is_some_and(|t| t.error));
    }

    #[test]
    fn request_new_with_structure_creates_skeleton() {
        let mut app = app_fixture();
        app.request_new_with_structure(StructurePreset::Padrao);
        assert_eq!(app.presentation.slides.len(), 3);
        assert_eq!(app.structure, StructurePreset::Padrao);
        assert_eq!(
            app.presentation.slides[1].section,
            crate::model::SECTION_EUCARISTICA
        );
        assert!(!app.dirty);

        app.dirty = true;
        app.request_new_with_structure(StructurePreset::Alternativo);
        assert_eq!(
            app.pending_action,
            Some(PendingAction::NewWithStructure(
                StructurePreset::Alternativo
            ))
        );
        app.resolve_pending_action(false);
        assert_eq!(app.structure, StructurePreset::Alternativo);
        assert_eq!(
            app.presentation.slides[1].section,
            crate::model::SECTION_PALAVRA
        );
        assert_eq!(app.presentation.slides.len(), 3);
    }

    #[test]
    fn request_new_with_unsaved_changes_asks_before_discarding() {
        let mut app = app_fixture();
        app.dirty = true;
        app.presentation.title = "Original".into();
        app.request_new();
        assert_eq!(app.pending_action, Some(PendingAction::New));
        // Nada foi alterado ainda.
        assert_eq!(app.presentation.title, "Original");

        app.cancel_pending_action();
        assert_eq!(app.pending_action, None);
        assert_eq!(app.presentation.title, "Original");

        app.pending_action = Some(PendingAction::New);
        app.resolve_pending_action(false);
        assert_eq!(app.presentation.title, "");
        assert_eq!(app.presentation.slides.len(), 1);
        assert!(!app.dirty);
    }

    #[test]
    fn request_new_when_clean_does_not_ask() {
        let mut app = app_fixture();
        app.request_new();
        assert_eq!(app.pending_action, None);
        assert_eq!(app.presentation.slides.len(), 1);
        assert_eq!(app.presentation.title, "");
    }

    #[test]
    fn resolve_pending_action_can_save_first() {
        let dir = std::env::temp_dir().join("slides-tests");
        let path = dir.join(format!("pending_save_{}.json", std::process::id()));
        let mut app = app_fixture();
        app.file_path = Some(path.clone());
        app.dirty = true;
        app.presentation.title = "Guardar antes".into();
        app.pending_action = Some(PendingAction::New);

        app.resolve_pending_action(true);

        // O arquivo salvo contém o título antigo; a apresentação atual é a nova.
        let saved = storage::load_presentation(&path).unwrap();
        assert_eq!(saved.title, "Guardar antes");
        assert_eq!(app.presentation.title, "");
        assert_eq!(app.pending_action, None);
        let _ = std::fs::remove_file(&path);
    }

    #[test]
    fn request_open_path_opens_file_when_clean() {
        let dir = std::env::temp_dir().join("slides-tests");
        let path = dir.join(format!("open_path_{}.json", std::process::id()));
        let mut p = Presentation::demo();
        p.title = "Aberta pelo caminho".into();
        storage::save_presentation(&path, &p).unwrap();

        let mut app = app_fixture();
        app.request_open_path(path.clone());
        assert_eq!(app.presentation.title, "Aberta pelo caminho");
        assert_eq!(app.file_path.as_deref(), Some(path.as_path()));
        assert!(!app.dirty);

        // Com alterações não salvas, a abertura fica pendente.
        app.dirty = true;
        app.pending_action = None;
        app.request_open_path(path.clone());
        assert_eq!(
            app.pending_action,
            Some(PendingAction::OpenPath(path.clone()))
        );
        let _ = std::fs::remove_file(&path);
    }

    #[test]
    fn import_path_replaces_presentation_and_marks_dirty() {
        use crate::import::test_support::{TestSlide, build_pptx, sp_with_lines};

        let dir = std::env::temp_dir().join("slides-tests");
        let path = dir.join(format!("app_import_{}.pptx", std::process::id()));
        let bytes = build_pptx(&[
            TestSlide::new(
                "Primeiro slide importado",
                &[sp_with_lines(&["Linha A", "Linha B"])],
            ),
            TestSlide::without_title(&[]),
            TestSlide::new("Terceiro", &[]).with_notes("Nota importante"),
        ]);
        std::fs::write(&path, bytes).unwrap();

        let mut app = app_fixture();
        app.selected_slide = 4;
        app.request_import_path(path.clone());

        assert_eq!(app.presentation.slides.len(), 2);
        assert_eq!(app.presentation.slides[0].title, "Primeiro slide importado");
        assert_eq!(app.presentation.slides[0].body, "Linha A\nLinha B");
        assert_eq!(app.presentation.slides[1].notes, "Nota importante");
        assert_eq!(app.presentation.title, "Primeiro slide importado");
        assert_eq!(app.selected_slide, 0);
        assert!(app.file_path.is_none());
        assert!(app.dirty);
        assert_eq!(app.mode, Mode::Editor);
        let toast = app.toast.as_ref().unwrap();
        assert!(!toast.error);
        assert!(toast.text.contains("PowerPoint importado"));
        assert!(toast.text.contains("2 slide(s)"));
        assert!(toast.text.contains("1 sem texto ignorado(s)"));

        let _ = std::fs::remove_file(&path);
    }

    #[test]
    fn request_import_with_unsaved_changes_asks_first() {
        use crate::import::test_support::{TestSlide, build_pptx, sp_with_lines};

        let dir = std::env::temp_dir().join("slides-tests");
        let path = dir.join(format!("app_import_pending_{}.pptx", std::process::id()));
        std::fs::write(
            &path,
            build_pptx(&[TestSlide::new("Importada", &[sp_with_lines(&["x"])])]),
        )
        .unwrap();

        let mut app = app_fixture();
        app.dirty = true;
        app.presentation.title = "Original não salva".into();

        app.request_import_path(path.clone());
        assert_eq!(
            app.pending_action,
            Some(PendingAction::ImportPath(path.clone()))
        );
        assert_eq!(app.presentation.title, "Original não salva");

        app.resolve_pending_action(false);
        assert_eq!(app.presentation.title, "Importada");
        assert!(app.dirty);

        // Arquivo inválido gera toast de erro e mantém a apresentação atual.
        let invalid = dir.join(format!("app_import_invalid_{}.pptx", std::process::id()));
        std::fs::write(&invalid, b"nao e pptx").unwrap();
        app.import_path(&invalid);
        assert!(app.toast.as_ref().is_some_and(|t| t.error));
        assert_eq!(app.presentation.title, "Importada");

        let _ = std::fs::remove_file(&path);
        let _ = std::fs::remove_file(&invalid);
    }

    #[test]
    fn request_present_enters_directly_when_valid() {
        let mut app = app_fixture();
        app.selected_slide = 2;
        app.request_present();
        assert_eq!(app.mode, Mode::Presenter);
        assert_eq!(app.presenter.active_index, 2);
        assert!(app.pending_issues.is_none());
    }

    #[test]
    fn request_present_asks_confirmation_when_there_are_issues() {
        let mut app = app_fixture();
        app.presentation.slides.push(Slide::new_normal(99));
        app.request_present();
        assert_eq!(app.mode, Mode::Editor);
        assert!(app.pending_issues.is_some());
        let issues = app.pending_issues.take().unwrap();
        assert_eq!(issues.len(), 1);
        assert_eq!(issues[0].slide, Some(6));
    }

    #[test]
    fn request_present_without_slides_shows_error_toast() {
        let mut app = app_fixture();
        app.presentation.slides.clear();
        app.request_present();
        assert_eq!(app.mode, Mode::Editor);
        assert!(app.toast.as_ref().is_some_and(|t| t.error));
    }

    #[test]
    fn exit_presenter_returns_to_active_slide() {
        let mut app = app_fixture();
        app.selected_slide = 1;
        app.request_present();
        app.presenter.next(&app.presentation);
        app.presenter.next(&app.presentation);
        assert_eq!(app.presenter.active_index, 3);
        app.exit_presenter();
        assert_eq!(app.mode, Mode::Editor);
        assert_eq!(app.selected_slide, 3);
        assert!(!app.presenter.stage_open);
    }

    #[test]
    fn avisos_requires_items_and_starts_with_first_item() {
        let mut app = app_fixture();

        app.start_avisos();
        assert_eq!(app.mode, Mode::Editor);
        assert!(app.toast.as_ref().is_some_and(|toast| toast.error));

        app.avisos.items = vec![
            crate::avisos::AvisoItem::text("Primeiro", "Texto 1"),
            crate::avisos::AvisoItem::text("Segundo", "Texto 2"),
        ];
        app.start_avisos();

        assert_eq!(app.mode, Mode::Avisos);
        assert_eq!(app.avisos_player.index(), 0);
    }

    #[test]
    fn image_clock_requires_existing_image_and_exit_returns_to_editor() {
        let mut app = app_fixture();
        app.start_image_clock();
        assert_eq!(app.mode, Mode::Editor);
        assert_eq!(app.editor_tab, EditorTab::Avisos);

        let path =
            std::env::temp_dir().join(format!("slides-clock-image-{}.png", std::process::id()));
        std::fs::write(&path, b"placeholder image").unwrap();
        app.avisos.clock_image_path = Some(path.display().to_string());

        app.start_image_clock();
        assert_eq!(app.mode, Mode::ImagemRelogio);
        app.exit_avisos();
        assert_eq!(app.mode, Mode::Editor);
        let _ = std::fs::remove_file(path);
    }

    #[test]
    fn bingo_can_draw_randomly_or_register_unique_manual_calls() {
        let mut app = app_fixture();
        app.start_bingo(true);
        assert_eq!(app.mode, Mode::Bingo);
        assert_eq!(app.editor_tab, EditorTab::Bingo);
        assert!(app.module_stage_open);
        let system_number = app.draw_next_bingo_number().unwrap();
        assert!((1..=90).contains(&system_number));

        app.start_bingo(false);
        app.bingo_manual_input = "37".into();
        assert_eq!(app.draw_manual_bingo_number(), Ok(37));
        app.bingo_manual_input = "37".into();
        assert!(app.draw_manual_bingo_number().is_err());
        assert_eq!(app.bingo_draw.as_ref().unwrap().drawn(), &[37]);

        app.exit_number_module();
        assert_eq!(app.mode, Mode::Editor);
        assert!(!app.module_stage_open);
    }

    #[test]
    fn sorteio_uses_configured_amount_and_stops_when_complete() {
        let mut app = app_fixture();
        app.modulos.sorteio.minimo = 10;
        app.modulos.sorteio.maximo = 12;
        app.modulos.sorteio.quantidade = 2;
        app.start_sorteio();
        assert_eq!(app.editor_tab, EditorTab::Sorteio);
        assert!(app.module_stage_open);

        let first = app.draw_next_sorteio_number().unwrap();
        let second = app.draw_next_sorteio_number().unwrap();
        assert!((10..=12).contains(&first));
        assert!((10..=12).contains(&second));
        assert_ne!(first, second);
        assert!(app.draw_next_sorteio_number().is_none());
    }

    #[test]
    fn number_history_moves_to_the_latest_page_as_calls_are_added() {
        let mut app = app_fixture();
        app.modulos.sorteio.maximo = 100;
        app.modulos.sorteio.quantidade = 100;
        app.start_sorteio();

        for _ in 0..91 {
            app.draw_next_sorteio_number().unwrap();
        }

        assert_eq!(app.module_history_page, 1);
    }

    #[test]
    fn add_duplicate_remove_move_keep_selection_consistent() {
        let mut app = app_fixture();
        let initial = app.presentation.slides.len(); // 6
        app.selected_slide = 0;
        app.add_slide();
        assert_eq!(app.presentation.slides.len(), initial + 1);
        assert_eq!(app.selected_slide, 1);
        assert!(app.dirty);
        assert_eq!(app.presentation.slides[1].kind, SlideKind::Normal);

        app.selected_slide = 0;
        app.duplicate_slide();
        assert_eq!(app.presentation.slides.len(), initial + 2);
        assert_eq!(app.selected_slide, 1);
        assert_eq!(
            app.presentation.slides[0].title,
            app.presentation.slides[1].title
        );

        app.move_slide(1);
        assert_eq!(app.selected_slide, 2);

        app.remove_slide();
        assert_eq!(app.presentation.slides.len(), initial + 1);
        assert_eq!(app.selected_slide, 2);

        // Remover até esvaziar não deve causar pânico.
        while !app.presentation.slides.is_empty() {
            app.selected_slide = 0;
            app.remove_slide();
        }
        assert_eq!(app.selected_slide, 0);
        app.remove_slide();
        app.duplicate_slide();
        app.move_slide(-1);
        assert!(app.presentation.slides.is_empty());
    }

    #[test]
    fn action_new_resets_state() {
        let mut app = app_fixture();
        app.dirty = true;
        app.selected_slide = 4;
        app.action_new();
        assert_eq!(app.mode, Mode::Editor);
        assert!(!app.dirty);
        assert_eq!(app.selected_slide, 0);
        assert_eq!(app.presentation.slides.len(), 1);
        assert!(app.file_path.is_none());
    }

    #[test]
    fn save_and_open_roundtrip_via_paths() {
        let dir = std::env::temp_dir().join("slides-tests");
        let path = dir.join(format!("app_roundtrip_{}.json", std::process::id()));
        let mut app = app_fixture();
        app.presentation.title = "Minha Apresentação".into();
        assert!(app.save_to(&path));
        assert!(!app.dirty);
        assert_eq!(app.file_path.as_deref(), Some(path.as_path()));

        let mut other = app_fixture();
        other.presentation = Presentation::default();
        other.open_path(&path);
        assert_eq!(other.presentation.title, "Minha Apresentação");
        assert_eq!(other.mode, Mode::Editor);
        assert_eq!(other.selected_slide, 0);

        // Arquivo inexistente gera toast de erro e mantém o estado.
        other.open_path(&dir.join("nao-existe.json"));
        assert!(other.toast.as_ref().is_some_and(|t| t.error));
        assert_eq!(other.presentation.title, "Minha Apresentação");

        let _ = std::fs::remove_file(&path);
    }

    #[test]
    fn default_names_are_slugified() {
        let mut app = app_fixture();
        app.presentation.title = "Missa do Dia 11".into();
        assert_eq!(app.default_json_name(), "missa-do-dia-11.json");
        assert_eq!(app.default_html_name(), "missa-do-dia-11.html");
    }

    #[test]
    fn file_label_shows_dirty_marker() {
        let mut app = app_fixture();
        assert_eq!(app.file_label(), "sem arquivo");
        app.dirty = true;
        assert!(app.file_label().contains("n?o salvas") || app.file_label().contains("altera"));
    }

    #[test]
    fn library_insert_splits_music_into_slides() {
        let mut app = app_fixture();
        app.presentation = crate::model::Presentation::new_empty();
        app.presentation.slides.clear();
        app.selected_slide = 0;
        app.library = Library::new_empty();
        let mut item = LibraryItem::new(1, LibraryItemKind::Musica);
        item.title = "Gloria a Deus Nas Alturas".into();
        item.suggested_section = crate::model::SECTION_INICIAIS.to_string();
        item.content = "Refr?o linha 1\nRefr?o linha 2\n\nEstrofe 1\nLinha 2\n\nRefr?o linha 1\nRefr?o linha 2".into();
        app.library.add_item(item);

        app.insert_library_item_into_presentation(0);

        assert_eq!(app.presentation.slides.len(), 3);
        assert_eq!(
            app.presentation.slides[0].title,
            "Gloria a Deus Nas Alturas"
        );
        // Só o primeiro slide leva o título; os demais continuam a letra.
        assert_eq!(app.presentation.slides[1].title, "");
        assert_eq!(app.presentation.slides[2].title, "");
        assert!(app.presentation.slides[0].body.contains("Refr?o linha 1"));
        assert!(app.presentation.slides[1].body.contains("Estrofe 1"));
        assert_eq!(
            app.presentation.slides[0].section,
            crate::model::SECTION_INICIAIS
        );
        assert!(app.dirty);
    }

    #[test]
    fn library_search_returns_matching_items() {
        let mut app = app_fixture();
        app.library = Library::new_empty();
        let mut m = LibraryItem::new(1, LibraryItemKind::Musica);
        m.title = "Gloria a Deus Nas Alturas".into();
        m.content = "gl?ria a Deus nas alturas".into();
        app.library.add_item(m);
        let mut o = LibraryItem::new(2, LibraryItemKind::Oracao);
        o.title = "Pai Nosso".into();
        o.content = "Pai nosso que estais no c?u".into();
        app.library.add_item(o);

        app.library_query = "gloria".into();
        let results = app.library_search_results();
        assert_eq!(results, vec![0]);

        app.library_query = "pai".into();
        let results = app.library_search_results();
        assert_eq!(results, vec![1]);
    }

    #[test]
    fn library_search_results_lists_more_than_50_items() {
        let mut app = app_fixture();
        for i in 0..200 {
            let mut item = LibraryItem::new(i as u64 + 1, LibraryItemKind::Musica);
            item.title = format!("Música {i:03}");
            item.content = "letra".into();
            app.library.items.push(item);
        }
        assert_eq!(app.library_search_results().len(), 200);
        app.library_query = "musica".into();
        assert_eq!(app.library_search_results().len(), 200);
        app.library_query = "999".into();
        assert!(app.library_search_results().is_empty());
    }
}
