use std::path::{Path, PathBuf};

use egui::{Align2, Color32, FontId, Rect, StrokeKind, pos2, vec2};
use serde::{Deserialize, Serialize};

/// Conteúdo de um item da apresentação de avisos.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "tipo", content = "conteudo", rename_all = "snake_case")]
pub enum AvisoConteudo {
    Texto(String),
    Imagem(String),
    VideoArquivo(String),
    Youtube(String),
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

    pub fn video(title: impl Into<String>, path: impl Into<String>) -> Self {
        Self {
            titulo: title.into(),
            conteudo: AvisoConteudo::VideoArquivo(path.into()),
        }
    }

    pub fn youtube(title: impl Into<String>, url: impl Into<String>) -> Self {
        Self {
            titulo: title.into(),
            conteudo: AvisoConteudo::Youtube(url.into()),
        }
    }
}

/// Posição do relógio sobre o conteúdo da apresentação de espera.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ClockPosition {
    #[default]
    BottomRight,
    BottomLeft,
    TopRight,
    TopLeft,
    Center,
}

impl ClockPosition {
    pub const ALL: [ClockPosition; 5] = [
        ClockPosition::BottomRight,
        ClockPosition::BottomLeft,
        ClockPosition::TopRight,
        ClockPosition::TopLeft,
        ClockPosition::Center,
    ];

    pub fn label(self) -> &'static str {
        match self {
            ClockPosition::BottomRight => "Inferior direito",
            ClockPosition::BottomLeft => "Inferior esquerdo",
            ClockPosition::TopRight => "Superior direito",
            ClockPosition::TopLeft => "Superior esquerdo",
            ClockPosition::Center => "Centro",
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
        if !self.clock_slide_title.trim().is_empty() || !self.clock_slide_text.trim().is_empty() {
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
        let mut deck: Self = serde_json::from_str(&json)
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

/// Converte URLs públicas do YouTube para uma URL de incorporação segura.
/// Não aceita redirecionadores nem hosts externos.
pub fn youtube_embed_url(input: &str) -> Result<String, String> {
    let url = egui_webview::url::Url::parse(input.trim())
        .map_err(|_| "Informe um link válido do YouTube.".to_string())?;
    if url.scheme() != "https" {
        return Err("O link do YouTube deve usar HTTPS.".to_string());
    }

    let host = url
        .host_str()
        .unwrap_or_default()
        .trim_start_matches("www.")
        .to_ascii_lowercase();
    let segments: Vec<_> = url.path_segments().into_iter().flatten().collect();
    let video_id: Option<String> = if host == "youtu.be" {
        segments.first().map(|segment| (*segment).to_string())
    } else if matches!(host.as_str(), "youtube.com" | "m.youtube.com") {
        match segments.as_slice() {
            ["watch"] => url
                .query_pairs()
                .find_map(|(key, value)| (key == "v").then(|| value.into_owned())),
            [kind, id, ..] if matches!(*kind, "embed" | "shorts" | "live") => {
                Some((*id).to_string())
            }
            _ => None,
        }
    } else {
        return Err("Aceito somente links do YouTube.".to_string());
    };

    let Some(video_id) = video_id else {
        return Err("O link não contém um vídeo do YouTube reconhecido.".to_string());
    };
    if video_id.len() != 11
        || !video_id
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'_' | b'-'))
    {
        return Err("O identificador do vídeo do YouTube é inválido.".to_string());
    }
    Ok(format!(
        "https://www.youtube-nocookie.com/embed/{video_id}?autoplay=1&controls=1"
    ))
}

pub fn default_avisos_path() -> PathBuf {
    crate::library::default_library_base_dir().join("avisos.json")
}

/// Desenha a tela de avisos ou imagem-relógio no viewport raiz; os controles
/// ficam numa janela separada no monitor do operador.
pub fn show_stage(app: &mut crate::app::CatholicLyricsApp, ui: &mut egui::Ui) {
    let ctx = ui.ctx().clone();
    let clock_mode = app.mode == crate::app::Mode::ImagemRelogio;

    if !app.avisos_stage_configured {
        ctx.send_viewport_cmd(egui::ViewportCommand::Title(if clock_mode {
            "Catholic Lyrics · Imagem e relógio".to_string()
        } else {
            "Catholic Lyrics · Avisos".to_string()
        }));
        ctx.send_viewport_cmd(egui::ViewportCommand::Transparent(true));
        ctx.send_viewport_cmd(egui::ViewportCommand::SetMonitor(
            app.presenter.stage_monitor.unwrap_or(1),
        ));
        ctx.send_viewport_cmd(egui::ViewportCommand::Fullscreen(true));
        ctx.send_viewport_cmd(egui::ViewportCommand::Decorations(false));
        app.avisos_stage_configured = true;
    }

    let exit_by_key = ui.input(|input| input.key_pressed(egui::Key::Escape));
    if exit_by_key {
        close_stage(app, &ctx);
        return;
    }

    ui.ctx()
        .request_repaint_after(std::time::Duration::from_millis(200));
    ui.painter().rect_filled(ui.max_rect(), 0.0, Color32::BLACK);

    if clock_mode {
        let slides = app.avisos.clock_slides();
        if slides.is_empty() {
            // Sem conteúdo inserido, a espera abre em tela branca (com o
            // relógio somente se estiver habilitado).
            ui.painter().rect_filled(ui.max_rect(), 0.0, Color32::WHITE);
            draw_clock_overlay(ui, &app.avisos);
            if show_controls(app, &ctx) {
                close_stage(app, &ctx);
            }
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
                if show_controls(app, &ctx) {
                    close_stage(app, &ctx);
                }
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

    if show_controls(app, &ctx) {
        close_stage(app, &ctx);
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
            app.avisos_webview_item = None;
            let size = ui.available_size();
            ui.allocate_ui_with_layout(size, egui::Layout::top_down(egui::Align::Center), |ui| {
                ui.add_space(size.y * 0.2);
                ui.label(
                    egui::RichText::new(item.titulo)
                        .size((size.y * 0.075).clamp(34.0, 76.0))
                        .strong()
                        .color(Color32::WHITE),
                );
                ui.add_space(size.y * 0.06);
                ui.label(
                    egui::RichText::new(text)
                        .size((size.y * 0.055).clamp(26.0, 60.0))
                        .color(Color32::WHITE),
                );
            });
        }
        AvisoConteudo::Imagem(path) => {
            app.avisos_webview_item = None;
            draw_image(ui, &path);
        }
        AvisoConteudo::VideoArquivo(path) => {
            let key = format!("arquivo:{path}");
            show_video_webview(
                app,
                ui,
                &key,
                video_file_url(Path::new(&path)).map(egui_webview::WebViewSource::Url),
            );
        }
        AvisoConteudo::Youtube(url) => {
            let key = format!("youtube:{url}");
            let source = youtube_embed_url(&url)
                .map(|embed| egui_webview::WebViewSource::Html(youtube_iframe_html(&embed)));
            show_video_webview(app, ui, &key, source);
        }
    }
}

fn show_video_webview(
    app: &mut crate::app::CatholicLyricsApp,
    ui: &mut egui::Ui,
    key: &str,
    source: Result<egui_webview::WebViewSource, String>,
) {
    let source = match source {
        Ok(source) => source,
        Err(error) => {
            app.avisos_webview_item = None;
            show_stage_error(ui, &error);
            return;
        }
    };
    if app.avisos_webview.is_none() {
        if let Some(error) = app.avisos_webview_error.as_deref() {
            show_stage_error(ui, error);
            return;
        }
        let Some(embedded_views) = app.avisos_embedded_views.clone() else {
            show_stage_error(
                ui,
                "O WebView integrado não está disponível neste viewport.",
            );
            return;
        };
        let blank = egui_webview::WebViewSource::Html(
            "<!doctype html><html><body style='margin:0;background:#000'></body></html>"
                .to_string(),
        );
        match egui_webview::WebViewInstance::new(
            ui.ctx(),
            egui::Id::unique("slides_avisos_webview"),
            &blank,
            &embedded_views,
        ) {
            Ok(mut webview) => {
                webview.set_trust(egui_webview::PageTrust::Full);
                app.avisos_webview = Some(webview);
                app.avisos_webview_error = None;
            }
            Err(error) => {
                let message = error.to_string();
                app.avisos_webview_error = Some(message.clone());
                show_stage_error(ui, &message);
                return;
            }
        }
    }
    let Some(webview) = app.avisos_webview.as_mut() else {
        show_stage_error(
            ui,
            app.avisos_webview_error
                .as_deref()
                .unwrap_or("O WebView integrado não pôde ser iniciado."),
        );
        return;
    };

    if app.avisos_webview_item.as_deref() != Some(key) {
        webview.load(&source);
        app.avisos_webview_item = Some(key.to_string());
    }
    let size = ui.available_size();
    let _ = webview.ui(ui, size);
}

fn video_file_url(path: &Path) -> Result<egui_webview::url::Url, String> {
    if !path.is_file() {
        return Err(format!(
            "Arquivo de vídeo não encontrado: {}",
            path.display()
        ));
    }
    let allowed = path
        .extension()
        .and_then(|extension| extension.to_str())
        .is_some_and(|extension| {
            matches!(
                extension.to_ascii_lowercase().as_str(),
                "mp4" | "webm" | "mov" | "m4v"
            )
        });
    if !allowed {
        return Err("Formato não suportado. Use MP4, WebM, MOV ou M4V.".to_string());
    }
    egui_webview::url::Url::from_file_path(path)
        .map_err(|_| "O caminho do vídeo não pôde ser convertido para URL.".to_string())
}

fn youtube_iframe_html(embed_url: &str) -> String {
    format!(
        "<!doctype html><html><head><meta name='viewport' content='width=device-width,initial-scale=1'></head>\
         <body style='margin:0;background:#000'><iframe src='{}' title='Vídeo do YouTube' \
         allow='autoplay; encrypted-media; picture-in-picture; fullscreen' allowfullscreen \
         style='border:0;width:100vw;height:100vh'></iframe></body></html>",
        escape_html_attribute(embed_url)
    )
}

fn escape_html_attribute(value: &str) -> String {
    value
        .replace('&', "&amp;")
        .replace('\'', "&#39;")
        .replace('"', "&quot;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
}

fn draw_image_clock(ui: &mut egui::Ui, path: &str, deck: &AvisosDeck) {
    draw_image(ui, path);
    draw_clock_overlay(ui, deck);
}

/// Slide personalizado da apresentação de espera: título e texto centralizados
/// sobre fundo escuro, com o relógio no canto.
fn draw_custom_clock_slide(ui: &mut egui::Ui, title: &str, text: &str, deck: &AvisosDeck) {
    let rect = ui.max_rect();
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
    let rect = ui.max_rect();
    let clock = crate::presenter::local_clock_hms();
    let font_size = (deck.clock_font_size as f32).clamp(18.0, 240.0);
    let box_size = vec2(font_size * 4.6, font_size * 1.25);
    let margin = font_size * 0.35;
    let origin = match deck.clock_position {
        ClockPosition::BottomRight => pos2(
            rect.right() - margin - box_size.x,
            rect.bottom() - margin - box_size.y,
        ),
        ClockPosition::BottomLeft => {
            pos2(rect.left() + margin, rect.bottom() - margin - box_size.y)
        }
        ClockPosition::TopRight => pos2(rect.right() - margin - box_size.x, rect.top() + margin),
        ClockPosition::TopLeft => pos2(rect.left() + margin, rect.top() + margin),
        ClockPosition::Center => rect.center() - box_size * 0.5,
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

pub(crate) fn draw_image(ui: &mut egui::Ui, path: &str) {
    let Some(texture) = load_image_texture(ui.ctx(), path) else {
        show_stage_error(ui, &format!("Não foi possível carregar a imagem: {path}"));
        return;
    };
    let outer = ui.max_rect();
    let image_size = texture.resolution_vec2();
    if image_size.x <= 0.0 || image_size.y <= 0.0 {
        return;
    }
    let scale = (outer.width() / image_size.x).min(outer.height() / image_size.y);
    let fitted = Rect::from_center_size(outer.center(), image_size * scale);
    ui.painter().image(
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
fn avisos_preview(ui: &mut egui::Ui, heading: &str, item: Option<&AvisoItem>, width: f32) {
    ui.vertical(|ui| {
        ui.label(egui::RichText::new(heading).strong().small());
        let (rect, _) = ui.allocate_exact_size(vec2(width, 92.0), egui::Sense::hover());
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
            AvisoConteudo::VideoArquivo(path) => {
                let lines = [
                    ("▶ Vídeo", Color32::WHITE, 14.0),
                    (
                        item.titulo.as_str(),
                        Color32::from_rgb(0xC8, 0xCD, 0xD6),
                        12.0,
                    ),
                    (path.as_str(), Color32::from_rgb(0x9A, 0x9F, 0xA8), 11.0),
                ];
                let mut y = rect.top() + 10.0;
                for (text, color, size) in lines {
                    let galley =
                        painter.layout_no_wrap(text.to_string(), FontId::proportional(size), color);
                    painter.galley(pos2(rect.left() + 8.0, y), galley, color);
                    y += size + 6.0;
                }
            }
            AvisoConteudo::Youtube(url) => {
                let lines = [
                    ("YouTube", Color32::WHITE, 14.0),
                    (
                        item.titulo.as_str(),
                        Color32::from_rgb(0xC8, 0xCD, 0xD6),
                        12.0,
                    ),
                    (url.as_str(), Color32::from_rgb(0x9A, 0x9F, 0xA8), 11.0),
                ];
                let mut y = rect.top() + 10.0;
                for (text, color, size) in lines {
                    let galley =
                        painter.layout_no_wrap(text.to_string(), FontId::proportional(size), color);
                    painter.galley(pos2(rect.left() + 8.0, y), galley, color);
                    y += size + 6.0;
                }
            }
        }
    });
}

/// Prévia compacta (atual/próximo) de um slide da apresentação de espera.
fn clock_preview(ui: &mut egui::Ui, heading: &str, slide: Option<&ClockSlide>, width: f32) {
    ui.vertical(|ui| {
        ui.label(egui::RichText::new(heading).strong().small());
        let (rect, _) = ui.allocate_exact_size(vec2(width, 92.0), egui::Sense::hover());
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

fn show_controls(app: &mut crate::app::CatholicLyricsApp, ctx: &egui::Context) -> bool {
    let id = egui::ViewportId::from_hash_of("slides-avisos-control");
    let builder = egui::ViewportBuilder::default()
        .with_title("Catholic Lyrics · Controle de avisos")
        .with_resizable(true)
        .with_inner_size([560.0, 420.0])
        .with_min_inner_size([420.0, 320.0])
        .with_monitor(0);
    let mut exit = false;
    ctx.show_viewport_immediate(id, builder, |ui, _class| {
        if ui.input(|input| input.viewport().close_requested()) {
            exit = true;
            return;
        }
        egui::CentralPanel::default().show(ui, |ui| {
            // Barra da janela do controle: minimizar, maximizar/restaurar e fechar.
            ui.horizontal(|ui| {
                ui.label(egui::RichText::new("Catholic Lyrics · Controle").strong());
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if crate::icons::icon_button(ui, crate::icons::Icon::X, false, "Fechar")
                        .clicked()
                    {
                        exit = true;
                    }
                    let is_maximized = ui
                        .input(|input| input.viewport().maximized)
                        .unwrap_or(false);
                    if crate::icons::icon_button(
                        ui,
                        crate::icons::Icon::WindowMaximize,
                        false,
                        if is_maximized {
                            "Restaurar"
                        } else {
                            "Maximizar"
                        },
                    )
                    .clicked()
                    {
                        ctx.send_viewport_cmd_to(
                            id,
                            egui::ViewportCommand::Maximized(!is_maximized),
                        );
                    }
                    if crate::icons::icon_button(ui, crate::icons::Icon::Minus, false, "Minimizar")
                        .clicked()
                    {
                        ctx.send_viewport_cmd_to(id, egui::ViewportCommand::Minimized(true));
                    }
                });
            });
            ui.separator();
            ui.add_space(8.0);
            match app.mode {
                crate::app::Mode::Avisos => {
                    let total = app.avisos.items.len();
                    let current = app.avisos_player.index();
                    let title = app
                        .avisos
                        .items
                        .get(current)
                        .map(|item| item.titulo.as_str())
                        .unwrap_or("Avisos");
                    ui.heading(format!("Aviso {} de {total}", current + 1));
                    ui.label(title);
                    ui.add_space(6.0);
                    let preview_w = (ui.available_width() / 2.0 - 4.0).max(150.0);
                    let current_item = app.avisos.items.get(current);
                    let next_item = app.avisos.items.get(current + 1);
                    ui.horizontal(|ui| {
                        avisos_preview(ui, "Atual", current_item, preview_w);
                        avisos_preview(ui, "Próximo", next_item, preview_w);
                    });
                    ui.add_space(10.0);
                    ui.horizontal(|ui| {
                        let can_prev = current > 0;
                        let can_next = current + 1 < total;
                        if can_prev {
                            crate::icons::icon_slot(
                                ui,
                                crate::icons::Icon::ChevronLeft,
                                14.0,
                                ui.visuals().text_color(),
                            );
                        }
                        if ui
                            .add_enabled(can_prev, egui::Button::new("Anterior"))
                            .clicked()
                        {
                            app.avisos_player.previous();
                        }
                        if ui
                            .add_enabled(can_next, egui::Button::new("Próximo"))
                            .clicked()
                        {
                            app.avisos_player.advance();
                        }
                        if can_next {
                            crate::icons::icon_slot(
                                ui,
                                crate::icons::Icon::ChevronRight,
                                14.0,
                                ui.visuals().text_color(),
                            );
                        }
                    });
                    if ui.input(|input| {
                        input.key_pressed(egui::Key::ArrowLeft)
                            || input.key_pressed(egui::Key::PageUp)
                    }) {
                        app.avisos_player.previous();
                    }
                    if ui.input(|input| {
                        input.key_pressed(egui::Key::ArrowRight)
                            || input.key_pressed(egui::Key::PageDown)
                            || input.key_pressed(egui::Key::Space)
                    }) {
                        app.avisos_player.advance();
                    }
                }
                crate::app::Mode::ImagemRelogio => {
                    let slides = app.avisos.clock_slides();
                    let total = slides.len().max(1);
                    let index = app.clock_slide_index.min(total - 1);
                    ui.heading("Apresentação de espera");
                    if slides.is_empty() {
                        ui.label("Sem conteúdo (tela branca)");
                    } else {
                        ui.label(format!(
                            "Slide {} de {} · {} (relógio)",
                            index + 1,
                            total,
                            crate::presenter::local_clock_hms()
                        ));
                    }
                    ui.add_space(6.0);
                    let preview_w = (ui.available_width() / 2.0 - 4.0).max(150.0);
                    let current_slide = slides.get(index);
                    let next_slide = slides.get(index + 1);
                    ui.horizontal(|ui| {
                        clock_preview(ui, "Atual", current_slide, preview_w);
                        clock_preview(ui, "Próximo", next_slide, preview_w);
                    });
                    ui.add_space(6.0);
                    ui.horizontal(|ui| {
                        if ui
                            .add_enabled(index > 0, egui::Button::new("Anterior"))
                            .clicked()
                        {
                            app.clock_slide_index = index - 1;
                            app.clock_last_advance = Some(std::time::Instant::now());
                        }
                        if ui
                            .add_enabled(index + 1 < slides.len(), egui::Button::new("Próximo"))
                            .clicked()
                        {
                            app.clock_slide_index = index + 1;
                            app.clock_last_advance = Some(std::time::Instant::now());
                        }
                        ui.checkbox(
                            &mut app.avisos.clock_auto_advance,
                            format!(
                                "Troca automática a cada {}s",
                                app.avisos.clock_interval_secs.clamp(3, 600)
                            ),
                        );
                    });
                }
                _ => {}
            }
            ui.add_space(8.0);
            if ui.button("Encerrar exibição (Esc)").clicked()
                || ui.input(|input| input.key_pressed(egui::Key::Escape))
            {
                exit = true;
            }
        });
    });
    exit
}

fn close_stage(app: &mut crate::app::CatholicLyricsApp, ctx: &egui::Context) {
    app.exit_avisos();
    if app.avisos_isolated {
        // Processo separado só de exibição: encerrar a exibição fecha este
        // processo (o editor principal, em outro processo, não é afetado).
        ctx.send_viewport_cmd_to(
            egui::ViewportId::from_hash_of("slides-avisos-control"),
            egui::ViewportCommand::Close,
        );
        ctx.send_viewport_cmd(egui::ViewportCommand::Close);
        return;
    }
    ctx.send_viewport_cmd_to(
        egui::ViewportId::from_hash_of("slides-avisos-control"),
        egui::ViewportCommand::Close,
    );
    ctx.send_viewport_cmd(egui::ViewportCommand::SetMonitor(0));
    ctx.send_viewport_cmd(egui::ViewportCommand::Fullscreen(false));
    ctx.send_viewport_cmd(egui::ViewportCommand::Decorations(true));
    ctx.send_viewport_cmd(egui::ViewportCommand::InnerSize(vec2(1160.0, 660.0)));
    ctx.send_viewport_cmd(egui::ViewportCommand::Title("Catholic Lyrics".to_string()));
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;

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
    fn avisos_deck_roundtrips_text_images_local_video_and_youtube() {
        let deck = AvisosDeck {
            items: vec![
                AvisoItem::text("Aviso", "Reunião após a missa"),
                AvisoItem::image("Cartaz", "cartaz.png"),
                AvisoItem::video("Vídeo", "video.mp4"),
                AvisoItem::youtube("Canal", "https://youtu.be/abcdefghijk"),
            ],
            clock_image_path: Some("fundo.png".into()),
            clock_images: vec!["espera1.png".into(), "espera2.png".into()],
            clock_slide_title: "Missa".into(),
            clock_slide_text: "Início em instantes".into(),
            clock_auto_advance: false,
            clock_interval_secs: 12,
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
    fn youtube_links_become_safe_embedded_urls() {
        assert_eq!(
            youtube_embed_url("https://youtu.be/abcdefghijk").as_deref(),
            Ok("https://www.youtube-nocookie.com/embed/abcdefghijk?autoplay=1&controls=1")
        );
        assert_eq!(
            youtube_embed_url("https://www.youtube.com/watch?v=abcdefghijk").as_deref(),
            Ok("https://www.youtube-nocookie.com/embed/abcdefghijk?autoplay=1&controls=1")
        );
    }

    #[test]
    fn youtube_link_rejects_non_youtube_hosts_and_malformed_ids() {
        assert!(youtube_embed_url("https://example.com/watch?v=abcdefghijk").is_err());
        assert!(youtube_embed_url("https://youtube.com/watch?v=short").is_err());
        assert!(youtube_embed_url("not a url").is_err());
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

    #[test]
    fn local_video_uses_a_file_url_for_integrated_webview_playback() {
        let path =
            std::env::temp_dir().join(format!("slides-avisos-video-{}.mp4", std::process::id()));
        std::fs::write(&path, b"test video").unwrap();

        let source = video_file_url(&path).unwrap();
        let _ = std::fs::remove_file(&path);

        assert_eq!(
            source.as_str(),
            egui_webview::url::Url::from_file_path(&path)
                .unwrap()
                .as_str()
        );
    }

    #[test]
    fn local_video_url_rejects_missing_files_and_unsupported_formats() {
        let missing = PathBuf::from("missing-slide-video.mp4");
        assert!(video_file_url(&missing).is_err());

        let path =
            std::env::temp_dir().join(format!("slides-avisos-video-{}.avi", std::process::id()));
        std::fs::write(&path, b"test video").unwrap();

        assert!(video_file_url(&path).is_err());
        let _ = std::fs::remove_file(path);
    }

    #[test]
    fn html_attribute_escaping_prevents_markup_injection() {
        assert_eq!(
            escape_html_attribute("x'\"&<>"),
            "x&#39;&quot;&amp;&lt;&gt;"
        );
    }
}
