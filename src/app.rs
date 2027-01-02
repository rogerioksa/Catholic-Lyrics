//! Estado da aplicação e ações de alto nível (arquivos, navegação de modo, etc.).

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};
#[cfg(not(windows))]
use std::time::{SystemTime, UNIX_EPOCH};

use crate::library::{
    Library, LibraryItem, LibraryKind, LibraryKindsConfig, load_library, save_library,
    split_content_blocks,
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

/// Escopo da pré-visualização na aba Biblioteca.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum LibraryPreviewScope {
    /// Mostra a grade com todos os blocos do item.
    #[default]
    All,
    /// Mostra apenas o bloco destacado na grade.
    Current,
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
            EditorTab::Montagem => "Montagens",
            EditorTab::Biblioteca => "Bibliotecas",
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

/// Ação de palco/ferramenta que pode exigir confirmação quando já há uma
/// exibição ativa.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum StageAction {
    Avisos,
    Espera,
    Sorteio,
    BingoAuto,
    BingoManual,
}

impl StageAction {
    pub fn label(self) -> &'static str {
        match self {
            StageAction::Avisos => "Avisos (projetar)",
            StageAction::Espera => "Espera: imagem + relógio",
            StageAction::Sorteio => "Sorteio",
            StageAction::BingoAuto => "Bingo (chamadas automáticas)",
            StageAction::BingoManual => "Bingo (chamadas manuais)",
        }
    }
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
    pub kind: LibraryKind,
    pub indices: Vec<usize>,
}

/// Letra baixada de um link, aguardando confirmação antes de aplicar no item.
pub struct PendingLyricsImport {
    pub fetched: crate::lyrics_import::FetchedLyrics,
    /// Índice do item da biblioteca que será atualizado.
    pub item_index: usize,
    /// Aviso de duplicidade já existente (link, título ou conteúdo), se houver.
    pub duplicate: Option<String>,
}

/// Registro da última abertura do apresentador em processo separado
/// (snapshot gravado e argumentos passados ao filho).
#[derive(Clone, Debug)]
pub struct PresenterLaunchInfo {
    /// Arquivo JSON temporário com a apresentação do apresentador.
    pub snapshot: PathBuf,
    /// Se foi uma apresentação imediata (emergência, prioridade de exibição).
    pub immediate: bool,
    /// Argumentos usados na linha de comando do processo filho.
    pub args: Vec<String>,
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
    /// Busca de letra por link em andamento (resultado chega por este canal).
    pub lyrics_fetch_rx:
        Option<std::sync::mpsc::Receiver<Result<crate::lyrics_import::FetchedLyrics, String>>>,
    /// Se há uma busca de letra por link em andamento.
    pub lyrics_fetching: bool,
    /// Verificação de atualização em andamento (resultado chega por este canal).
    pub update_check_rx:
        Option<std::sync::mpsc::Receiver<Result<Option<crate::updater::UpdateInfo>, String>>>,
    /// Download da atualização em andamento (resultado: caminho + é instalador).
    pub update_download_rx: Option<std::sync::mpsc::Receiver<Result<(PathBuf, bool), String>>>,
    /// Nova versão encontrada no GitHub, aguardando ação do usuário.
    pub available_update: Option<crate::updater::UpdateInfo>,
    /// Letra baixada aguardando confirmação do usuário.
    pub pending_lyrics: Option<PendingLyricsImport>,
    /// Papel desta instância (editor ou apresentador isolado).
    pub app_role: crate::instances::AppRole,
    /// Marcador de instância aberta em `instancias/` (removido ao fechar).
    pub instance_role_file: Option<PathBuf>,
    /// Se este processo é um apresentador isolado: ao sair do modo
    /// apresentador (Esc), o processo é fechado em vez de mostrar o editor.
    pub presenter_isolated: bool,
    /// Se o palco deve ficar sempre no topo (apresentação imediata).
    pub presenter_priority: bool,
    /// Se o foco do palco prioritário já foi pedido uma vez.
    pub presenter_stage_focused: bool,
    /// Última abertura do apresentador em processo separado.
    pub last_presenter_launch: Option<PresenterLaunchInfo>,
    /// Se este processo é só a exibição de avisos/espera (processo separado):
    /// ao encerrar a exibição (Esc), o processo é fechado.
    pub avisos_isolated: bool,
    /// Última abertura de avisos/espera em processo separado (snapshot/args).
    pub last_waiting_launch: Option<PresenterLaunchInfo>,
    /// Se os botões minimizar/maximizar/fechar da janela já foram removidos
    /// (durante o modo apresentador, substituídos pelo botão “Fechar janela”).
    pub presenter_titlebar_locked: bool,
    /// Estilo original da janela (Win32 GWL_STYLE) antes de remover os botões.
    pub presenter_titlebar_original_style: Option<isize>,
    /// Quantidade de telas do Catholic Lyrics abertas em paralelo (janelas do
    /// mesmo executável, incluindo esta).
    pub parallel_screens: usize,
    /// Momento da última verificação da quantidade de telas em paralelo.
    pub parallel_screens_checked: Option<Instant>,
    /// Se o aviso de telas em paralelo já foi exibido para a contagem atual.
    pub parallel_screens_warned: bool,
    /// Slide atual da apresentação de espera (Imagem + Relógio).
    pub clock_slide_index: usize,
    /// Momento da última troca de slide da apresentação de espera.
    pub clock_last_advance: Option<Instant>,
    /// Item alvo da busca de letra em andamento.
    pub lyrics_fetch_target: usize,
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
    /// Ação de palco aguardando confirmação para trocar uma exibição ativa.
    pub pending_stage_action: Option<StageAction>,
    /// Backup ZIP selecionado, aguardando confirmação para restauração.
    pub pending_backup_restore: Option<PathBuf>,
    /// Mensagem de tarefa pesada em andamento (anti-travamento).
    pub busy_message: Option<String>,
    /// Cache da lista de missas (evita varredura recursiva a cada frame).
    pub missas_cache: Option<(Vec<PathBuf>, std::time::Instant, Vec<PathBuf>)>,
    /// Cache dos slides de prévia da Montagem (item, hash do conteúdo, slides).
    pub preview_cache: Option<(usize, u64, Vec<crate::model::Slide>)>,
    /// Resultado assíncrono de backup.
    backup_job: Option<std::sync::mpsc::Receiver<Result<String, String>>>,
    /// Resultado assíncrono de restauração.
    restore_job: Option<std::sync::mpsc::Receiver<Result<crate::storage::RestoreReport, String>>>,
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
    /// Bloco (slide) selecionado na grade de pré-visualização do item.
    pub library_selected_block: Option<usize>,
    /// Escopo da pré-visualização na Biblioteca (todos os slides ou só o atual).
    pub library_preview_scope: LibraryPreviewScope,
    /// Busca na biblioteca.
    pub library_query: String,
    /// Categoria ativa na aba Biblioteca.
    pub library_kind: LibraryKind,
    /// Tipos disponíveis na biblioteca (Músicas, Orações, Preces + personalizados
    /// adicionados em Configurações).
    pub library_kinds: Vec<LibraryKind>,
    /// Caminho do arquivo de tipos personalizados (`biblioteca/tipos.json`).
    pub library_kinds_path: PathBuf,
    /// Texto digitado no campo “Novo tipo” de Configurações.
    pub new_library_kind_input: String,
    /// Último erro ao adicionar/remover tipo da biblioteca.
    pub library_kind_error: Option<String>,
    /// Grupo/filtro litúrgico ou favoritos ativo na Biblioteca.
    pub library_group: crate::library::LibraryGroup,
    /// Plano temporário de blocos ajustados antes da inserção na Montagem.
    pub insert_plan: Option<crate::library::InsertBlockPlan>,
    /// Se o painel de ajuste de blocos está aberto na Montagem.
    pub insert_blocks_open: bool,
    /// Se a janela da biblioteca est? vis?vel.
    pub show_library: bool,
    /// Aba ativa no editor.
    pub editor_tab: EditorTab,
    /// Histórico das últimas apresentações projetadas (máx. 5).
    pub presentation_history: Vec<PresentationHistoryEntry>,
    /// Registro de itens da biblioteca já projetados (para relatório de uso).
    pub usage_events: Vec<crate::usage::UsageEvent>,
    /// Lista persistida de avisos e imagem estática do relógio.
    pub avisos: crate::avisos::AvisosDeck,
    pub avisos_path: PathBuf,
    pub avisos_selected: Option<usize>,
    pub avisos_player: crate::avisos::AvisosPlayer,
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
    ///
    /// `presenter_isolated` indica um processo de apresentador aberto pelo
    /// editor (fecha ao sair do modo apresentador); `presenter_priority`
    /// mantém o palco sempre no topo (apresentação imediata); `start_slide`
    /// é o slide inicial ao entrar já apresentando.
    #[allow(clippy::too_many_arguments)]
    pub fn new(
        cc: &eframe::CreationContext<'_>,
        presentation: Presentation,
        file_path: Option<PathBuf>,
        start_presenting: bool,
        presenter_isolated: bool,
        presenter_priority: bool,
        start_slide: usize,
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
        let library_kinds_path = crate::library::default_library_kinds_path();
        let (library_kinds, library_kinds_error) =
            match crate::library::LibraryKindsConfig::load(&library_kinds_path) {
                Ok(config) => (config.kinds, None),
                Err(error) => (LibraryKind::default_all(), Some(error)),
            };
        let initial_library_kind = library_kinds
            .first()
            .cloned()
            .unwrap_or_else(LibraryKind::musica);
        let mut app = Self {
            presentation,
            file_path,
            dirty: false,
            mode: Mode::Editor,
            selected_slide: 0,
            selected_slides: BTreeSet::new(),
            selection_anchor: 0,
            library_export: None,
            lyrics_fetch_rx: None,
            update_check_rx: None,
            update_download_rx: None,
            available_update: None,
            lyrics_fetching: false,
            pending_lyrics: None,
            app_role: if start_presenting {
                crate::instances::AppRole::Presenter
            } else {
                crate::instances::AppRole::Editor
            },
            instance_role_file: crate::instances::register_instance(if start_presenting {
                crate::instances::AppRole::Presenter
            } else {
                crate::instances::AppRole::Editor
            }),
            presenter_isolated,
            presenter_priority,
            presenter_stage_focused: false,
            last_presenter_launch: None,
            avisos_isolated: false,
            last_waiting_launch: None,
            presenter_titlebar_locked: false,
            presenter_titlebar_original_style: None,
            parallel_screens: 1,
            parallel_screens_checked: None,
            parallel_screens_warned: false,
            clock_slide_index: 0,
            clock_last_advance: None,
            lyrics_fetch_target: 0,
            preview_option: None,
            presenter: PresenterState::start(&Presentation::default(), 0),
            pending_issues: None,
            show_help: false,
            toast: None,
            pending_action: None,
            pending_stage_action: None,
            pending_backup_restore: None,
            busy_message: None,
            missas_cache: None,
            preview_cache: None,
            backup_job: None,
            restore_job: None,
            structure,
            library: Library::new_empty(),
            library_path: None,
            library_dirty: false,
            library_selected: 0,
            library_selected_block: None,
            library_preview_scope: LibraryPreviewScope::default(),
            library_query: String::new(),
            library_kind: initial_library_kind,
            library_kinds,
            library_kinds_path,
            new_library_kind_input: String::new(),
            library_kind_error: None,
            library_group: crate::library::LibraryGroup::default(),
            insert_plan: None,
            insert_blocks_open: false,
            show_library: false,
            editor_tab: EditorTab::default(),
            presentation_history: Vec::new(),
            usage_events: Vec::new(),
            avisos,
            avisos_path,
            avisos_selected: None,
            avisos_player: crate::avisos::AvisosPlayer::default(),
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
        // A biblioteca salva é carregada automaticamente em toda inicialização.
        app.try_autoload_library();
        app.load_history();
        app.load_usage();
        if let Some(error) = library_kinds_error {
            app.toast(error, true);
        }
        // Aviso de quantas telas de apresentação estão abertas em paralelo.
        app.refresh_parallel_screens();
        if let Some(error) = avisos_load_error {
            app.toast(error, true);
        }
        if let Some(error) = modulos_load_error {
            app.toast(error, true);
        }
        if start_presenting {
            app.selected_slide = start_slide.min(app.presentation.slides.len().saturating_sub(1));
            app.enter_presenter();
        } else {
            // Editor: verifica em segundo plano se há versão nova no GitHub.
            app.check_for_updates();
        }
        app
    }

    /// Remove os botões minimizar/maximizar/fechar da barra de título da janela
    /// enquanto o modo apresentador está ativo, ou os restaura ao sair.
    fn apply_presenter_titlebar_lock(&mut self, frame: &eframe::Frame, locked: bool) {
        use raw_window_handle::{HasWindowHandle, RawWindowHandle};
        let Ok(handle) = frame.window_handle() else {
            return;
        };
        let RawWindowHandle::Win32(win32) = handle.as_raw() else {
            return;
        };
        let hwnd = win32.hwnd.get() as *mut std::ffi::c_void;
        #[cfg(windows)]
        {
            if locked {
                if self.presenter_titlebar_original_style.is_none() {
                    self.presenter_titlebar_original_style = remove_window_titlebar_buttons(hwnd);
                }
            } else if let Some(original) = self.presenter_titlebar_original_style.take() {
                restore_window_titlebar_buttons(hwnd, original);
            }
        }
        #[cfg(not(windows))]
        {
            let _ = (hwnd, locked);
        }
    }

    /// Atualiza a contagem de telas de apresentação abertas em paralelo
    /// (processos do apresentador, incluindo este quando é o apresentador) e
    /// exibe o aviso quando houver mais de uma.
    pub fn refresh_parallel_screens(&mut self) {
        let count = crate::instances::count_presentation_screens(self.app_role);
        self.parallel_screens = count;
        self.parallel_screens_checked = Some(Instant::now());
        if count > 1 && !self.parallel_screens_warned {
            self.parallel_screens_warned = true;
            self.toast(
                format!(
                    "Atenção: {count} telas de apresentação do Catholic Lyrics abertas em paralelo."
                ),
                true,
            );
        } else if count <= 1 {
            self.parallel_screens_warned = false;
        }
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

    /// Pasta dos snapshots temporários usados para abrir o apresentador em um
    /// processo separado do editor.
    pub fn presenter_snapshot_dir() -> PathBuf {
        std::env::temp_dir().join("catholic-lyrics-presenter")
    }

    /// `true` se o caminho é um snapshot temporário do apresentador.
    pub fn is_presenter_snapshot(path: &Path) -> bool {
        path.starts_with(Self::presenter_snapshot_dir())
    }

    /// Grava a apresentação em um snapshot JSON temporário para o processo do
    /// apresentador e devolve o caminho do arquivo.
    pub fn write_presenter_snapshot(
        &self,
        presentation: &Presentation,
        immediate: bool,
    ) -> Result<PathBuf, String> {
        let dir = Self::presenter_snapshot_dir();
        std::fs::create_dir_all(&dir).map_err(|err| {
            format!(
                "Não foi possível criar a pasta temporária do apresentador ({}): {err}",
                dir.display()
            )
        })?;
        let slug = storage::slugify(presentation.title.trim());
        let stamp = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_millis())
            .unwrap_or(0);
        let prefix = if immediate {
            "imediata"
        } else {
            "apresentacao"
        };
        let path = dir.join(format!(
            "{prefix}-{slug}-{}-{stamp}.json",
            std::process::id()
        ));
        storage::save_presentation(&path, presentation)?;
        Ok(path)
    }

    /// Abre o apresentador em um processo separado (mesmo executável, com o
    /// subcomando `apresentar`), passando um snapshot temporário. O editor e
    /// a apresentação ativa permanecem intactos: importar, salvar ou
    /// manipular o módulo principal não interfere na projeção.
    pub fn launch_presenter_process(
        &mut self,
        presentation: &Presentation,
        immediate: bool,
        origem: Option<&Path>,
        start_slide: usize,
    ) -> bool {
        let snapshot = match self.write_presenter_snapshot(presentation, immediate) {
            Ok(path) => path,
            Err(err) => {
                self.toast(err, true);
                return false;
            }
        };
        let mut args: Vec<String> = vec![
            "apresentar".to_string(),
            "--isolado".to_string(),
            "--slide".to_string(),
            start_slide.to_string(),
        ];
        if immediate {
            args.push("--prioridade".to_string());
        }
        if let Some(origem) = origem {
            args.push("--origem".to_string());
            args.push(origem.display().to_string());
        }
        args.push(snapshot.display().to_string());
        self.last_presenter_launch = Some(PresenterLaunchInfo {
            snapshot: snapshot.clone(),
            immediate,
            args: args.clone(),
        });

        if let Err(err) = Self::spawn_detached(&args) {
            let _ = std::fs::remove_file(&snapshot);
            self.last_presenter_launch = None;
            self.toast(
                format!("Não foi possível abrir o apresentador: {err}"),
                true,
            );
            return false;
        }

        self.toast(
            if immediate {
                "Apresentação imediata aberta em janela separada."
            } else {
                "Apresentação aberta em janela separada."
            },
            false,
        );
        true
    }

    /// Inicia o mesmo executável destacado (sem console no Windows, para não
    /// morrer junto com o editor). Em testes, não abre processo real.
    fn spawn_detached(args: &[String]) -> Result<(), String> {
        #[cfg(not(test))]
        {
            let exe =
                std::env::current_exe().unwrap_or_else(|_| PathBuf::from("catholic-lyrics.exe"));
            let mut cmd = std::process::Command::new(exe);
            cmd.args(args);
            #[cfg(windows)]
            {
                use std::os::windows::process::CommandExt;
                // Processo destacado: não herda o console nem morre com o editor.
                const DETACHED_PROCESS: u32 = 0x0000_0008;
                const CREATE_NEW_PROCESS_GROUP: u32 = 0x0000_0200;
                cmd.creation_flags(DETACHED_PROCESS | CREATE_NEW_PROCESS_GROUP);
            }
            cmd.spawn().map_err(|err| err.to_string())?;
        }
        #[cfg(test)]
        let _ = args;
        Ok(())
    }

    /// Grava um snapshot temporário do deck de avisos para o processo separado
    /// de exibição (avisos/espera), sem tocar no `avisos.json` persistido.
    pub fn write_avisos_snapshot(&self) -> Result<PathBuf, String> {
        let dir = Self::presenter_snapshot_dir();
        std::fs::create_dir_all(&dir).map_err(|err| {
            format!(
                "Não foi possível criar a pasta temporária dos avisos ({}): {err}",
                dir.display()
            )
        })?;
        let stamp = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_millis())
            .unwrap_or(0);
        let path = dir.join(format!("avisos-{}-{stamp}.json", std::process::id()));
        self.avisos.save(&path)?;
        Ok(path)
    }

    /// Abre avisos ou a apresentação de espera em processo separado (mesmo
    /// executável, subcomandos `avisos`/`espera`), passando um snapshot do
    /// deck atual. Este processo permanece no editor, livre para manipular
    /// arquivos enquanto a exibição roda no monitor de projeção.
    pub fn launch_waiting_process(&mut self, espera: bool) -> bool {
        let snapshot = match self.write_avisos_snapshot() {
            Ok(path) => path,
            Err(err) => {
                self.toast(err, true);
                return false;
            }
        };
        let args: Vec<String> = vec![
            if espera { "espera" } else { "avisos" }.to_string(),
            "--isolado".to_string(),
            snapshot.display().to_string(),
        ];
        self.last_waiting_launch = Some(PresenterLaunchInfo {
            snapshot: snapshot.clone(),
            immediate: false,
            args: args.clone(),
        });
        if let Err(err) = Self::spawn_detached(&args) {
            let _ = std::fs::remove_file(&snapshot);
            self.last_waiting_launch = None;
            self.toast(
                format!("Não foi possível abrir a exibição em janela separada: {err}"),
                true,
            );
            return false;
        }
        self.toast(
            if espera {
                "Apresentação de espera aberta em janela separada."
            } else {
                "Avisos abertos em janela separada."
            },
            false,
        );
        true
    }

    /// Entra no palco de avisos/espera neste processo (usado pelo processo
    /// separado aberto com `espera`/`avisos`): carrega o deck do arquivo dado
    /// (ou mantém o já carregado) e ativa o modo correspondente. Sem conteúdo,
    /// o palco abre em tela branca.
    pub fn enter_avisos_stage(&mut self, espera: bool, isolated: bool, path: Option<&Path>) {
        if let Some(path) = path {
            match crate::avisos::AvisosDeck::load(path) {
                Ok(deck) => {
                    self.avisos = deck;
                    self.avisos_path = path.to_path_buf();
                }
                Err(err) => self.toast(err, true),
            }
            if Self::is_presenter_snapshot(path) {
                let _ = std::fs::remove_file(path);
            }
        }
        self.avisos.normalize_clock_images();
        self.avisos_isolated = isolated;
        self.avisos_stage_configured = false;
        self.editor_tab = EditorTab::Avisos;
        if espera {
            self.clock_slide_index = 0;
            self.clock_last_advance = None;
            self.mode = Mode::ImagemRelogio;
        } else {
            self.avisos_player = crate::avisos::AvisosPlayer::new(self.avisos.items.len());
            self.mode = Mode::Avisos;
        }
    }

    /// Abre o apresentador em processo separado com a apresentação atual
    /// (sem validar) — usado após a confirmação do modal de problemas.
    pub fn present_now(&mut self) -> bool {
        let presentation = self.presentation.clone();
        let origem = self.file_path.clone();
        let slide = self.selected_slide;
        self.launch_presenter_process(&presentation, false, origem.as_deref(), slide)
    }

    /// Inicia a “apresentação imediata” (emergência) de um item da biblioteca:
    /// projeta a música/oração/prece agora, sem alterar a apresentação ativa.
    /// Ao sair do apresentador (Esc), a apresentação ativa é restaurada.
    /// Devolve `true` se a apresentação imediata foi iniciada.
    pub fn start_immediate_presentation(&mut self, index: usize) -> bool {
        let Some(item) = self.library.items.get(index).cloned() else {
            self.toast("Selecione um item da biblioteca.", true);
            return false;
        };
        let blocks = split_content_blocks(&item.content);
        let blocks = if blocks.is_empty() {
            vec![String::new()]
        } else {
            blocks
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

        let mut slides = Vec::with_capacity(blocks.len());
        for (id, (i, block)) in (1u64..).zip(blocks.into_iter().enumerate()) {
            let mut slide = Slide::new_normal(id);
            // Título só no primeiro slide do item, como na inserção normal.
            slide.title = if i == 0 {
                base_title.clone()
            } else {
                String::new()
            };
            if let Some(relative) = crate::library::image_block_path(&block) {
                slide.image_path = crate::library::resolve_library_image_path(relative)
                    .to_string_lossy()
                    .to_string();
            } else {
                slide.body = block;
            }
            slide.section = section.clone();
            slides.push(slide);
        }

        let temp = Presentation {
            schema: self.presentation.schema,
            title: base_title.clone(),
            author: self.presentation.author.clone(),
            theme: self.presentation.theme,
            background_image: self.presentation.background_image.clone(),
            structure: self.presentation.structure,
            slides,
        };
        if temp.slides.is_empty() {
            self.toast("O item selecionado não tem conteúdo para apresentar.", true);
            return false;
        }

        // Abre a apresentação imediata em um processo separado e prioritário.
        // A apresentação ativa do editor não é alterada.
        self.launch_presenter_process(&temp, true, None, 0)
    }

    /// Nome da exibição ativa no momento (para confirmação de troca).
    pub fn active_stage_label(&self) -> Option<&'static str> {
        match self.mode {
            Mode::Avisos => Some("Avisos"),
            Mode::ImagemRelogio => Some("Espera (imagem + relógio)"),
            Mode::Sorteio => Some("Sorteio"),
            Mode::Bingo => Some("Bingo"),
            Mode::Presenter => Some("Apresentação de slides"),
            Mode::Editor => {
                if self.module_stage_open {
                    Some("Exibição em andamento")
                } else {
                    None
                }
            }
        }
    }

    /// `true` quando há uma exibição ativa que pode ser substituída.
    pub fn has_active_stage(&self) -> bool {
        self.mode != Mode::Editor || self.module_stage_open
    }

    /// Solicita uma ação de palco: executa na hora se ocioso, ou guarda para
    /// confirmação se já houver exibição ativa.
    pub fn request_stage_action(&mut self, action: StageAction) {
        if self.has_active_stage() {
            self.pending_stage_action = Some(action);
        } else {
            self.execute_stage_action(action);
        }
    }

    /// Executa a ação de palco solicitada.
    pub fn execute_stage_action(&mut self, action: StageAction) {
        match action {
            StageAction::Avisos => self.start_avisos(),
            StageAction::Espera => self.start_image_clock(),
            StageAction::Sorteio => self.start_sorteio(),
            StageAction::BingoAuto => self.start_bingo(true),
            StageAction::BingoManual => self.start_bingo(false),
        }
    }

    /// Resolve a confirmação de troca de exibição.
    pub fn resolve_stage_action(&mut self, confirm: bool) {
        if let Some(action) = self.pending_stage_action.take()
            && confirm
        {
            self.execute_stage_action(action);
        }
    }

    /// Inicia a exibição de avisos no padrão do Bingo: o modo muda só para o
    /// palco em viewport separado abrir; a janela principal continua mostrando
    /// o editor (aba Avisos com o console), livre para manipular arquivos.
    /// Sem itens, o palco abre em tela branca (conteúdo opcional).
    pub fn start_avisos(&mut self) {
        self.avisos_player = crate::avisos::AvisosPlayer::new(self.avisos.items.len());
        self.avisos_isolated = false;
        self.editor_tab = EditorTab::Avisos;
        self.mode = Mode::Avisos;
    }

    /// Inicia a apresentação de espera (Imagem + Relógio): várias imagens e/ou
    /// um slide personalizado em sequência; o relógio é opcional/configurável.
    /// Sem nenhum conteúdo inserido, abre em tela branca.
    pub fn start_image_clock(&mut self) {
        self.avisos.normalize_clock_images();
        let slides = self.avisos.clock_slides();
        for slide in &slides {
            if let crate::avisos::ClockSlide::Image(path) = slide
                && !Path::new(path).is_file()
            {
                self.toast(format!("Imagem não encontrada: {path}"), true);
                self.editor_tab = EditorTab::Avisos;
                return;
            }
        }
        // Palco em viewport separado (padrão Bingo); o editor continua na
        // janela principal com o console. Sem conteúdo, abre em tela branca.
        self.clock_slide_index = 0;
        self.clock_last_advance = None;
        self.avisos_isolated = false;
        self.editor_tab = EditorTab::Avisos;
        self.mode = Mode::ImagemRelogio;
    }

    pub fn exit_avisos(&mut self) {
        self.avisos_stage_configured = false;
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
        let bolas = self.modulos.bingo.bolas_efetivas();
        match crate::sorteio::NumberDraw::new(crate::sorteio::bingo_pool(bolas), bolas as usize) {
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
        let max = self.modulos.bingo.bolas_efetivas();
        let raw = self.bingo_manual_input.trim();
        let number = raw
            .parse::<u32>()
            .map_err(|_| format!("Digite um número inteiro entre 1 e {max}."))?;
        if number == 0 || number > max {
            return Err(format!("Digite um número inteiro entre 1 e {max}."));
        }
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

    /// Valida a apresentação e abre o apresentador em um processo separado
    /// (pedindo confirmação se houver problemas). O editor não entra no modo
    /// apresentador e a apresentação ativa não é modificada.
    pub fn request_present(&mut self) {
        if self.presentation.slides.is_empty() {
            self.toast("Adicione pelo menos um slide antes de apresentar.", true);
            return;
        }
        let issues = self.presentation.validate();
        if issues.is_empty() {
            self.present_now();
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
        kind: LibraryKind,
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
                if !slide.image_path.trim().is_empty() {
                    blocks.push(crate::library::image_block(slide.image_path.trim()));
                    continue;
                }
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
        if self.busy_message.is_some() {
            self.toast("Aguarde a tarefa atual terminar.".to_string(), true);
            return;
        }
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
            roots.push(("CatholicLyrics".to_string(), data_dir.clone()));
        }

        if let Some(path) = &self.file_path
            && path.exists()
            && !path.starts_with(&data_dir)
        {
            roots.push(("apresentacao-atual".to_string(), path.clone()));
        }

        if roots.is_empty() {
            self.toast("Nenhum arquivo encontrado para backup.".to_string(), true);
            return;
        }

        let (tx, rx) = std::sync::mpsc::channel();
        self.backup_job = Some(rx);
        self.busy_message = Some("Criando backup...".into());
        std::thread::spawn(move || {
            let res = storage::write_backup_zip(&dest, &roots)
                .map(|count| format!("Backup criado com {count} arquivo(s): {}", dest.display()));
            let _ = tx.send(res);
        });
    }

    /// Processa tarefas pesadas em background (anti-travamento).
    pub fn poll_background_jobs(&mut self, ctx: &egui::Context) {
        if let Some(rx) = &self.backup_job {
            match rx.try_recv() {
                Ok(Ok(msg)) => {
                    self.toast(msg, false);
                    self.busy_message = None;
                    self.backup_job = None;
                }
                Ok(Err(err)) => {
                    self.toast(err, true);
                    self.busy_message = None;
                    self.backup_job = None;
                }
                Err(std::sync::mpsc::TryRecvError::Empty) => {
                    ctx.request_repaint_after(std::time::Duration::from_millis(200));
                }
                Err(std::sync::mpsc::TryRecvError::Disconnected) => {
                    self.toast("Backup falhou (tarefa interrompida).".to_string(), true);
                    self.busy_message = None;
                    self.backup_job = None;
                }
            }
        }
        if let Some(rx) = &self.restore_job {
            match rx.try_recv() {
                Ok(Ok(report)) => {
                    self.busy_message = None;
                    self.restore_job = None;
                    self.try_autoload_library();
                    self.load_history();
                    self.load_usage();
                    if let Ok(deck) = crate::avisos::AvisosDeck::load(&self.avisos_path) { self.avisos = deck; }
                    if let Ok(config) = crate::sorteio::ModulosConfig::load(&self.modulos_path) { self.modulos = config; }
                    if let Ok(config) = crate::library::LibraryKindsConfig::load(&self.library_kinds_path) {
                        self.library_kinds = config.kinds;
                        self.library_kind = self.library_kinds.first().cloned().unwrap_or_default();
                        self.sync_library_kinds_with_items();
                    }
                    self.toast(format!("Backup restaurado: {} arquivo(s).", report.files_restored), false);
                }
                Ok(Err(err)) => {
                    self.toast(err, true);
                    self.busy_message = None;
                    self.restore_job = None;
                }
                Err(std::sync::mpsc::TryRecvError::Empty) => {
                    ctx.request_repaint_after(std::time::Duration::from_millis(200));
                }
                Err(std::sync::mpsc::TryRecvError::Disconnected) => {
                    self.toast("Restauração falhou (tarefa interrompida).".to_string(), true);
                    self.busy_message = None;
                    self.restore_job = None;
                }
            }
        }
    }

    /// Escolhe um backup ZIP e abre a confirmação de restauração.
    pub fn request_backup_restore(&mut self) {
        let Some(path) = storage::open_backup_dialog() else {
            return;
        };
        match storage::inspect_backup_zip(&path) {
            Ok(summary) if summary.data_files == 0 => {
                self.toast(
                    "O backup não contém arquivos de dados para restaurar.",
                    true,
                );
            }
            Ok(_) => self.pending_backup_restore = Some(path),
            Err(err) => self.toast(err, true),
        }
    }

    /// Confirma ou cancela a restauração pendente.
    pub fn resolve_backup_restore(&mut self, confirm: bool) {
        let Some(path) = self.pending_backup_restore.take() else {
            return;
        };
        if confirm {
            self.perform_backup_restore(&path);
        }
    }

    /// Restaura os dados do backup em background (anti-travamento).
    fn perform_backup_restore(&mut self, path: &Path) {
        if self.busy_message.is_some() {
            self.toast("Aguarde a tarefa atual terminar.".to_string(), true);
            return;
        }
        let target = crate::library::default_app_data_dir();
        let path = path.to_path_buf();
        let (tx, rx) = std::sync::mpsc::channel();
        self.restore_job = Some(rx);
        self.busy_message = Some("Restaurando backup...".into());
        std::thread::spawn(move || {
            let res = storage::restore_backup_zip(&path, &target);
            let _ = tx.send(res);
        });
    }

    pub fn save_selected_slides_as_library_item(
        &mut self,
        indices: &[usize],
        kind: LibraryKind,
        title: &str,
    ) -> Result<PathBuf, String> {
        let base_dir = crate::library::default_library_base_dir();
        self.save_selected_slides_as_library_item_in(&base_dir, indices, kind, title)
    }

    /// Igual a [`Self::save_selected_slides_as_library_item`], mas grava em uma pasta
    /// base explícita (usado nos testes e permite validar a cópia das imagens).
    pub(crate) fn save_selected_slides_as_library_item_in(
        &mut self,
        base_dir: &Path,
        indices: &[usize],
        kind: LibraryKind,
        title: &str,
    ) -> Result<PathBuf, String> {
        let mut indices = indices.to_vec();
        indices.sort_unstable();
        indices.dedup();
        indices.retain(|index| *index < self.presentation.slides.len());
        let first = indices
            .first()
            .and_then(|index| self.presentation.slides.get(*index))
            .ok_or_else(|| "Selecione ao menos um slide para salvar.".to_string())?;
        let item_title = if !title.trim().is_empty() {
            title.trim().to_string()
        } else if !first.title.trim().is_empty() {
            first.title.trim().to_string()
        } else {
            kind.label().to_string()
        };
        let suggested_section = first.section.clone();

        // Copia as imagens dos slides selecionados para uma nova pasta da biblioteca.
        let image_sources: Vec<PathBuf> = indices
            .iter()
            .filter_map(|index| self.presentation.slides.get(*index))
            .filter(|slide| !slide.image_path.trim().is_empty())
            .map(|slide| PathBuf::from(slide.image_path.trim()))
            .collect();
        if image_sources.len() > crate::library::MAX_LIBRARY_ITEM_IMAGES {
            return Err(format!(
                "Um item da biblioteca pode ter no máximo {} imagens (selecionadas: {}).",
                crate::library::MAX_LIBRARY_ITEM_IMAGES,
                image_sources.len()
            ));
        }
        let relative_images =
            crate::library::copy_images_to_library(base_dir, &item_title, &image_sources)?;

        let mut image_cursor = 0usize;
        let mut blocks = Vec::new();
        for index in &indices {
            let Some(slide) = self.presentation.slides.get(*index) else {
                continue;
            };
            if !slide.image_path.trim().is_empty() {
                if let Some(relative) = relative_images.get(image_cursor) {
                    blocks.push(crate::library::image_block(relative));
                    image_cursor += 1;
                }
                continue;
            }
            let text = slide.body.trim();
            if !text.is_empty() {
                blocks.push(text.to_string());
            }
        }

        let mut item = LibraryItem::new(self.library.next_id(), kind.clone());
        item.title = item_title;
        item.content = blocks.join("\n\n");
        item.suggested_section = suggested_section;

        let mut path = crate::library::library_item_path(base_dir, &kind, &item.title);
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
                    .unwrap_or(base_dir)
                    .join(format!("{stem}-{n}.json"));
                if !candidate.exists() {
                    path = candidate;
                    break;
                }
                n += 1;
            }
        }
        if let Err(err) = crate::library::save_library_item_file(&path, &item) {
            if let Some(first_image) = relative_images.first()
                && let Some(folder) = base_dir.join(first_image).parent()
            {
                let _ = std::fs::remove_dir_all(folder);
            }
            return Err(err);
        }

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
        let boundary = if to < from { to } else { to + 1 };
        self.move_slide_block_to(from, from, boundary)
    }

    /// Move um bloco contíguo de slides (`from_start..=from_end`) para a
    /// fronteira `boundary` (índice antes do slide que ocupará a nova posição,
    /// de `0` a `slides.len()`). Usado para arrastar um grupo inteiro na lista.
    pub fn move_slide_block_to(
        &mut self,
        from_start: usize,
        from_end: usize,
        boundary: usize,
    ) -> bool {
        let len = self.presentation.slides.len();
        if from_start > from_end || from_end >= len || boundary > len {
            return false;
        }
        // Soltar dentro do próprio bloco não muda nada.
        if boundary > from_start && boundary <= from_end {
            return false;
        }
        let block_len = from_end - from_start + 1;
        let insert_at = if boundary > from_end {
            boundary - block_len
        } else {
            boundary
        };
        if insert_at == from_start {
            return false;
        }
        let block: Vec<_> = self
            .presentation
            .slides
            .drain(from_start..=from_end)
            .collect();
        let insert_at = insert_at.min(self.presentation.slides.len());
        for (offset, slide) in block.into_iter().enumerate() {
            self.presentation.slides.insert(insert_at + offset, slide);
        }
        let selected_offset =
            if self.selected_slide >= from_start && self.selected_slide <= from_end {
                self.selected_slide - from_start
            } else {
                0
            };
        self.selected_slide = insert_at + selected_offset.min(block_len.saturating_sub(1));
        self.selection_anchor = self.selected_slide;
        self.selected_slides.clear();
        self.selected_slides.insert(self.selected_slide);
        self.preview_option = None;
        self.dirty = true;
        true
    }

    /// Nome sugerido para o arquivo JSON.
    pub fn default_json_name(&self) -> String {
        format!("{}.json", storage::slugify(&self.presentation.title))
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

    /// Salva a apresentação atual como missa em `biblioteca/missas/AAAA/MM/`,
    /// sem sobrescrever um arquivo anterior (sufixo `-2`, `-3`…).
    pub fn save_as_missa(&mut self) -> Result<PathBuf, String> {
        let base_dir = crate::library::default_library_base_dir();
        self.save_as_missa_in(&base_dir)
    }

    /// Igual a [`Self::save_as_missa`], mas em uma pasta base explícita (testes).
    pub(crate) fn save_as_missa_in(&mut self, base_dir: &Path) -> Result<PathBuf, String> {
        if self.presentation.slides.is_empty() {
            return Err("Nada para salvar: a playlist está vazia.".to_string());
        }
        let (year, month) = current_year_month();
        let title = if self.presentation.title.trim().is_empty() {
            "Missa"
        } else {
            self.presentation.title.trim()
        };
        let (path, _images_dir) = powerpoint_import_paths(base_dir, Path::new(title), year, month);
        storage::save_presentation(&path, &self.presentation)?;
        self.file_path = Some(path.clone());
        self.dirty = false;
        self.toast(format!("Missa salva em {}", path.display()), false);
        Ok(path)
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
        if let Ok(text) = std::fs::read_to_string(&path)
            && let Ok(mut entries) = serde_json::from_str::<Vec<PresentationHistoryEntry>>(&text)
        {
            entries.truncate(5);
            self.presentation_history = entries;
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

        let presented_at = crate::presenter::local_datetime_br();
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
                title: title.clone(),
                path,
                presented_at: presented_at.clone(),
                slide_count: self.presentation.slides.len(),
            },
        );
        self.presentation_history.truncate(5);

        if let Ok(json) = serde_json::to_string_pretty(&self.presentation_history) {
            let _ = std::fs::write(Self::history_path(), json);
        }
        self.record_usage(&presented_at);
    }

    /// Arquivo de registro de itens projetados, ao lado do executável.
    pub fn usage_path() -> PathBuf {
        crate::library::default_app_data_dir().join("usage.json")
    }

    fn load_usage(&mut self) {
        self.usage_events = crate::usage::load(&Self::usage_path());
    }

    /// Registra os itens da biblioteca usados nesta projeção e salva `usage.json`.
    fn record_usage(&mut self, presented_at: &str) {
        let mut events =
            crate::usage::events_for_presentation(&self.presentation, &self.library, presented_at);
        if events.is_empty() {
            return;
        }
        self.usage_events.append(&mut events);
        if self.usage_events.len() > crate::usage::MAX_EVENTS {
            let excess = self.usage_events.len() - crate::usage::MAX_EVENTS;
            self.usage_events.drain(..excess);
        }
        if let Err(err) = crate::usage::save(&Self::usage_path(), &self.usage_events) {
            self.toast(err, true);
        }
    }

    /// Abre um arquivo gerado na montagem e inicia a exibição dele do primeiro slide.
    ///
    /// Usado pelo seletor de arquivos da tela do apresentador.
    pub fn open_presentation_for_presenting(&mut self, path: &Path) {
        if self.dirty {
            self.toast(
                "Salve ou descarte as alterações antes de trocar a apresentação durante a exibição.".to_string(),
                true,
            );
            return;
        }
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
        if let Some(path) = &self.file_path
            && let Some(parent) = path.parent()
        {
            bases.push(parent.to_path_buf());
        }
        if let Ok(cwd) = std::env::current_dir() {
            bases.push(cwd);
        }
        if let Ok(exe) = std::env::current_exe()
            && let Some(dir) = exe.parent()
        {
            bases.push(dir.to_path_buf());
        }
        bases.dedup();

        let library_base = crate::library::default_library_base_dir();
        let custom_base = crate::library::has_custom_library_base_dir();

        // 1) Biblioteca consolidada (primeira encontrada). Com pasta
        //    personalizada, somente a `biblioteca.json` dentro dela.
        let mut consolidated_keys: std::collections::BTreeSet<String> =
            std::collections::BTreeSet::new();
        let consolidated_candidates: Vec<PathBuf> = if custom_base {
            vec![library_base.join("biblioteca.json")]
        } else {
            bases
                .iter()
                .map(|base| base.join("biblioteca.json"))
                .collect()
        };
        for candidate in consolidated_candidates {
            if candidate.exists() {
                if let Ok(library) = load_library(&candidate) {
                    consolidated_keys = library
                        .items
                        .iter()
                        .map(crate::library::library_item_key)
                        .collect();
                    self.library = library;
                    self.library_path = Some(candidate);
                }
                break;
            }
        }

        // 2) Arquivos individuais nas pastas de cada tipo (inclui os nomes
        //    antigos no singular: musica, oracao, prece). Com pasta
        //    personalizada, usa somente a pasta escolhida em Configurações.
        let library_dirs: Vec<PathBuf> = if custom_base {
            vec![library_base.clone()]
        } else {
            let mut dirs = Vec::new();
            for base in &bases {
                let dir = base.join("biblioteca");
                if !dirs.contains(&dir) {
                    dirs.push(dir);
                }
            }
            dirs
        };
        let mut folder_items: Vec<crate::library::LibraryItem> = Vec::new();
        for dir in &library_dirs {
            for kind in &self.library_kinds {
                for subdir in kind.folder_aliases() {
                    folder_items.extend(crate::library::scan_library_folder(
                        &dir.join(subdir),
                        kind.clone(),
                    ));
                }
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
                if custom_base {
                    self.library_path = Some(library_base.join("biblioteca.json"));
                } else if let Some(base) = bases.first() {
                    self.library_path = Some(base.join("biblioteca.json"));
                }
            }
        }

        for (index, item) in self.library.items.iter_mut().enumerate() {
            item.id = index as u64 + 1;
        }
        self.library_dirty = false;
        self.library_selected = 0;
        self.sync_library_kinds_with_items();

        // Limpeza de inicialização: remove arquivos órfãos de exclusões anteriores
        // na pasta base da biblioteca (onde ficam as imagens e os JSONs individuais).
        match crate::library::cleanup_orphan_files(
            &library_base,
            &self.library.items,
            &consolidated_keys,
        ) {
            Ok(count) if count > 0 => {
                self.toast(
                    format!("Limpeza inicial: {count} arquivo(s) órfão(s) removido(s)."),
                    false,
                );
            }
            _ => {}
        }
    }

    /// Garante que todo tipo usado por itens carregados exista na lista de
    /// tipos exibida (ex.: tipo personalizado presente num arquivo antigo).
    pub fn sync_library_kinds_with_items(&mut self) {
        let mut added = Vec::new();
        for item in &self.library.items {
            if item.kind.label().trim().is_empty() {
                continue;
            }
            if !self.library_kinds.iter().any(|kind| kind == &item.kind)
                && !added.contains(&item.kind)
            {
                added.push(item.kind.clone());
            }
        }
        self.library_kinds.extend(added);
    }

    /// Adiciona um tipo personalizado à biblioteca (Configurações → Tipos da
    /// biblioteca), persiste em `biblioteca/tipos.json` e devolve o índice.
    pub fn add_library_kind(&mut self, name: &str) -> Result<usize, String> {
        let mut config = LibraryKindsConfig {
            kinds: self.library_kinds.clone(),
        };
        let index = config.add(name)?;
        config.save(&self.library_kinds_path)?;
        self.library_kinds = config.kinds;
        self.library_kind_error = None;
        Ok(index)
    }

    /// Remove o tipo no índice (mantém ao menos um tipo) e persiste.
    pub fn remove_library_kind(&mut self, index: usize) -> Result<(), String> {
        if self.library_kinds.len() <= 1 {
            return Err("Mantenha ao menos um tipo na biblioteca.".to_string());
        }
        let Some(removed) = self.library_kinds.get(index).cloned() else {
            return Ok(());
        };
        let mut kinds = self.library_kinds.clone();
        kinds.remove(index);
        let config = LibraryKindsConfig { kinds };
        config.save(&self.library_kinds_path)?;
        self.library_kinds = config.kinds;
        if self.library_kind == removed {
            self.library_kind = self.library_kinds[0].clone();
            self.ensure_library_selection_for_kind();
            self.library_selected_block = None;
        }
        self.library_kind_error = None;
        Ok(())
    }

    /// Restaura os três tipos padrão (Músicas, Orações, Preces), preservando
    /// tipos personalizados ainda usados por itens carregados.
    pub fn restore_default_library_kinds(&mut self) -> Result<(), String> {
        let mut kinds = LibraryKind::default_all();
        for item in &self.library.items {
            if !item.kind.label().trim().is_empty() && !kinds.contains(&item.kind) {
                kinds.push(item.kind.clone());
            }
        }
        let config = LibraryKindsConfig { kinds };
        config.save(&self.library_kinds_path)?;
        self.library_kinds = config.kinds;
        if !self.library_kinds.contains(&self.library_kind) {
            self.library_kind = self.library_kinds[0].clone();
            self.ensure_library_selection_for_kind();
            self.library_selected_block = None;
        }
        self.library_kind_error = None;
        Ok(())
    }

    /// Aplica uma nova pasta para os arquivos da biblioteca (`None` = pasta
    /// padrão `biblioteca` ao lado do executável), persiste em
    /// `biblioteca-pasta.json` e recarrega biblioteca, tipos, avisos e
    /// configurações de módulos da nova pasta. A apresentação ativa não muda.
    pub fn apply_library_base_dir(&mut self, folder: Option<PathBuf>) -> Result<PathBuf, String> {
        let resolved = crate::library::set_library_base_dir(folder.as_deref())?;
        self.avisos_path = crate::avisos::default_avisos_path();
        self.modulos_path = crate::sorteio::default_modules_path();
        self.library_kinds_path = crate::library::default_library_kinds_path();

        if let Ok(deck) = crate::avisos::AvisosDeck::load(&self.avisos_path) {
            self.avisos = deck;
        }
        if let Ok(config) = crate::sorteio::ModulosConfig::load(&self.modulos_path) {
            self.modulos = config;
        }
        if let Ok(config) = crate::library::LibraryKindsConfig::load(&self.library_kinds_path) {
            self.library_kinds = config.kinds;
        }

        self.library = Library::new_empty();
        self.library_path = None;
        self.library_dirty = false;
        self.library_selected = 0;
        self.library_selected_block = None;
        self.library_query.clear();
        self.try_autoload_library();

        if !self.library_kinds.contains(&self.library_kind) {
            self.library_kind = self
                .library_kinds
                .first()
                .cloned()
                .unwrap_or_else(LibraryKind::musica);
        }
        self.ensure_library_selection_for_kind();
        Ok(resolved)
    }

    // ---------------------------------------------------------------------
    // Biblioteca (m?sicas, ora??es, preces)
    // ---------------------------------------------------------------------

    pub fn action_library_new(&mut self) {
        self.library = Library::new_empty();
        self.library_path = None;
        self.library_dirty = false;
        self.library_selected = 0;
        self.library_selected_block = None;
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
                self.library_selected_block = None;
                self.sync_library_kinds_with_items();
                if !self.library_kinds.contains(&self.library_kind) {
                    self.library_kind = self
                        .library_kinds
                        .first()
                        .cloned()
                        .unwrap_or_else(LibraryKind::musica);
                }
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

    pub fn library_add_item(&mut self, kind: LibraryKind) {
        let id = self.library.next_id();
        let index = self.library.add_item(LibraryItem::new(id, kind));
        self.library_selected = index;
        self.library_selected_block = None;
        self.library_dirty = true;
    }

    pub fn library_duplicate_item(&mut self) {
        if let Some(index) = self.library.duplicate_item(self.library_selected) {
            self.library_selected = index;
            self.library_selected_block = None;
            self.library_dirty = true;
        }
    }

    pub fn library_remove_item(&mut self) {
        let removed = self.library.items.get(self.library_selected).cloned();
        if let Some(removed) = removed
            && self.library.remove_item(self.library_selected).is_some()
        {
            // Imagens e JSONs individuais ficam na pasta base da biblioteca.
            let base_dir = crate::library::default_library_base_dir();
            let remaining = self.library.items.clone();
            if let Err(err) =
                crate::library::delete_library_item_files(&base_dir, &removed, &remaining)
            {
                self.toast(err, true);
            }
            self.library_dirty = true;
            if self.library_selected >= self.library.items.len() && self.library_selected > 0 {
                self.library_selected -= 1;
            }
            self.library_selected_block = None;
        }
    }

    /// Alterna o favorito de um item da biblioteca e marca alterações pendentes.
    pub fn library_toggle_favorite(&mut self, index: usize) {
        if let Some(item) = self.library.items.get_mut(index) {
            item.favorite = !item.favorite;
            self.library_dirty = true;
        }
    }

    /// Valida o link de Fonte/artista do item (existe, é de site suportado e
    /// não está duplicado em outro item). Devolve a URL em caso de sucesso.
    fn validated_lyrics_url(&mut self, index: usize) -> Option<String> {
        let Some(item) = self.library.items.get(index) else {
            self.toast("Selecione um item da biblioteca.", true);
            return None;
        };
        let Some(url) = crate::library::extract_url(&item.source) else {
            self.toast(
                "Cole o link da letra no campo Fonte/artista (http:// ou https://).",
                true,
            );
            return None;
        };
        if crate::lyrics_import::detect_site(&url)
            != Some(crate::lyrics_import::LyricsSite::Vagalume)
        {
            self.toast(
                "A importação por link funciona apenas com links do Vagalume (vagalume.com.br). Para Letras ou CifraClub, cole a letra manualmente no campo de conteúdo.",
                true,
            );
            return None;
        }
        if let Some((dup_index, _)) =
            crate::library::find_duplicate_item(&self.library.items, Some(index), &url, "", "")
        {
            let dup_title = self
                .library
                .items
                .get(dup_index)
                .map(|i| i.title.trim().to_string())
                .unwrap_or_default();
            self.toast(
                format!(
                    "Este link já está cadastrado no item \u{201c}{}\u{201d} — busca cancelada para não duplicar.",
                    if dup_title.is_empty() { "(sem título)" } else { &dup_title }
                ),
                true,
            );
            return None;
        }
        Some(url)
    }

    /// Dispara a busca HTTP em thread separada, preservando a URL original
    /// do usuário em `source_url` (a buscada pode ser a resolvida/reescrita).
    pub fn spawn_lyrics_fetch(&mut self, fetch_url: String, source_url: String, target: usize) {
        if self.lyrics_fetching {
            return;
        }
        let (tx, rx) = std::sync::mpsc::channel();
        std::thread::spawn(move || {
            let _ = tx.send(crate::lyrics_import::fetch_lyrics_with_source(
                &fetch_url,
                &source_url,
            ));
        });
        self.lyrics_fetch_rx = Some(rx);
        self.lyrics_fetching = true;
        self.lyrics_fetch_target = target;
        self.toast("Buscando a letra no link…", false);
    }

    /// Inicia a busca da letra pelo link guardado em Fonte/artista do item.
    /// A importação por link funciona apenas com links do Vagalume.
    /// Antes de iniciar, verifica duplicidade pelo link: se outro item já usa
    /// a mesma URL, cancela com aviso (nada é baixado nem alterado).
    pub fn start_lyrics_fetch_for_item(&mut self, index: usize) {
        if self.lyrics_fetching {
            return;
        }
        let Some(url) = self.validated_lyrics_url(index) else {
            return;
        };
        self.spawn_lyrics_fetch(url.clone(), url, index);
    }

    /// Recebe uma letra obtida (HTTP ou clipboard do WebView), repetindo a
    /// verificação de duplicidade por link, título e conteúdo, e a deixa
    /// aguardando confirmação.
    pub fn complete_lyrics_fetch(&mut self, fetched: crate::lyrics_import::FetchedLyrics) {
        let item_index = self
            .lyrics_fetch_target
            .min(self.library.items.len().saturating_sub(1));
        let duplicate = crate::library::find_duplicate_item(
            &self.library.items,
            Some(item_index),
            &fetched.source_url,
            &fetched.title,
            &fetched.lyrics,
        )
        .map(|(dup_index, reason)| {
            let dup_title = self
                .library
                .items
                .get(dup_index)
                .map(|i| i.title.trim().to_string())
                .unwrap_or_default();
            format!(
                "Já existe o item \u{201c}{}\u{201d} com o mesmo {} — aplicar mesmo assim pode duplicar a biblioteca.",
                if dup_title.is_empty() { "(sem título)" } else { &dup_title },
                reason
            )
        });
        self.pending_lyrics = Some(PendingLyricsImport {
            fetched,
            item_index,
            duplicate,
        });
    }

    /// Consulta o resultado da busca HTTP em andamento (chamar a cada quadro).
    pub fn poll_lyrics_fetch(&mut self) {
        use std::sync::mpsc::TryRecvError;
        let Some(rx) = self.lyrics_fetch_rx.as_ref() else {
            return;
        };
        match rx.try_recv() {
            Ok(Ok(fetched)) => {
                self.lyrics_fetch_rx = None;
                self.lyrics_fetching = false;
                self.complete_lyrics_fetch(fetched);
            }
            Ok(Err(err)) => {
                self.lyrics_fetch_rx = None;
                self.lyrics_fetching = false;
                self.toast(err, true);
            }
            Err(TryRecvError::Empty) => {}
            Err(TryRecvError::Disconnected) => {
                self.lyrics_fetch_rx = None;
                self.lyrics_fetching = false;
                self.toast("A busca da letra foi interrompida.", true);
            }
        }
    }

    /// Verifica em segundo plano se há versão mais nova no GitHub Releases.
    pub fn check_for_updates(&mut self) {
        if self.update_check_rx.is_some() || self.update_download_rx.is_some() {
            return;
        }
        let (tx, rx) = std::sync::mpsc::channel();
        std::thread::spawn(move || {
            let _ = tx.send(crate::updater::check_latest());
        });
        self.update_check_rx = Some(rx);
    }

    /// Baixa a atualização disponível (instalador ou executável) em segundo plano.
    pub fn start_update_download(&mut self) {
        let Some(info) = self.available_update.clone() else {
            return;
        };
        if self.update_download_rx.is_some() {
            return;
        }
        let (tx, rx) = std::sync::mpsc::channel();
        std::thread::spawn(move || {
            let _ = tx.send(crate::updater::download_update(&info));
        });
        self.update_download_rx = Some(rx);
    }

    /// Recebe os resultados da verificação/download de atualização.
    pub fn poll_updates(&mut self) {
        use std::sync::mpsc::TryRecvError;
        if let Some(rx) = self.update_check_rx.as_ref() {
            match rx.try_recv() {
                Ok(Ok(Some(info))) => {
                    self.update_check_rx = None;
                    self.available_update = Some(info.clone());
                    self.toast(
                        format!(
                            "Nova versão {} do Catholic Lyrics disponível (veja em Configurações).",
                            info.version
                        ),
                        false,
                    );
                }
                Ok(Ok(None)) => {
                    self.update_check_rx = None;
                }
                Ok(Err(err)) => {
                    self.update_check_rx = None;
                    self.toast(err, true);
                }
                Err(TryRecvError::Empty) => {}
                Err(TryRecvError::Disconnected) => {
                    self.update_check_rx = None;
                }
            }
        }
        let mut downloaded: Option<Result<(PathBuf, bool), String>> = None;
        if let Some(rx) = self.update_download_rx.as_ref() {
            match rx.try_recv() {
                Ok(result) => {
                    self.update_download_rx = None;
                    downloaded = Some(result);
                }
                Err(TryRecvError::Empty) => {}
                Err(TryRecvError::Disconnected) => {
                    self.update_download_rx = None;
                    self.toast("O download da atualização foi interrompido.", true);
                }
            }
        }
        if let Some(result) = downloaded {
            match result {
                Ok((path, is_installer)) => {
                    if let Err(err) = crate::updater::launch_update_and_exit(&path, is_installer) {
                        self.toast(err, true);
                    }
                    // No Windows, launch_update_and_exit encerra o aplicativo.
                }
                Err(err) => self.toast(err, true),
            }
        }
    }

    /// Aplica a letra confirmada no item: título, conteúdo e
    /// Fonte/artista combinados como "URL · Artista".
    pub fn apply_pending_lyrics(&mut self) {
        let Some(pending) = self.pending_lyrics.take() else {
            return;
        };
        let (title, block_count) = {
            let Some(item) = self.library.items.get_mut(pending.item_index) else {
                self.toast("O item da biblioteca não existe mais.", true);
                return;
            };
            if !pending.fetched.title.trim().is_empty() {
                item.title = pending.fetched.title.trim().to_string();
            }
            item.content = pending.fetched.lyrics.clone();
            item.source = if pending.fetched.artist.trim().is_empty() {
                pending.fetched.source_url.clone()
            } else {
                format!(
                    "{} · {}",
                    pending.fetched.source_url,
                    pending.fetched.artist.trim()
                )
            };
            (
                item.title.clone(),
                crate::library::split_content_blocks(&item.content).len(),
            )
        };
        self.library_dirty = true;
        self.toast(
            format!("Letra importada: “{title}” ({block_count} bloco(s))."),
            false,
        );
    }

    /// Descarta a letra baixada sem alterar o item.
    pub fn cancel_pending_lyrics(&mut self) {
        self.pending_lyrics = None;
    }

    /// Insere um item da biblioteca na apresenta??o como slide(s).
    /// Para m?sicas/ora??es longas, divide por blocos em branco.
    pub fn insert_library_item_into_presentation(&mut self, index: usize) {
        let blocks = self
            .library
            .items
            .get(index)
            .map(|item| split_content_blocks(&item.content));
        let Some(blocks) = blocks else {
            self.toast("Selecione um item da biblioteca.", true);
            return;
        };
        self.insert_library_item_into_presentation_with_blocks(index, blocks);
    }

    /// Insere blocos já ajustados de um item da biblioteca na apresentação.
    /// O conteúdo original do item permanece intacto.
    pub fn insert_library_item_into_presentation_with_blocks(
        &mut self,
        index: usize,
        blocks: Vec<String>,
    ) {
        let Some(item) = self.library.items.get(index).cloned() else {
            self.toast("Selecione um item da biblioteca.", true);
            return;
        };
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

        // A música/oração entra sempre no fim da playlist (ordem de projeção),
        // nunca após o slide selecionado — senão quebra os grupos já inseridos.
        let mut insert_at = self.presentation.slides.len();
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
            if let Some(relative) = crate::library::image_block_path(&block) {
                slide.image_path = crate::library::resolve_library_image_path(relative)
                    .to_string_lossy()
                    .to_string();
            } else {
                slide.body = block;
            }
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
    /// (sem limite fixo de 50 — a lista da Biblioteca mostra os 200+ arquivos),
    /// aplicando também o grupo ativo.
    pub fn library_search_results(&self) -> Vec<usize> {
        self.library
            .search(&self.library_query)
            .into_iter()
            .filter(|&index| {
                self.library
                    .items
                    .get(index)
                    .is_some_and(|item| self.library_group.matches(item))
            })
            .collect()
    }

    pub fn library_search_results_for_kind(&self, kind: &LibraryKind) -> Vec<usize> {
        self.library
            .search_with_filters(&self.library_query, kind, self.library_group)
    }

    pub fn ensure_library_selection_for_kind(&mut self) {
        let indices = self.library_search_results_for_kind(&self.library_kind);
        if indices.is_empty() {
            return;
        }
        if !indices.contains(&self.library_selected) {
            self.library_selected = indices[0];
        }
    }

    pub fn missa_files(&mut self) -> Vec<PathBuf> {
        // Pasta oficial: `biblioteca/missas/` ao lado do executável.
        // (A antiga `missas/` da raiz não é mais criada nem consultada.)
        let mut roots = vec![crate::library::default_library_base_dir().join("missas")];
        if let Some(path) = &self.file_path
            && let Some(parent) = path.parent()
        {
            roots.push(parent.join("missas"));
        }
        roots.sort();
        roots.dedup();

        // Cache com validade curta (antes: varredura recursiva em todo frame).
        if let Some((cached_roots, when, cached_files)) = &self.missas_cache {
            if *cached_roots == roots && when.elapsed() < std::time::Duration::from_secs(10) {
                return cached_files.clone();
            }
        }

        fn collect(dir: &Path, out: &mut Vec<PathBuf>) {
            let Ok(entries) = std::fs::read_dir(dir) else {
                return;
            };
            for entry in entries.flatten() {
                let path = entry.path();
                if path.is_dir() {
                    // Pastas de slides (PNGs) nunca contêm JSON de missa: não descer.
                    let is_slides_dir = path
                        .file_name()
                        .and_then(|n| n.to_str())
                        .is_some_and(|n| n.ends_with("_slides"));
                    if !is_slides_dir {
                        collect(&path, out);
                    }
                } else if path
                    .extension()
                    .and_then(|ext| ext.to_str())
                    .is_some_and(|ext| ext.eq_ignore_ascii_case("json"))
                {
                    out.push(path);
                }
            }
        }

        let roots_key = roots.clone();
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
        let result = files;
        self.missas_cache = Some((roots_key, std::time::Instant::now(), result.clone()));
        result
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
    fn ui(&mut self, ui: &mut egui::Ui, frame: &mut eframe::Frame) {
        let ctx = ui.ctx().clone();
        // Verifica a cada segundo quantas telas do app estão abertas em paralelo.
        let needs_check = self
            .parallel_screens_checked
            .is_none_or(|checked| checked.elapsed() >= Duration::from_secs(1));
        if needs_check {
            self.refresh_parallel_screens();
        }
        // No modo apresentador, a janela de controle perde os botões
        // minimizar/maximizar/fechar da barra de título (evita fechar por
        // engano durante a celebração); o botão físico “Fechar janela” fica
        // abaixo das anotações. Ao voltar ao editor, os botões retornam.
        let presenting = self.mode == Mode::Presenter;
        if presenting != self.presenter_titlebar_locked {
            self.presenter_titlebar_locked = presenting;
            self.apply_presenter_titlebar_lock(frame, presenting);
            ctx.send_viewport_cmd(egui::ViewportCommand::Title(
                if presenting {
                    "Catholic Lyrics · Apresentador"
                } else {
                    "Catholic Lyrics"
                }
                .to_string(),
            ));
        }
        self.handle_dropped_files(&ctx);
        self.poll_background_jobs(&ctx);
        match self.mode {
            Mode::Editor => crate::editor::show_editor(self, ui),
            Mode::Presenter => crate::presenter::show_presenter(self, ui),
            Mode::Avisos | Mode::ImagemRelogio => crate::avisos::show_operator(self, ui),
            Mode::Sorteio | Mode::Bingo => crate::sorteio::show_operator(self, ui),
        }
        self.show_toast(&ctx);
    }

    fn on_exit(&mut self) {
        if let Some(path) = self.instance_role_file.take() {
            crate::instances::unregister_instance(&path);
        }
    }
}

/// Remove (ou restaura) os botões minimizar, maximizar e fechar da barra de
/// título da janela principal no Windows, mantendo a barra e o arrasto.
#[cfg(windows)]
fn remove_window_titlebar_buttons(hwnd: *mut std::ffi::c_void) -> Option<isize> {
    const GWL_STYLE: i32 = -16;
    const WS_SYSMENU: isize = 0x0008_0000;
    const WS_MINIMIZEBOX: isize = 0x0002_0000;
    const WS_MAXIMIZEBOX: isize = 0x0001_0000;
    const SWP_NOSIZE: u32 = 0x0001;
    const SWP_NOMOVE: u32 = 0x0002;
    const SWP_NOZORDER: u32 = 0x0004;
    const SWP_NOACTIVATE: u32 = 0x0010;
    const SWP_FRAMECHANGED: u32 = 0x0020;

    // SAFETY: `hwnd` é a janela raiz válida entregue pelo eframe/winit.
    unsafe {
        let style = GetWindowLongW(hwnd, GWL_STYLE) as isize;
        let new_style = style & !(WS_SYSMENU | WS_MINIMIZEBOX | WS_MAXIMIZEBOX);
        SetWindowLongW(hwnd, GWL_STYLE, new_style as i32);
        SetWindowPos(
            hwnd,
            std::ptr::null_mut(),
            0,
            0,
            0,
            0,
            SWP_NOMOVE | SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE | SWP_FRAMECHANGED,
        );
        Some(style)
    }
}

/// Restaura o estilo original da janela (botões minimizar/maximizar/fechar).
#[cfg(windows)]
fn restore_window_titlebar_buttons(hwnd: *mut std::ffi::c_void, original_style: isize) {
    const GWL_STYLE: i32 = -16;
    const SWP_NOSIZE: u32 = 0x0001;
    const SWP_NOMOVE: u32 = 0x0002;
    const SWP_NOZORDER: u32 = 0x0004;
    const SWP_NOACTIVATE: u32 = 0x0010;
    const SWP_FRAMECHANGED: u32 = 0x0020;

    // SAFETY: `hwnd` é a janela raiz válida entregue pelo eframe/winit.
    unsafe {
        SetWindowLongW(hwnd, GWL_STYLE, original_style as i32);
        SetWindowPos(
            hwnd,
            std::ptr::null_mut(),
            0,
            0,
            0,
            0,
            SWP_NOMOVE | SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE | SWP_FRAMECHANGED,
        );
    }
}

#[cfg(windows)]
#[link(name = "user32")]
unsafe extern "system" {
    fn GetWindowLongW(h_wnd: *mut std::ffi::c_void, n_index: i32) -> i32;
    fn SetWindowLongW(h_wnd: *mut std::ffi::c_void, n_index: i32, dw_new_long: i32) -> i32;
    fn SetWindowPos(
        h_wnd: *mut std::ffi::c_void,
        h_wnd_insert_after: *mut std::ffi::c_void,
        x: i32,
        y: i32,
        cx: i32,
        cy: i32,
        u_flags: u32,
    ) -> i32;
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
    // Contraste (WCAG AA 4.5:1): o texto padrão do egui (#8C8C8C) fica em 5.27:1
    // sobre o painel, mas o “weak” (#545454) ficava em 2.34:1. Tokens ajustados:
    // texto principal #C8CDD6 (11.11:1) e fraco #9A9FA8 (6.67:1).
    visuals.override_text_color = Some(egui::Color32::from_rgb(0xC8, 0xCD, 0xD6));
    visuals.weak_text_color = Some(egui::Color32::from_rgb(0x9A, 0x9F, 0xA8));
    ctx.set_visuals_of(theme, visuals);

    let mut style = (*ctx.style_of(theme)).clone();
    style.spacing.item_spacing = egui::vec2(10.0, 8.0);
    style.spacing.button_padding = egui::vec2(12.0, 6.0);
    style.spacing.window_margin = egui::Margin::same(12);
    // Cantos levemente arredondados (visual moderno, sem exagero).
    let r = egui::CornerRadius::same(6);
    style.visuals.widgets.noninteractive.corner_radius = r;
    style.visuals.widgets.inactive.corner_radius = r;
    style.visuals.widgets.hovered.corner_radius = r;
    style.visuals.widgets.active.corner_radius = r;
    style.visuals.widgets.open.corner_radius = r;
    style.visuals.window_corner_radius = egui::CornerRadius::same(10);
    style.visuals.menu_corner_radius = egui::CornerRadius::same(8);
    // Seleção/acento âmbar consistente.
    style.visuals.selection.bg_fill = egui::Color32::from_rgb(0x92, 0x43, 0x07);
    style.visuals.selection.stroke = egui::Stroke::new(1.0, egui::Color32::from_rgb(0xF5, 0x9E, 0x0B));
    style.visuals.widgets.hovered.bg_stroke = egui::Stroke::new(1.0, egui::Color32::from_rgb(0xF5, 0x9E, 0x0B));
    ctx.set_style_of(theme, style);

    install_slide_fonts(ctx);
}

/// Registra as famílias serifadas usadas no tema Missal (estilo PowerPoint),
/// a partir de fontes do sistema. Se não encontrar, cai na fonte padrão.
fn install_slide_fonts(ctx: &egui::Context) {
    use std::sync::Arc;

    use egui::{FontData, FontDefinitions, FontFamily};

    use crate::render::{
        FONT_BODY, FONT_BODY_BOLD, FONT_BODY_BOLD_ITALIC, FONT_SERIF, FONT_SERIF_BOLD,
        FONT_SERIF_BOLD_ITALIC, FONT_SERIF_ITALIC, FONT_TITLE,
    };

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

    // Título do slide: Times New Roman. Conteúdo: Arial (regular/negrito/negrito itálico).
    let title_bytes = load(&[
        r"C:\Windows\Fonts\times.ttf",
        "/usr/share/fonts/truetype/liberation/LiberationSerif-Regular.ttf",
        "/usr/share/fonts/truetype/dejavu/DejaVuSerif.ttf",
    ]);
    let body_bytes = load(&[
        r"C:\Windows\Fonts\arial.ttf",
        "/usr/share/fonts/truetype/liberation/LiberationSans-Regular.ttf",
        "/usr/share/fonts/truetype/dejavu/DejaVuSans.ttf",
    ]);
    let body_bold_bytes = load(&[
        r"C:\Windows\Fonts\arialbd.ttf",
        "/usr/share/fonts/truetype/liberation/LiberationSans-Bold.ttf",
        "/usr/share/fonts/truetype/dejavu/DejaVuSans-Bold.ttf",
    ]);
    let body_bold_italic_bytes = load(&[
        r"C:\Windows\Fonts\arialbi.ttf",
        "/usr/share/fonts/truetype/liberation/LiberationSans-BoldItalic.ttf",
        "/usr/share/fonts/truetype/dejavu/DejaVuSans-BoldItalic.ttf",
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
    let base_chain = add_family(&mut fonts, FONT_SERIF, serif_bytes, fallback.clone());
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
        base_chain.clone(),
    );

    // Famílias do slide: título em Times New Roman, conteúdo em Arial.
    add_family(&mut fonts, FONT_TITLE, title_bytes, fallback.clone());
    let body_chain = add_family(&mut fonts, FONT_BODY, body_bytes, fallback.clone());
    add_family(
        &mut fonts,
        FONT_BODY_BOLD,
        body_bold_bytes,
        body_chain.clone(),
    );
    add_family(
        &mut fonts,
        FONT_BODY_BOLD_ITALIC,
        body_bold_italic_bytes,
        body_chain,
    );

    // Ícones Phosphor (usados na UI: seletor de posição do relógio, etc.).
    egui_phosphor::add_to_fonts(&mut fonts, egui_phosphor::Variant::Regular);

    ctx.set_fonts(fonts);
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use crate::model::SlideKind;

    /// Cria um estado de aplicação sem GUI para testar as ações de alto nível.
    pub(crate) fn app_fixture() -> CatholicLyricsApp {
        CatholicLyricsApp {
            presentation: Presentation::demo(),
            file_path: None,
            dirty: false,
            mode: Mode::Editor,
            selected_slide: 0,
            selected_slides: BTreeSet::new(),
            selection_anchor: 0,
            library_export: None,
            lyrics_fetch_rx: None,
            update_check_rx: None,
            update_download_rx: None,
            available_update: None,
            lyrics_fetching: false,
            pending_lyrics: None,
            app_role: crate::instances::AppRole::Editor,
            instance_role_file: None,
            presenter_isolated: false,
            presenter_priority: false,
            presenter_stage_focused: false,
            last_presenter_launch: None,
            avisos_isolated: false,
            last_waiting_launch: None,
            presenter_titlebar_locked: false,
            presenter_titlebar_original_style: None,
            parallel_screens: 1,
            parallel_screens_checked: None,
            parallel_screens_warned: false,
            clock_slide_index: 0,
            clock_last_advance: None,
            lyrics_fetch_target: 0,
            preview_option: None,
            presenter: PresenterState::start(&Presentation::default(), 0),
            pending_issues: None,
            show_help: false,
            toast: None,
            pending_action: None,
            pending_stage_action: None,
            pending_backup_restore: None,
            busy_message: None,
            missas_cache: None,
            preview_cache: None,
            backup_job: None,
            restore_job: None,
            structure: StructurePreset::Padrao,
            library: Library::new_empty(),
            library_path: None,
            library_dirty: false,
            library_selected: 0,
            library_selected_block: None,
            library_preview_scope: LibraryPreviewScope::default(),
            library_query: String::new(),
            library_kind: LibraryKind::musica(),
            library_kinds: LibraryKind::default_all(),
            library_kinds_path: PathBuf::from("tipos-test.json"),
            new_library_kind_input: String::new(),
            library_kind_error: None,
            library_group: crate::library::LibraryGroup::default(),
            insert_plan: None,
            insert_blocks_open: false,
            show_library: false,
            editor_tab: EditorTab::default(),
            presentation_history: Vec::new(),
            usage_events: Vec::new(),
            avisos: crate::avisos::AvisosDeck::default(),
            avisos_path: PathBuf::from("avisos-test.json"),
            avisos_selected: None,
            avisos_player: crate::avisos::AvisosPlayer::default(),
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
    fn request_stage_action_executes_when_idle() {
        let mut app = app_fixture();
        assert_eq!(app.mode, Mode::Editor);
        assert!(!app.module_stage_open);
        app.request_stage_action(StageAction::Avisos);
        assert_eq!(app.mode, Mode::Avisos);
        assert!(app.pending_stage_action.is_none());
    }

    #[test]
    fn request_stage_action_sets_pending_when_busy() {
        let mut app = app_fixture();
        app.mode = Mode::Avisos;
        app.module_stage_open = true;
        app.request_stage_action(StageAction::Sorteio);
        assert_eq!(app.pending_stage_action, Some(StageAction::Sorteio));
        assert_eq!(app.mode, Mode::Avisos);
    }

    #[test]
    fn resolve_stage_action_confirm_executes() {
        let mut app = app_fixture();
        app.mode = Mode::Avisos;
        app.pending_stage_action = Some(StageAction::Sorteio);
        app.resolve_stage_action(true);
        assert_eq!(app.mode, Mode::Sorteio);
        assert!(app.pending_stage_action.is_none());
    }

    #[test]
    fn resolve_stage_action_cancel_clears_without_executing() {
        let mut app = app_fixture();
        app.mode = Mode::Avisos;
        app.pending_stage_action = Some(StageAction::Sorteio);
        app.resolve_stage_action(false);
        assert_eq!(app.mode, Mode::Avisos);
        assert!(app.pending_stage_action.is_none());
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
    fn move_slide_block_to_reorders_group_as_a_whole() {
        let mut app = app_fixture();
        app.presentation.slides.clear();
        for (i, title) in ["A", "", "B", "", "C"].into_iter().enumerate() {
            let mut slide = Slide::new_normal(i as u64 + 1);
            slide.title = title.into();
            slide.body = format!("bloco {i}");
            app.presentation.slides.push(slide);
        }
        // Move o grupo A (0..=1) para depois do grupo B (fronteira 4).
        assert!(app.move_slide_block_to(0, 1, 4));
        let bodies: Vec<&str> = app
            .presentation
            .slides
            .iter()
            .map(|s| s.body.as_str())
            .collect();
        assert_eq!(
            bodies,
            vec!["bloco 2", "bloco 3", "bloco 0", "bloco 1", "bloco 4"]
        );
        assert_eq!(app.selected_slide, 2);
        assert!(app.dirty);
        // Soltar dentro do próprio bloco ou na mesma posição não muda nada.
        assert!(!app.move_slide_block_to(0, 1, 1));
        assert!(!app.move_slide_block_to(4, 4, 5));
        // Move o grupo A de volta para o início.
        assert!(app.move_slide_block_to(2, 3, 0));
        let bodies: Vec<&str> = app
            .presentation
            .slides
            .iter()
            .map(|s| s.body.as_str())
            .collect();
        assert_eq!(
            bodies,
            vec!["bloco 0", "bloco 1", "bloco 2", "bloco 3", "bloco 4"]
        );
    }

    #[test]
    fn move_slide_moves_image_group_as_a_whole() {
        let mut app = app_fixture();
        app.presentation.slides.clear();
        let mut primeiro = Slide::new_normal(1);
        primeiro.body = "antes".into();
        app.presentation.slides.push(primeiro);
        for (i, image) in ["Slide1.PNG", "Slide2.PNG"].into_iter().enumerate() {
            let mut slide = Slide::new_normal(i as u64 + 2);
            slide.title = if i == 0 {
                "Profissão de Fé".into()
            } else {
                String::new()
            };
            slide.section = "Ritos Iniciais".into();
            slide.image_path = format!(r"C:\bib\imagens\profissao\{image}");
            app.presentation.slides.push(slide);
        }
        let mut ultimo = Slide::new_normal(4);
        ultimo.body = "depois".into();
        app.presentation.slides.push(ultimo);

        // Seleciona a 2ª imagem do grupo e sobe: o grupo inteiro sobe junto.
        app.selected_slide = 2;
        app.move_slide(-1);
        let titles: Vec<String> = app
            .presentation
            .slides
            .iter()
            .map(|s| {
                if s.body.is_empty() {
                    format!("img:{}", s.title)
                } else {
                    s.body.clone()
                }
            })
            .collect();
        assert_eq!(
            titles,
            vec!["img:Profissão de Fé", "img:", "antes", "depois"]
        );
        assert_eq!(app.selected_slide, 1);
    }

    #[test]
    fn lyrics_fetch_blocks_duplicate_url_and_apply_combines_source() {
        let mut app = app_fixture();
        app.library.items.clear();
        let mut existing = crate::library::LibraryItem::new(1, LibraryKind::musica());
        existing.title = "Glória a Deus".into();
        existing.source = "https://www.vagalume.com.br/catolicas/gloria.html".into();
        app.library.add_item(existing);
        let mut novo = crate::library::LibraryItem::new(2, LibraryKind::musica());
        novo.source = "https://www.vagalume.com.br/catolicas/gloria.html/".into();
        app.library.add_item(novo);

        // Mesmo link em outro item: a busca nem começa.
        app.start_lyrics_fetch_for_item(1);
        assert!(!app.lyrics_fetching);
        assert!(app.pending_lyrics.is_none());
        let toast = app.toast.as_ref().unwrap();
        assert!(
            toast.text.contains("já está cadastrado"),
            "toast: {}",
            toast.text
        );
        assert!(
            toast.text.contains("Glória a Deus"),
            "toast: {}",
            toast.text
        );

        // Confirmando uma letra baixada, o item recebe título/letra e
        // Fonte/artista combinados como "URL · Artista".
        app.pending_lyrics = Some(PendingLyricsImport {
            fetched: crate::lyrics_import::FetchedLyrics {
                title: "Ao Teu Encontro".into(),
                artist: "Eliane Ribeiro".into(),
                lyrics: "O meu coração tem sede de amar\n\nVenho ao teu encontro".into(),
                source_url: "https://www.vagalume.com.br/eliane-ribeiro/ao-teu-encontro.html"
                    .into(),
            },
            item_index: 1,
            duplicate: None,
        });
        app.apply_pending_lyrics();
        let item = &app.library.items[1];
        assert_eq!(item.title, "Ao Teu Encontro");
        assert!(item.content.contains("coração tem sede"));
        assert_eq!(
            item.source,
            "https://www.vagalume.com.br/eliane-ribeiro/ao-teu-encontro.html · Eliane Ribeiro"
        );
        assert!(app.library_dirty);
        assert!(app.pending_lyrics.is_none());
    }

    #[test]
    fn immediate_presentation_launches_separate_process_and_keeps_active_presentation() {
        let mut app = app_fixture();
        app.presentation.title = "Missa ativa".into();
        app.dirty = true;
        app.selected_slide = 1;
        let active_before = app.presentation.clone();
        app.library.items.clear();
        let mut item = LibraryItem::new(1, LibraryKind::musica());
        item.title = "A Barca".into();
        item.content = "Tu te abeiraste da praia\n\nSomente queres que eu te siga".into();
        app.library.add_item(item);

        assert!(app.start_immediate_presentation(0));
        // O apresentador abre em outro processo (snapshot); o editor e a
        // apresentação ativa permanecem intactos.
        assert_eq!(app.mode, Mode::Editor);
        assert_eq!(app.presentation, active_before);
        assert_eq!(app.presentation.title, "Missa ativa");
        assert!(app.dirty);
        assert_eq!(app.selected_slide, 1);

        let launch = app
            .last_presenter_launch
            .clone()
            .expect("apresentação imediata deveria abrir o processo do apresentador");
        assert!(launch.immediate);
        assert!(launch.args.contains(&"--isolado".to_string()));
        assert!(launch.args.contains(&"--prioridade".to_string()));
        assert!(
            launch.snapshot.exists(),
            "snapshot deveria ter sido gravado"
        );
        let projected = storage::load_presentation(&launch.snapshot).unwrap();
        assert_eq!(projected.title, "A Barca");
        assert_eq!(projected.slides.len(), 2);
        assert_eq!(projected.slides[0].title, "A Barca");
        assert_eq!(projected.slides[1].title, "");
        assert_eq!(projected.slides[0].body, "Tu te abeiraste da praia");
        let _ = std::fs::remove_file(&launch.snapshot);
    }

    #[test]
    fn parallel_screens_refresh_counts_presentation_processes() {
        let mut app = app_fixture();
        app.parallel_screens = 0;
        app.refresh_parallel_screens();
        // O editor não é uma tela de apresentação: a contagem pode ser 0 ou
        // mais (se houver apresentadores abertos), nunca negativa; e é
        // registrada a verificação.
        assert!(app.parallel_screens <= 10);
        assert!(app.parallel_screens_checked.is_some());
    }

    #[test]
    fn custom_library_kinds_can_be_added_removed_and_restored() {
        let mut app = app_fixture();
        let dir = std::env::temp_dir().join(format!(
            "slides-app-kinds-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        std::fs::create_dir_all(&dir).unwrap();
        app.library_kinds_path = dir.join("tipos.json");
        app.library_kind = LibraryKind::musica();

        let index = app.add_library_kind("Avisos").unwrap();
        assert_eq!(index, 3);
        assert_eq!(app.library_kinds.len(), 4);
        assert!(dir.join("tipos.json").exists());
        assert!(app.add_library_kind("avisos").is_err());
        assert!(app.add_library_kind("   ").is_err());

        // Selecionando o tipo novo e removendo-o, volta para o primeiro tipo.
        app.library_kind = LibraryKind::from_stored("Avisos");
        app.remove_library_kind(3).unwrap();
        assert_eq!(app.library_kinds.len(), 3);
        assert_eq!(app.library_kind, LibraryKind::musica());

        // Restaurar padrão mantém os três tipos padrão.
        app.library_kinds = vec![LibraryKind::musica()];
        app.restore_default_library_kinds().unwrap();
        assert_eq!(app.library_kinds, LibraryKind::default_all());

        let _ = std::fs::remove_dir_all(&dir);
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
    fn library_group_and_favorite_filter_the_results() {
        let mut app = app_fixture();
        app.library.items.clear();
        let mut a = crate::library::LibraryItem::new(1, LibraryKind::musica());
        a.title = "Pão de cada dia".into();
        a.tags = "Entrada".into();
        let mut b = crate::library::LibraryItem::new(2, LibraryKind::musica());
        b.title = "Eu sou o pão da vida".into();
        b.tags = "Comunhão".into();
        app.library.items.push(a);
        app.library.items.push(b);
        app.library_group = crate::library::LibraryGroup::Entrada;
        assert_eq!(
            app.library_search_results_for_kind(&LibraryKind::musica()),
            vec![0]
        );
        app.library_group = crate::library::LibraryGroup::Favorites;
        assert!(app.library_search_results().is_empty());
        app.library_toggle_favorite(1);
        assert!(app.library_dirty);
        assert_eq!(app.library_search_results(), vec![1]);
        app.library_toggle_favorite(1);
        assert!(!app.library.items[1].favorite);
    }

    #[test]
    fn insert_library_item_with_adjusted_blocks_preserves_original() {
        let mut app = app_fixture();
        app.library.items.clear();
        let mut item = crate::library::LibraryItem::new(1, LibraryKind::musica());
        item.title = "Eu sou o pão da vida".into();
        item.content = "Estrofe 1\n\nEstrofe 2\n\nRefrão".into();
        app.library.items.push(item);
        app.presentation.slides.clear();

        let mut plan = crate::library::InsertBlockPlan::for_item(&app.library.items[0]);
        plan.move_down(0);
        plan.toggle_hidden(2);
        app.insert_plan = Some(plan.clone());
        app.insert_blocks_open = true;

        app.insert_library_item_into_presentation_with_blocks(0, plan.visible_blocks());
        let bodies: Vec<&str> = app
            .presentation
            .slides
            .iter()
            .map(|s| s.body.as_str())
            .collect();
        assert_eq!(bodies, vec!["Estrofe 2", "Estrofe 1"]);
        assert_eq!(app.presentation.slides[0].title, "Eu sou o pão da vida");
        assert_eq!(app.presentation.slides[1].title, "");
        assert_eq!(
            app.library.items[0].content,
            "Estrofe 1\n\nEstrofe 2\n\nRefrão"
        );
    }

    #[test]
    fn insert_library_item_image_block_creates_image_slide() {
        let mut app = app_fixture();
        app.library.items.clear();
        let mut item = crate::library::LibraryItem::new(1, LibraryKind::musica());
        item.title = "Símbolo dos Apóstolos".into();
        item.content = crate::library::image_block("imagens/simbolo/Slide1.PNG");
        app.library.items.push(item);
        app.presentation.slides.clear();

        app.insert_library_item_into_presentation(0);

        assert_eq!(app.presentation.slides.len(), 1);
        let slide = &app.presentation.slides[0];
        assert!(slide.body.is_empty());
        let image = Path::new(&slide.image_path);
        assert_eq!(
            image.file_name().and_then(|n| n.to_str()),
            Some("Slide1.PNG")
        );
        assert!(image.to_string_lossy().contains("imagens"));
        assert!(image.to_string_lossy().contains("simbolo"));
    }

    #[test]
    fn save_selected_slides_as_library_item_copies_images_to_new_folder() {
        let root =
            std::env::temp_dir().join(format!("slides-save-images-test-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        let originals = root.join("origem");
        std::fs::create_dir_all(&originals).unwrap();
        let img1 = originals.join("Slide23.PNG");
        let img2 = originals.join("Slide24.PNG");
        std::fs::write(&img1, b"slide-23").unwrap();
        std::fs::write(&img2, b"slide-24").unwrap();

        let mut app = app_fixture();
        app.library.items.clear();
        app.presentation.slides.clear();
        let mut s1 = Slide::new_normal(1);
        s1.image_path = img1.to_string_lossy().to_string();
        let mut s2 = Slide::new_normal(2);
        s2.image_path = img2.to_string_lossy().to_string();
        app.presentation.slides.push(s1);
        app.presentation.slides.push(s2);

        let base = root.join("biblioteca");
        let path = app
            .save_selected_slides_as_library_item_in(
                &base,
                &[0, 1],
                LibraryKind::oracao(),
                "Símbolo dos Apóstolos",
            )
            .unwrap();
        assert!(path.exists());
        assert_eq!(
            path.parent()
                .and_then(Path::file_name)
                .and_then(|n| n.to_str()),
            Some("oracoes")
        );
        assert_eq!(app.library.items.len(), 1);
        let blocks = crate::library::split_content_blocks(&app.library.items[0].content);
        assert_eq!(blocks.len(), 2);
        let rel1 = crate::library::image_block_path(&blocks[0]).unwrap();
        let rel2 = crate::library::image_block_path(&blocks[1]).unwrap();
        let slug = crate::storage::slugify("Símbolo dos Apóstolos");
        let folder_prefix = format!("imagens/{slug}/");
        assert!(rel1.starts_with(&folder_prefix));
        assert!(rel2.starts_with(&folder_prefix));
        assert_eq!(std::fs::read(base.join(rel1)).unwrap(), b"slide-23");
        assert_eq!(std::fs::read(base.join(rel2)).unwrap(), b"slide-24");

        // O JSON salvo também referencia as imagens copiadas.
        let saved_json: crate::library::LibraryItem =
            serde_json::from_str(&std::fs::read_to_string(&path).unwrap()).unwrap();
        assert_eq!(saved_json.content, app.library.items[0].content);

        // Novo salvamento com o mesmo título cria outra pasta e outro JSON.
        let path2 = app
            .save_selected_slides_as_library_item_in(
                &base,
                &[0],
                LibraryKind::oracao(),
                "Símbolo dos Apóstolos",
            )
            .unwrap();
        assert_ne!(path, path2);
        assert!(path2.exists());
        assert!(base.join(format!("imagens/{slug}-2")).is_dir());

        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn library_item_image_limit_is_40() {
        let root =
            std::env::temp_dir().join(format!("slides-image-limit-test-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        let originals = root.join("origem");
        std::fs::create_dir_all(&originals).unwrap();
        let mut app = app_fixture();
        app.library.items.clear();
        app.presentation.slides.clear();
        for i in 1..=41usize {
            let img = originals.join(format!("Slide{i}.PNG"));
            std::fs::write(&img, format!("img-{i}")).unwrap();
            let mut slide = Slide::new_normal(i as u64);
            slide.image_path = img.to_string_lossy().to_string();
            app.presentation.slides.push(slide);
        }

        let base = root.join("biblioteca");
        let indices: Vec<usize> = (0..40).collect();
        let path = app
            .save_selected_slides_as_library_item_in(
                &base,
                &indices,
                LibraryKind::musica(),
                "Quarenta",
            )
            .unwrap();
        assert!(path.exists());
        let blocks = crate::library::split_content_blocks(&app.library.items[0].content);
        assert_eq!(blocks.len(), 40);
        assert!(
            blocks
                .iter()
                .all(|b| crate::library::image_block_path(b).is_some())
        );
        let folder = base
            .join("imagens")
            .join(crate::storage::slugify("Quarenta"));
        assert_eq!(std::fs::read_dir(&folder).unwrap().count(), 40);

        // Acima de 40 imagens o salvamento é recusado sem criar pasta.
        let all: Vec<usize> = (0..41).collect();
        let err = app
            .save_selected_slides_as_library_item_in(
                &base,
                &all,
                LibraryKind::musica(),
                "Quarenta e uma",
            )
            .unwrap_err();
        assert!(err.contains("40"));
        assert!(
            !base
                .join("imagens")
                .join(crate::storage::slugify("Quarenta e uma"))
                .exists()
        );

        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn save_as_missa_writes_json_under_library_missas_without_overwriting() {
        let root =
            std::env::temp_dir().join(format!("slides-save-missa-test-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        let base = root.join("biblioteca");

        let mut app = app_fixture();
        app.presentation.title = "Sagrada Família - 27 de Dezembro".into();
        let first = app.save_as_missa_in(&base).unwrap();
        assert!(first.exists());
        let text = first.to_string_lossy().replace('\\', "/");
        assert!(text.contains("/biblioteca/missas/"), "caminho: {text}");
        assert!(text.ends_with(".json"), "caminho: {text}");
        let loaded = crate::storage::load_presentation(&first).unwrap();
        assert_eq!(loaded.title, app.presentation.title);
        assert_eq!(app.file_path.as_deref(), Some(first.as_path()));

        // Segundo salvamento com o mesmo título não sobrescreve o primeiro.
        let second = app.save_as_missa_in(&base).unwrap();
        assert_ne!(first, second);
        assert!(second.exists());

        // Playlist vazia é recusada.
        app.presentation.slides.clear();
        assert!(app.save_as_missa_in(&base).is_err());

        let _ = std::fs::remove_dir_all(&root);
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
    fn record_history_also_records_library_usage() {
        let mut app = app_fixture();
        app.library.items.push(crate::library::LibraryItem {
            id: 7,
            title: "Eu sou o pão da vida".into(),
            kind: crate::library::LibraryKind::musica(),
            ..crate::library::LibraryItem::default()
        });
        app.presentation.slides.clear();
        for title in ["Eu sou o pão da vida", "", ""] {
            let mut slide = crate::model::Slide::new_normal(1);
            slide.title = title.into();
            app.presentation.slides.push(slide);
        }
        app.record_history();
        assert_eq!(app.usage_events.len(), 1);
        assert_eq!(app.usage_events[0].item, "Eu sou o pão da vida");
        assert_eq!(app.usage_events[0].kind, "Músicas");
        assert!(!app.usage_events[0].presented_at.is_empty());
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
    fn request_present_launches_separate_presenter_when_valid() {
        let mut app = app_fixture();
        app.selected_slide = 2;
        let presentation_before = app.presentation.clone();
        app.request_present();
        // O editor não entra no modo apresentador: abre o processo separado.
        assert_eq!(app.mode, Mode::Editor);
        assert_eq!(app.presentation, presentation_before);
        assert!(app.pending_issues.is_none());
        let launch = app
            .last_presenter_launch
            .clone()
            .expect("deveria abrir o apresentador");
        assert!(!launch.immediate);
        assert!(launch.args.contains(&"--isolado".to_string()));
        assert!(!launch.args.contains(&"--prioridade".to_string()));
        assert!(
            launch.args.contains(&"2".to_string()),
            "slide inicial: {:?}",
            launch.args
        );
        assert!(launch.snapshot.exists());
        let projected = storage::load_presentation(&launch.snapshot).unwrap();
        assert_eq!(projected, presentation_before);
        let _ = std::fs::remove_file(&launch.snapshot);
    }

    #[test]
    fn request_present_asks_confirmation_when_there_are_issues() {
        let mut app = app_fixture();
        app.presentation.slides.push(Slide::new_normal(99));
        app.request_present();
        assert_eq!(app.mode, Mode::Editor);
        assert!(app.pending_issues.is_some());
        assert!(app.last_presenter_launch.is_none());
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
        app.enter_presenter();
        app.presenter.next(&app.presentation);
        app.presenter.next(&app.presentation);
        assert_eq!(app.presenter.active_index, 3);
        app.exit_presenter();
        assert_eq!(app.mode, Mode::Editor);
        assert_eq!(app.selected_slide, 3);
        assert!(!app.presenter.stage_open);
    }

    #[test]
    fn avisos_starts_stage_and_exit_returns_to_editor() {
        let mut app = app_fixture();

        // Sem itens: abre mesmo assim (tela branca no palco).
        app.start_avisos();
        assert_eq!(app.mode, Mode::Avisos);
        assert_eq!(app.avisos_player.index(), 0);
        app.exit_avisos();
        assert_eq!(app.mode, Mode::Editor);

        app.avisos.items = vec![
            crate::avisos::AvisoItem::text("Primeiro", "Texto 1"),
            crate::avisos::AvisoItem::text("Segundo", "Texto 2"),
        ];
        app.start_avisos();

        assert_eq!(app.mode, Mode::Avisos);
        assert_eq!(app.avisos_player.index(), 0);
    }

    #[test]
    fn image_clock_starts_stage_and_exit_returns_to_editor() {
        let mut app = app_fixture();
        // Sem imagens/slide personalizado: abre mesmo assim (tela branca).
        app.start_image_clock();
        assert_eq!(app.mode, Mode::ImagemRelogio);
        app.exit_avisos();
        assert_eq!(app.mode, Mode::Editor);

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
        let mut item = LibraryItem::new(1, LibraryKind::musica());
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
    fn insert_library_item_appends_to_playlist_end() {
        let mut app = app_fixture();
        app.presentation.slides.clear();
        for (i, body) in ["Abertura", "Salmo", "Ofertório"].into_iter().enumerate() {
            let mut slide = Slide::new_normal(i as u64 + 1);
            slide.body = body.into();
            app.presentation.slides.push(slide);
        }
        // Slide selecionado no meio da playlist (ex.: primeiro slide clicado).
        app.selected_slide = 0;
        app.library.items.clear();
        let mut item = LibraryItem::new(1, LibraryKind::musica());
        item.title = "A Barca".into();
        item.content = "Tu te abeiraste da praia\n\nSomente queres que eu te siga".into();
        app.library.add_item(item);

        app.insert_library_item_into_presentation(0);

        let bodies: Vec<&str> = app
            .presentation
            .slides
            .iter()
            .map(|s| s.body.as_str())
            .collect();
        assert_eq!(
            bodies,
            vec![
                "Abertura",
                "Salmo",
                "Ofertório",
                "Tu te abeiraste da praia",
                "Somente queres que eu te siga"
            ]
        );
        assert_eq!(app.selected_slide, 3);

        // Inserir só um bloco também vai para o fim, sem quebrar a playlist.
        app.insert_library_item_into_presentation_with_blocks(
            0,
            vec!["Somente queres que eu te siga".to_string()],
        );
        let bodies: Vec<&str> = app
            .presentation
            .slides
            .iter()
            .map(|s| s.body.as_str())
            .collect();
        assert_eq!(bodies.len(), 6);
        assert_eq!(bodies[5], "Somente queres que eu te siga");
        assert_eq!(app.selected_slide, 5);
    }

    #[test]
    fn library_search_returns_matching_items() {
        let mut app = app_fixture();
        app.library = Library::new_empty();
        let mut m = LibraryItem::new(1, LibraryKind::musica());
        m.title = "Gloria a Deus Nas Alturas".into();
        m.content = "gl?ria a Deus nas alturas".into();
        app.library.add_item(m);
        let mut o = LibraryItem::new(2, LibraryKind::oracao());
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
            let mut item = LibraryItem::new(i as u64 + 1, LibraryKind::musica());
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
