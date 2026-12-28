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

/// Lista persistida em `biblioteca/avisos.json`.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct AvisosDeck {
    pub items: Vec<AvisoItem>,
    pub clock_image_path: Option<String>,
}

impl AvisosDeck {
    pub fn load(path: &Path) -> Result<Self, String> {
        if !path.exists() {
            return Ok(Self::default());
        }
        let json = std::fs::read_to_string(path)
            .map_err(|error| format!("Não foi possível ler {}: {error}", path.display()))?;
        serde_json::from_str(&json)
            .map_err(|error| format!("Arquivo de avisos inválido {}: {error}", path.display()))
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
        .request_repaint_after(std::time::Duration::from_secs(1));
    ui.painter().rect_filled(ui.max_rect(), 0.0, Color32::BLACK);

    if clock_mode {
        match app.avisos.clock_image_path.as_deref() {
            Some(path) => draw_image_clock(ui, path),
            None => show_stage_error(ui, "Nenhuma imagem foi configurada para o relógio."),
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
        show_stage_error(ui, "A lista de avisos está vazia.");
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

fn draw_image_clock(ui: &mut egui::Ui, path: &str) {
    draw_image(ui, path);
    let rect = ui.max_rect();
    let clock = crate::presenter::local_clock_hhmm();
    let font_size = (rect.height() * 0.12).clamp(58.0, 128.0);
    let clock_rect = Rect::from_min_size(
        pos2(
            rect.right() - font_size * 3.2,
            rect.bottom() - font_size * 1.65,
        ),
        vec2(font_size * 2.9, font_size * 1.25),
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
        Color32::WHITE,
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

fn show_controls(app: &mut crate::app::CatholicLyricsApp, ctx: &egui::Context) -> bool {
    let id = egui::ViewportId::from_hash_of("slides-avisos-control");
    let builder = egui::ViewportBuilder::default()
        .with_title("Catholic Lyrics · Controle de avisos")
        .with_inner_size([460.0, 220.0])
        .with_min_inner_size([360.0, 180.0])
        .with_resizable(false)
        .with_monitor(0);
    let mut exit = false;
    ctx.show_viewport_immediate(id, builder, |ui, _class| {
        if ui.input(|input| input.viewport().close_requested()) {
            exit = true;
            return;
        }
        egui::CentralPanel::default().show(ui, |ui| {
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
                    ui.add_space(10.0);
                    ui.horizontal(|ui| {
                        if ui
                            .add_enabled(current > 0, egui::Button::new("◀ Anterior"))
                            .clicked()
                        {
                            app.avisos_player.previous();
                        }
                        if ui
                            .add_enabled(current + 1 < total, egui::Button::new("Próximo ▶"))
                            .clicked()
                        {
                            app.avisos_player.advance();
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
                    ui.heading("Imagem + relógio");
                    ui.label(crate::presenter::local_clock_hhmm());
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
    fn avisos_deck_roundtrips_text_images_local_video_and_youtube() {
        let deck = AvisosDeck {
            items: vec![
                AvisoItem::text("Aviso", "Reunião após a missa"),
                AvisoItem::image("Cartaz", "cartaz.png"),
                AvisoItem::video("Vídeo", "video.mp4"),
                AvisoItem::youtube("Canal", "https://youtu.be/abcdefghijk"),
            ],
            clock_image_path: Some("fundo.png".into()),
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
            clock_image_path: Some("imagem.png".to_string()),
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
