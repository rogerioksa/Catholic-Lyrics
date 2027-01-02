use std::path::{Path, PathBuf};

use egui::{Align2, Color32, FontId, Rect, StrokeKind, pos2, vec2};
use serde::{Deserialize, Serialize};

/// Conteúdo de um item da apresentação de avisos.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "tipo", content = "conteudo", rename_all = "snake_case")]
pub enum AvisoConteudo {
    Texto(String),
    Imagem(String),
}

/// Um item ordenado da lista de avisos.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct AvisoItem {
    pub titulo: String,
    pub conteudo: AvisoConteudo,
}

impl AvisoItem {
    pub fn text(title: impl Into<String>, text: impl Into<String>) -> Self {
        Self {
            titulo: title.into(),
            conteudo: AvisoConteudo::Texto(text.into()),
        }
    }

    pub fn image(title: impl Into<String>, path: impl Into<String>) -> Self {
        Self {
            titulo: title.into(),
            conteudo: AvisoConteudo::Imagem(path.into()),
        }
    }
}

/// Posição do relógio sobre o conteúdo da apresentação de espera.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ClockPosition {
    TopLeft,
    TopCenter,
    TopRight,
    MiddleLeft,
    Center,
    MiddleRight,
    BottomLeft,
    BottomCenter,
    #[default]
    BottomRight,
}

impl ClockPosition {
    pub const ALL: [ClockPosition; 9] = [
        ClockPosition::TopLeft,
        ClockPosition::TopCenter,
        ClockPosition::TopRight,
        ClockPosition::MiddleLeft,
        ClockPosition::Center,
        ClockPosition::MiddleRight,
        ClockPosition::BottomLeft,
        ClockPosition::BottomCenter,
        ClockPosition::BottomRight,
    ];

    pub fn label(self) -> &'static str {
        match self {
            ClockPosition::TopLeft => "Superior esquerdo",
            ClockPosition::TopCenter => "Superior centro",
            ClockPosition::TopRight => "Superior direito",
            ClockPosition::MiddleLeft => "Meio esquerdo",
            ClockPosition::Center => "Centro",
            ClockPosition::MiddleRight => "Meio direito",
            ClockPosition::BottomLeft => "Inferior esquerdo",
            ClockPosition::BottomCenter => "Inferior centro",
            ClockPosition::BottomRight => "Inferior direito",
        }
    }

    /// Ícone em seta (estilo joystick) para uso no seletor 3x3.
    pub fn icon(self) -> &'static str {
        match self {
            ClockPosition::TopLeft => egui_phosphor::regular::ARROW_UP_LEFT,
            ClockPosition::TopCenter => egui_phosphor::regular::ARROW_UP,
            ClockPosition::TopRight => egui_phosphor::regular::ARROW_UP_RIGHT,
            ClockPosition::MiddleLeft => egui_phosphor::regular::ARROW_LEFT,
            ClockPosition::Center => egui_phosphor::regular::CIRCLE,
            ClockPosition::MiddleRight => egui_phosphor::regular::ARROW_RIGHT,
            ClockPosition::BottomLeft => egui_phosphor::regular::ARROW_DOWN_LEFT,
            ClockPosition::BottomCenter => egui_phosphor::regular::ARROW_DOWN,
            ClockPosition::BottomRight => egui_phosphor::regular::ARROW_DOWN_RIGHT,
        }
    }
}

/// Lista persistida em `biblioteca/avisos.json`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct AvisosDeck {
    pub items: Vec<AvisoItem>,
    /// Campo legado (uma única imagem do relógio). Migrado para `clock_images`.
    pub clock_image_path: Option<String>,
    /// Imagens exibidas pela apresentação de espera (com o relógio por cima).
    pub clock_images: Vec<String>,
    /// Título do slide personalizado da apresentação de espera (opcional).
    pub clock_slide_title: String,
    /// Texto do slide personalizado da apresentação de espera (opcional).
    pub clock_slide_text: String,
    /// Se a apresentação de espera troca de imagem automaticamente.
    pub clock_auto_advance: bool,
    /// Intervalo (segundos) entre trocas automáticas.
    pub clock_interval_secs: u32,
    /// Se o relógio é exibido sobre a apresentação de espera (opcional).
    /// Exibir as imagens na apresentação de espera.
    pub clock_show_images: bool,
    /// Exibir o slide personalizado (texto/título) na apresentação de espera.
    pub clock_show_custom_slide: bool,
    /// Se o relógio é exibido sobre a apresentação de espera (opcional).
    pub clock_enabled: bool,
    /// Posição do relógio na tela.
    pub clock_position: ClockPosition,
    /// Tamanho da fonte do relógio (px).
    pub clock_font_size: u32,
    /// Cor do texto do relógio ([r, g, b]).
    pub clock_color: [u8; 3],
}

impl Default for AvisosDeck {
    fn default() -> Self {
        Self {
            items: Vec::new(),
            clock_image_path: None,
            clock_images: Vec::new(),
            clock_slide_title: String::new(),
            clock_slide_text: String::new(),
            clock_auto_advance: true,
            clock_interval_secs: 10,
            clock_show_images: true,
            clock_show_custom_slide: true,
            clock_enabled: true,
            clock_position: ClockPosition::BottomRight,
            clock_font_size: 96,
            clock_color: [255, 255, 255],
        }
    }
}

/// Um slide da apresentação de espera (Imagem + Relógio).
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ClockSlide {
    /// Imagem exibida em tela cheia com o relógio por cima.
    Image(String),
    /// Slide personalizado de texto livre com o relógio.
    Custom { title: String, text: String },
}

impl AvisosDeck {
    /// Slides da apresentação de espera, na ordem: imagens e, ao final,
    /// o slide personalizado (se houver título ou texto).
        pub fn clock_slides(&self) -> Vec<ClockSlide> {
        let mut slides = Vec::new();
        if self.clock_show_images {
            for image in &self.clock_images {
                if !image.trim().is_empty() {
                    slides.push(ClockSlide::Image(image.clone()));
                }
            }
            if self.clock_images.is_empty()
                && let Some(image) = self.clock_image_path.as_deref()
                && !image.trim().is_empty()
            {
                slides.push(ClockSlide::Image(image.to_string()));
            }
        }
        if self.clock_show_custom_slide
            && (!self.clock_slide_title.trim().is_empty() || !self.clock_slide_text.trim().is_empty())
        {
            slides.push(ClockSlide::Custom {
                title: self.clock_slide_title.clone(),
                text: self.clock_slide_text.clone(),
            });
        }
        slides
    }

    /// Migra o campo legado `clock_image_path` para `clock_images`.
    pub fn normalize_clock_images(&mut self) {
        if self.clock_images.is_empty()
            && let Some(path) = self.clock_image_path.take()
            && !path.trim().is_empty()
        {
            self.clock_images.push(path);
        }
    }

    pub fn load(path: &Path) -> Result<Self, String> {
        if !path.exists() {
            return Ok(Self::default());
        }
        let json = std::fs::read_to_string(path)
            .map_err(|error| format!("Não foi possível ler {}: {error}", path.display()))?;
        // Arquivos antigos com itens de vídeo/YouTube (removidos): descarta só
        // esses itens, preservando o restante do deck.
        let mut value: serde_json::Value = serde_json::from_str(&json)
            .map_err(|error| format!("Arquivo de avisos inválido {}: {error}", path.display()))?;
        if let Some(items) = value
            .get_mut("items")
            .and_then(|items| items.as_array_mut())
        {
            items.retain(|item| {
                matches!(
                    item.get("conteudo")
                        .and_then(|conteudo| conteudo.get("tipo"))
                        .and_then(|tipo| tipo.as_str()),
                    Some("texto") | Some("imagem")
                )
            });
        }
        let mut deck: Self = serde_json::from_value(value)
            .map_err(|error| format!("Arquivo de avisos inválido {}: {error}", path.display()))?;
        deck.normalize_clock_images();
        if deck.clock_interval_secs == 0 {
            deck.clock_interval_secs = 10;
        }
        if deck.clock_font_size == 0 {
            deck.clock_font_size = 96;
        }
        Ok(deck)
    }

    pub fn save(&self, path: &Path) -> Result<(), String> {
        let json = serde_json::to_string_pretty(self)
            .map_err(|error| format!("Não foi possível serializar os avisos: {error}"))?;
        if let Some(parent) = path.parent()
            && !parent.as_os_str().is_empty()
        {
            std::fs::create_dir_all(parent)
                .map_err(|error| format!("Não foi possível criar {}: {error}", parent.display()))?;
        }
        std::fs::write(path, json)
            .map_err(|error| format!("Não foi possível salvar {}: {error}", path.display()))
    }

    pub fn move_item(&mut self, from: usize, to: usize) -> bool {
        if from >= self.items.len() || to >= self.items.len() || from == to {
            return false;
        }
        let item = self.items.remove(from);
        self.items.insert(to, item);
        true
    }
}

/// Navegação de avisos, sempre controlada manualmente pelo operador.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct AvisosPlayer {
    index: usize,
    item_count: usize,
}

impl AvisosPlayer {
    pub fn new(item_count: usize) -> Self {
        Self {
            index: 0,
            item_count,
        }
    }

    pub fn index(&self) -> usize {
        self.index
    }

    pub fn advance(&mut self) -> bool {
        if self.index + 1 >= self.item_count {
            return false;
        }
        self.index += 1;
        true
    }

    pub fn previous(&mut self) -> bool {
        if self.index == 0 || self.item_count == 0 {
            return false;
        }
        self.index -= 1;
        true
    }
}

pub fn default_avisos_path() -> PathBuf {
    crate::library::default_library_base_dir().join("avisos.json")
}

/// Modo avisos/espera normalizado como o Bingo: o editor (com o console na
/// aba Avisos) continua na janela principal e o palco roda em viewport
/// separado, em tela cheia no monitor de projeção — dá para manipular
/// arquivos na janela principal durante o aguardo.
pub fn show_operator(app: &mut crate::app::CatholicLyricsApp, ui: &mut egui::Ui) {
    let ctx = ui.ctx().clone();
    crate::editor::show_editor(app, ui);
    if show_stage_viewport(app, &ctx) {
        close_stage(app, &ctx);
    }
}

fn show_stage_viewport(app: &mut crate::app::CatholicLyricsApp, ctx: &egui::Context) -> bool {
    let clock_mode = app.mode == crate::app::Mode::ImagemRelogio;
    let stage_id = egui::ViewportId::from_hash_of("slides-avisos-stage");
    let builder = egui::ViewportBuilder::default()
        .with_title(if clock_mode {
            "Catholic Lyrics · Imagem e relógio".to_string()
        } else {
            "Catholic Lyrics · Avisos".to_string()
        })
        .with_min_inner_size([480.0, 270.0])
        .with_monitor(app.presenter.stage_monitor.unwrap_or(1))
        .with_fullscreen(true)
        .with_decorations(false);
    let mut exit_requested = false;
    ctx.show_viewport_immediate(stage_id, builder, |ui, _class| {
        ui.ctx()
            .request_repaint_after(std::time::Duration::from_millis(200));
        draw_stage_content(app, ui, clock_mode);
        exit_requested = ui.input(|input| {
            input.key_pressed(egui::Key::Escape) || input.viewport().close_requested()
        });
    });
    exit_requested
}

fn draw_stage_content(
    app: &mut crate::app::CatholicLyricsApp,
    ui: &mut egui::Ui,
    clock_mode: bool,
) {
    ui.painter().rect_filled(ui.max_rect(), 0.0, Color32::BLACK);

    if clock_mode {
        let slides = app.avisos.clock_slides();
        if slides.is_empty() {
            // Sem conteúdo inserido, a espera abre em tela branca (com o
            // relógio somente se estiver habilitado).
            ui.painter().rect_filled(ui.max_rect(), 0.0, Color32::WHITE);
            draw_clock_overlay(ui, &app.avisos);
            return;
        }
        // Troca automática entre os slides da apresentação de espera.
        let interval =
            std::time::Duration::from_secs(app.avisos.clock_interval_secs.clamp(3, 600) as u64);
        let now = std::time::Instant::now();
        match app.clock_last_advance {
            None => app.clock_last_advance = Some(now),
            Some(last) => {
                if app.avisos.clock_auto_advance
                    && slides.len() > 1
                    && now.duration_since(last) >= interval
                {
                    app.clock_slide_index = (app.clock_slide_index + 1) % slides.len();
                    app.clock_last_advance = Some(now);
                }
            }
        }
        let index = app.clock_slide_index.min(slides.len() - 1);
        for slide in &slides {
            if let ClockSlide::Image(path) = slide
                && !Path::new(path).is_file()
            {
                show_stage_error(ui, &format!("Imagem não encontrada: {path}"));
                return;
            }
        }
        match &slides[index] {
            ClockSlide::Image(path) => draw_image_clock(ui, path, &app.avisos),
            ClockSlide::Custom { title, text } => {
                draw_custom_clock_slide(ui, title, text, &app.avisos)
            }
        }
    } else {
        draw_active_notice(app, ui);
    }
}

fn draw_active_notice(app: &mut crate::app::CatholicLyricsApp, ui: &mut egui::Ui) {
    let Some(item) = app.avisos.items.get(app.avisos_player.index()).cloned() else {
        // Sem avisos inseridos, a exibição abre em tela branca.
        ui.painter().rect_filled(ui.max_rect(), 0.0, Color32::WHITE);
        return;
    };

    match item.conteudo {
        AvisoConteudo::Texto(text) => {
            let rect = fit_16_9(ui.max_rect());
            let painter = ui.painter_at(rect);
            painter.rect_filled(rect, 0.0, Color32::BLACK);
            let w = rect.width();
            let h = rect.height();
            let mut y = rect.top() + h * 0.2;
            let title = item.titulo.trim();
            if !title.is_empty() {
                let font = egui::FontId::proportional((h * 0.075).clamp(34.0, 76.0));
                let galley = painter.layout(title.to_string(), font, Color32::WHITE, w * 0.86);
                let pos = pos2(rect.center().x - galley.size().x * 0.5, y);
                let gh = galley.size().y;
                painter.galley(pos, galley, Color32::WHITE);
                y += gh + h * 0.06;
            }
            let body = text.trim();
            if !body.is_empty() {
                let font = egui::FontId::proportional((h * 0.055).clamp(26.0, 60.0));
                let galley = painter.layout(body.to_string(), font, Color32::WHITE, w * 0.82);
                let pos = pos2(rect.center().x - galley.size().x * 0.5, y);
                painter.galley(pos, galley, Color32::WHITE);
            }
        }
        AvisoConteudo::Imagem(path) => {
            draw_image(ui, &path);
        }
    }
}

fn draw_image_clock(ui: &mut egui::Ui, path: &str, deck: &AvisosDeck) {
    draw_image(ui, path);
    draw_clock_overlay(ui, deck);
}

/// Slide personalizado da apresentação de espera: título e texto centralizados
/// sobre fundo escuro, com o relógio no canto.
fn draw_custom_clock_slide(ui: &mut egui::Ui, title: &str, text: &str, deck: &AvisosDeck) {
    let rect = fit_16_9(ui.max_rect());
    let painter = ui.painter_at(rect);
    painter.rect_filled(rect, 0.0, Color32::from_rgb(0x10, 0x12, 0x18));
    // Faixa de destaque no topo.
    let accent = Color32::from_rgb(0xF5, 0x9E, 0x0B);
    let bar_h = (rect.height() * 0.008).clamp(3.0, 12.0);
    painter.rect_filled(
        Rect::from_min_size(rect.min, vec2(rect.width(), bar_h)),
        0.0,
        accent,
    );

    let w = rect.width();
    let h = rect.height();
    let text_w = (w * 0.86).max(80.0);
    let mut y = rect.top() + h * 0.14;

    let title = title.trim();
    if !title.is_empty() {
        let size = (h * 0.10).clamp(24.0, 96.0);
        let galley = painter.layout(
            title.to_string(),
            FontId::proportional(size),
            accent,
            text_w,
        );
        let pos = pos2(rect.center().x - galley.size().x * 0.5, y);
        let gh = galley.size().y;
        painter.galley(pos, galley, accent);
        y += gh + h * 0.04;
    }
    let text = text.trim();
    if !text.is_empty() {
        let size = (h * 0.06).clamp(18.0, 60.0);
        let galley = painter.layout(
            text.to_string(),
            FontId::proportional(size),
            Color32::from_rgb(0xE8, 0xEA, 0xEF),
            text_w,
        );
        let pos = pos2(rect.center().x - galley.size().x * 0.5, y);
        painter.galley(pos, galley, Color32::from_rgb(0xE8, 0xEA, 0xEF));
    }
    draw_clock_overlay(ui, deck);
}

/// Caixa do relógio local, na posição/tamanho/cor configurados (se habilitado).
fn draw_clock_overlay(ui: &mut egui::Ui, deck: &AvisosDeck) {
    if !deck.clock_enabled {
        return;
    }
    let rect = fit_16_9(ui.max_rect());
    let clock = crate::presenter::local_clock_hms();
    let font_size = (deck.clock_font_size as f32).clamp(18.0, 240.0);
    let box_size = vec2(font_size * 4.6, font_size * 1.25);
    let margin = font_size * 0.35;
    let x_left = rect.left() + margin;
    let x_center = rect.center().x - box_size.x * 0.5;
    let x_right = rect.right() - margin - box_size.x;
    let y_top = rect.top() + margin;
    let y_middle = rect.center().y - box_size.y * 0.5;
    let y_bottom = rect.bottom() - margin - box_size.y;
    let origin = match deck.clock_position {
        ClockPosition::TopLeft => pos2(x_left, y_top),
        ClockPosition::TopCenter => pos2(x_center, y_top),
        ClockPosition::TopRight => pos2(x_right, y_top),
        ClockPosition::MiddleLeft => pos2(x_left, y_middle),
        ClockPosition::Center => pos2(x_center, y_middle),
        ClockPosition::MiddleRight => pos2(x_right, y_middle),
        ClockPosition::BottomLeft => pos2(x_left, y_bottom),
        ClockPosition::BottomCenter => pos2(x_center, y_bottom),
        ClockPosition::BottomRight => pos2(x_right, y_bottom),
    };
    let clock_rect = Rect::from_min_size(origin, box_size);
    let text_color = Color32::from_rgb(
        deck.clock_color[0],
        deck.clock_color[1],
        deck.clock_color[2],
    );
    let painter = ui.painter();
    painter.rect_filled(
        clock_rect,
        12.0,
        Color32::from_rgba_unmultiplied(0, 0, 0, 185),
    );
    painter.text(
        clock_rect.center(),
        Align2::CENTER_CENTER,
        clock,
        FontId::proportional(font_size),
        text_color,
    );
    painter.rect_stroke(
        clock_rect,
        12.0,
        egui::Stroke::new(1.0, Color32::from_gray(190)),
        StrokeKind::Inside,
    );
}

fn fit_16_9(outer: Rect) -> Rect {
    let w = outer.width();
    let h = outer.height();
    if w <= 0.0 || h <= 0.0 {
        return outer;
    }
    let target_h = w * 9.0 / 16.0;
    let (fw, fh) = if target_h <= h {
        (w, target_h)
    } else {
        (h * 16.0 / 9.0, h)
    };
    Rect::from_center_size(outer.center(), vec2(fw, fh))
}

pub(crate) fn draw_image(ui: &mut egui::Ui, path: &str) {
    let Some(texture) = load_image_texture(ui.ctx(), path) else {
        show_stage_error(ui, &format!("Não foi possível carregar a imagem: {path}"));
        return;
    };
    let outer = fit_16_9(ui.max_rect());
    let image_size = texture.resolution_vec2();
    if image_size.x <= 0.0 || image_size.y <= 0.0 {
        return;
    }
    let painter = ui.painter();
    painter.rect_filled(outer, 0.0, Color32::BLACK);
    let scale = (outer.width() / image_size.x).min(outer.height() / image_size.y);
    let fitted = Rect::from_center_size(outer.center(), image_size * scale);
    painter.image(
        texture.id(),
        fitted,
        Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)),
        Color32::WHITE,
    );
}

fn load_image_texture(ctx: &egui::Context, path: &str) -> Option<egui::TextureHandle> {
    let id = egui::Id::unique(("avisos_image", path.to_string()));
    if let Some(texture) = ctx.data(|data| data.get_temp::<egui::TextureHandle>(id)) {
        return Some(texture);
    }
    let bytes = std::fs::read(path).ok()?;
    let decoded = image::load_from_memory(&bytes).ok()?.to_rgba8();
    let size = [decoded.width() as usize, decoded.height() as usize];
    let color = egui::ColorImage::from_rgba_unmultiplied(size, decoded.as_raw());
    let texture = ctx.load_texture(path, color, egui::TextureOptions::LINEAR);
    ctx.data_mut(|data| data.insert_temp(id, texture.clone()));
    Some(texture)
}

fn show_stage_error(ui: &mut egui::Ui, message: &str) {
    ui.centered_and_justified(|ui| {
        ui.label(
            egui::RichText::new(message)
                .size(32.0)
                .color(Color32::WHITE),
        );
    });
}

/// Desenha uma imagem contida em `rect` (prévia do controle), com borda sutil.
fn draw_image_in_rect(ui: &egui::Ui, rect: Rect, path: &str) {
    let painter = ui.painter_at(rect);
    painter.rect_filled(rect, 4.0, Color32::from_rgb(0x12, 0x12, 0x12));
    match load_image_texture(ui.ctx(), path) {
        Some(texture) => {
            let size = texture.resolution_vec2();
            if size.x > 0.0 && size.y > 0.0 {
                let scale = (rect.width() / size.x).min(rect.height() / size.y);
                let fitted = Rect::from_center_size(rect.center(), size * scale);
                painter.image(
                    texture.id(),
                    fitted,
                    Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)),
                    Color32::WHITE,
                );
            }
        }
        None => {
            painter.text(
                rect.center(),
                Align2::CENTER_CENTER,
                "Imagem não encontrada",
                FontId::proportional(12.0),
                Color32::from_rgb(0xF8, 0x71, 0x71),
            );
        }
    }
    painter.rect_stroke(
        rect,
        4.0,
        egui::Stroke::new(1.0, Color32::from_gray(70)),
        StrokeKind::Inside,
    );
}

/// Prévia compacta (atual/próximo) de um aviso no controle de avisos.
pub(crate) fn avisos_preview(
    ui: &mut egui::Ui,
    heading: &str,
    item: Option<&AvisoItem>,
    width: f32,
) {
    ui.vertical(|ui| {
        ui.label(egui::RichText::new(heading).strong().small());
        let height = (width * 9.0 / 16.0).max(92.0);
        let (rect, _) = ui.allocate_exact_size(vec2(width, height), egui::Sense::hover());
        let painter = ui.painter_at(rect);
        painter.rect_filled(rect, 4.0, Color32::from_rgb(0x12, 0x12, 0x12));
        painter.rect_stroke(
            rect,
            4.0,
            egui::Stroke::new(1.0, Color32::from_gray(70)),
            StrokeKind::Inside,
        );
        let Some(item) = item else {
            painter.text(
                rect.center(),
                Align2::CENTER_CENTER,
                if heading == "Atual" {
                    "Sem itens (tela branca)"
                } else {
                    "—"
                },
                FontId::proportional(12.0),
                Color32::from_rgb(0x9A, 0x9F, 0xA8),
            );
            return;
        };
        match &item.conteudo {
            AvisoConteudo::Imagem(path) => draw_image_in_rect(ui, rect, path),
            AvisoConteudo::Texto(text) => {
                let inner_w = (rect.width() - 16.0).max(40.0);
                let title = painter.layout_no_wrap(
                    item.titulo.clone(),
                    FontId::proportional(14.0),
                    Color32::WHITE,
                );
                painter.galley(
                    pos2(rect.left() + 8.0, rect.top() + 6.0),
                    title,
                    Color32::WHITE,
                );
                let body = painter.layout(
                    text.clone(),
                    FontId::proportional(12.0),
                    Color32::from_rgb(0xC8, 0xCD, 0xD6),
                    inner_w,
                );
                painter.galley(
                    pos2(rect.left() + 8.0, rect.top() + 26.0),
                    body,
                    Color32::from_rgb(0xC8, 0xCD, 0xD6),
                );
            }
        }
    });
}

/// Prévia compacta (atual/próximo) de um slide da apresentação de espera.
pub(crate) fn clock_preview(
    ui: &mut egui::Ui,
    heading: &str,
    slide: Option<&ClockSlide>,
    width: f32,
) {
    ui.vertical(|ui| {
        ui.label(egui::RichText::new(heading).strong().small());
        let height = (width * 9.0 / 16.0).max(92.0);
        let (rect, _) = ui.allocate_exact_size(vec2(width, height), egui::Sense::hover());
        let painter = ui.painter_at(rect);
        painter.rect_filled(rect, 4.0, Color32::from_rgb(0x12, 0x12, 0x12));
        painter.rect_stroke(
            rect,
            4.0,
            egui::Stroke::new(1.0, Color32::from_gray(70)),
            StrokeKind::Inside,
        );
        match slide {
            Some(ClockSlide::Image(path)) => draw_image_in_rect(ui, rect, path),
            Some(ClockSlide::Custom { title, text }) => {
                let inner_w = (rect.width() - 16.0).max(40.0);
                let accent = Color32::from_rgb(0xF5, 0x9E, 0x0B);
                let mut y = rect.top() + 8.0;
                if !title.trim().is_empty() {
                    let galley =
                        painter.layout(title.clone(), FontId::proportional(14.0), accent, inner_w);
                    let h = galley.size().y;
                    painter.galley(pos2(rect.left() + 8.0, y), galley, accent);
                    y += h + 4.0;
                }
                if !text.trim().is_empty() {
                    let color = Color32::from_rgb(0xE8, 0xEA, 0xEF);
                    let galley =
                        painter.layout(text.clone(), FontId::proportional(12.0), color, inner_w);
                    painter.galley(pos2(rect.left() + 8.0, y), galley, color);
                }
            }
            None => {
                painter.text(
                    rect.center(),
                    Align2::CENTER_CENTER,
                    if heading == "Atual" {
                        "Sem conteúdo (tela branca)"
                    } else {
                        "—"
                    },
                    FontId::proportional(12.0),
                    Color32::from_rgb(0x9A, 0x9F, 0xA8),
                );
            }
        }
    });
}

fn close_stage(app: &mut crate::app::CatholicLyricsApp, ctx: &egui::Context) {
    app.exit_avisos();
    if app.avisos_isolated {
        // Processo aberto só para exibição (CLI `espera`/`avisos`): encerrar
        // a exibição fecha este processo.
        ctx.send_viewport_cmd(egui::ViewportCommand::Close);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn waiting_clock_slides_combine_multiple_images_and_custom_slide() {
        let deck = AvisosDeck {
            clock_images: vec!["a.png".into(), "b.png".into()],
            clock_slide_title: "Missa".into(),
            clock_slide_text: "Começaremos em instantes".into(),
            clock_interval_secs: 15,
            ..AvisosDeck::default()
        };
        let slides = deck.clock_slides();
        assert_eq!(slides.len(), 3);
        assert_eq!(slides[0], ClockSlide::Image("a.png".into()));
        assert_eq!(slides[1], ClockSlide::Image("b.png".into()));
        assert_eq!(
            slides[2],
            ClockSlide::Custom {
                title: "Missa".into(),
                text: "Começaremos em instantes".into()
            }
        );

        // Somente slide personalizado (sem imagens) também funciona.
        let custom_only = AvisosDeck {
            clock_slide_title: "Aguarde".into(),
            ..AvisosDeck::default()
        };
        assert_eq!(custom_only.clock_slides().len(), 1);

        // Vazio não gera slides.
        assert!(AvisosDeck::default().clock_slides().is_empty());

        // Campo legado (clock_image_path) é migrado para a lista de imagens.
        let mut legacy = AvisosDeck {
            clock_image_path: Some("antiga.png".into()),
            ..AvisosDeck::default()
        };
        legacy.normalize_clock_images();
        assert_eq!(legacy.clock_images, vec!["antiga.png".to_string()]);
        assert!(legacy.clock_image_path.is_none());
        assert_eq!(legacy.clock_slides().len(), 1);
    }

    #[test]
    fn old_avisos_json_without_clock_fields_uses_defaults() {
        let old = r#"{"items":[{"titulo":"Aviso","conteudo":{"tipo":"texto","conteudo":"Olá"}}],"clock_image_path":"fundo.png"}"#;
        let deck: AvisosDeck = serde_json::from_str(old).unwrap();
        assert_eq!(deck.clock_image_path.as_deref(), Some("fundo.png"));
        assert!(deck.clock_images.is_empty());
        assert!(deck.clock_auto_advance);
        assert_eq!(deck.clock_interval_secs, 10);
    }

    #[test]
    fn avisos_deck_roundtrips_text_and_images() {
        let deck = AvisosDeck {
            items: vec![
                AvisoItem::text("Aviso", "Reunião após a missa"),
                AvisoItem::image("Cartaz", "cartaz.png"),
            ],
            clock_image_path: Some("fundo.png".into()),
            clock_images: vec!["espera1.png".into(), "espera2.png".into()],
            clock_slide_title: "Missa".into(),
            clock_slide_text: "Início em instantes".into(),
            clock_auto_advance: false,
            clock_interval_secs: 12,
            clock_show_images: true,
            clock_show_custom_slide: true,
            clock_enabled: false,
            clock_position: ClockPosition::TopLeft,
            clock_font_size: 72,
            clock_color: [255, 213, 74],
        };

        let json = serde_json::to_string(&deck).unwrap();
        let loaded: AvisosDeck = serde_json::from_str(&json).unwrap();

        assert_eq!(loaded, deck);
    }

    #[test]
    fn avisos_deck_persists_and_missing_file_loads_empty() {
        let path =
            std::env::temp_dir().join(format!("slides-avisos-deck-{}.json", std::process::id()));
        let missing = path.with_extension("missing");
        let _ = std::fs::remove_file(&path);

        assert_eq!(AvisosDeck::load(&missing).unwrap(), AvisosDeck::default());
        let deck = AvisosDeck {
            items: vec![AvisoItem::text("Missa", "A celebração começa às 19h.")],
            clock_images: vec!["imagem.png".to_string()],
            ..AvisosDeck::default()
        };
        deck.save(&path).unwrap();
        let loaded = AvisosDeck::load(&path).unwrap();

        assert_eq!(loaded, deck);
        let _ = std::fs::remove_file(path);
    }

    #[test]
    fn aviso_navigation_is_manual_and_stays_within_deck_bounds() {
        let mut player = AvisosPlayer::new(3);

        assert_eq!(player.index(), 0);
        assert!(!player.previous());
        assert!(player.advance());
        assert_eq!(player.index(), 1);
        assert!(player.advance());
        assert!(!player.advance());
        assert_eq!(player.index(), 2);
        assert!(player.previous());
        assert_eq!(player.index(), 1);
    }
}
