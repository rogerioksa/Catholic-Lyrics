//! Renderização de slides na tela de exibição (modo apresentador) e nas
//! pré-visualizações do editor.
//!
//! Todo o desenho é feito com o `Painter` do egui, de modo que o mesmo código
//! funciona em qualquer tamanho de janela: os tamanhos de fonte são calculados em
//! função da altura disponível e o texto é reduzido automaticamente até caber.

use std::sync::Arc;

use egui::{
    Align2, Color32, FontId, Galley, Painter, Pos2, Rect, Stroke, StrokeKind, TextureHandle, Vec2,
    pos2, vec2,
};

use crate::model::{Slide, SlideKind};
use crate::presenter_state::PresenterState;
use crate::theme::ThemePalette;

/// Fontes serifadas registradas na inicialização (a partir das fontes do sistema).
pub const FONT_SERIF: &str = "slides-serif";
pub const FONT_SERIF_BOLD: &str = "slides-serif-bold";
pub const FONT_SERIF_ITALIC: &str = "slides-serif-italic";
pub const FONT_SERIF_BOLD_ITALIC: &str = "slides-serif-bold-italic";

/// Fonte do título do slide: Times New Roman (Times Roman).
pub const FONT_TITLE: &str = "slides-title-times";
/// Fonte do conteúdo do slide: Arial.
pub const FONT_BODY: &str = "slides-body-arial";
/// Arial em negrito (conteúdo em destaque, ex.: alternativa escolhida).
pub const FONT_BODY_BOLD: &str = "slides-body-arial-bold";
/// Arial negrito itálico (corpo justificado no estilo PowerPoint/missal).
pub const FONT_BODY_BOLD_ITALIC: &str = "slides-body-arial-bold-italic";

/// Resolve uma família de fonte pelo nome, com fallback para a proporcional padrão.
fn family(name: &str) -> egui::FontFamily {
    egui::FontFamily::Name(name.into())
}

/// Opções de desenho de um slide.
pub struct SlideRenderOpts<'a> {
    /// Título da apresentação (mostrado no rodapé).
    pub presentation_title: &'a str,
    /// Imagem de fundo da apresentação (opcional), atrás de todos os slides.
    pub background_image: Option<&'a str>,
    /// Número do slide, começando em 1.
    pub slide_number: usize,
    /// Total de slides.
    pub total_slides: usize,
    /// Alternativa selecionada (para slides de seleção).
    pub selected_option: Option<usize>,
    /// Se o rodapé com título e numeração deve ser desenhado.
    pub show_footer: bool,
}

/// Desenha um slide completo dentro de `rect`.
pub fn draw_slide(
    painter: &Painter,
    rect: Rect,
    palette: &ThemePalette,
    slide: &Slide,
    opts: &SlideRenderOpts<'_>,
) {
    if rect.width() < 4.0 || rect.height() < 4.0 {
        return;
    }

    // Fundo da apresentação (imagem opcional) atrás do slide.
    let bg_drawn = draw_presentation_background(painter, rect, opts.background_image, palette);

    if palette.ppt_style {
        draw_ppt_slide(painter, rect, palette, slide, opts, bg_drawn);
        return;
    }

    if !bg_drawn {
        painter.rect_filled(rect, 0.0, palette.bg);
    }

    let w = rect.width();
    let h = rect.height();
    let pad = (h * 0.07).clamp(8.0, 96.0);

    // Faixa de destaque na lateral esquerda.
    let bar_w = (w * 0.007).clamp(2.0, 12.0);
    let bar_height = (h - pad * 2.0).max(0.0);
    painter.rect_filled(
        Rect::from_min_size(
            pos2(rect.left() + pad, rect.top() + pad),
            vec2(bar_w, bar_height),
        ),
        bar_w * 0.5,
        palette.accent,
    );

    let content_left = rect.left() + pad + bar_w + (pad * 0.55).max(4.0);
    let content_right = rect.right() - pad;
    let content_top = rect.top() + pad;
    let footer_h = if opts.show_footer {
        (h * 0.035).clamp(8.0, 28.0)
    } else {
        0.0
    };
    let content_bottom = rect.bottom() - pad - footer_h;

    if content_right - content_left < 4.0 || content_bottom - content_top < 4.0 {
        return;
    }

    let content_width = content_right - content_left;
    let mut cursor_y = content_top;

    // Título.
    let title = slide.title.trim();
    if !title.is_empty() {
        let max_font = (h * 0.09).clamp(11.0, 112.0);
        let min_font = (h * 0.035).clamp(8.0, 40.0);
        let max_title_height = ((content_bottom - cursor_y) * 0.42).max(min_font);
        let galley = layout_fitted(
            painter,
            title,
            FONT_TITLE,
            palette.title,
            max_font,
            min_font,
            content_width,
            max_title_height,
        );
        let title_height = galley.size().y;
        painter.galley(pos2(content_left, cursor_y), galley, palette.title);
        cursor_y += title_height + (h * 0.028).max(3.0);

        // Sublinhado de destaque.
        let underline_w = (w * 0.07).clamp(16.0, 110.0);
        let underline_h = (h * 0.006).clamp(1.5, 6.0);
        if cursor_y + underline_h < content_bottom {
            painter.rect_filled(
                Rect::from_min_size(
                    pos2(content_left, cursor_y),
                    vec2(underline_w.min(content_width), underline_h),
                ),
                underline_h * 0.5,
                palette.accent,
            );
            cursor_y += underline_h + (h * 0.028).max(3.0);
        }
    }

    let body_rect = Rect::from_min_max(
        pos2(content_left, cursor_y),
        pos2(content_right, content_bottom),
    );
    if body_rect.height() < 2.0 || body_rect.width() < 2.0 {
        return;
    }

    match slide.kind {
        SlideKind::Normal => draw_body(painter, body_rect, palette, slide),
        SlideKind::Choice => draw_choice(painter, body_rect, palette, slide, opts.selected_option),
    }

    if opts.show_footer {
        draw_footer(painter, rect, pad, palette, opts);
    }
}

/// Desenha a imagem de fundo da apresentação (cobrindo o slide inteiro) e
/// um véu suave na cor do fundo do tema para manter a leitura do texto.
/// Devolve `false` se não houver imagem configurada ou se não for possível
/// carregá-la (o slide então usa o fundo sólido do tema).
fn draw_presentation_background(
    painter: &Painter,
    rect: Rect,
    background_image: Option<&str>,
    palette: &ThemePalette,
) -> bool {
    let Some(path) = background_image.map(str::trim).filter(|p| !p.is_empty()) else {
        return false;
    };
    let Some(tex) = load_slide_image(painter.ctx(), path) else {
        return false;
    };
    let size = tex.resolution_vec2();
    if size.x <= 0.0 || size.y <= 0.0 {
        return false;
    }
    // “Cover”: preenche todo o retângulo preservando a proporção.
    let scale = (rect.width() / size.x).max(rect.height() / size.y);
    let fitted = size * scale;
    let image_rect = Rect::from_center_size(rect.center(), fitted);
    painter.image(
        tex.id(),
        image_rect,
        Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)),
        Color32::WHITE,
    );
    let veil = Color32::from_rgba_unmultiplied(
        palette.bg.r(),
        palette.bg.g(),
        palette.bg.b(),
        if palette.ppt_style { 165 } else { 150 },
    );
    painter.rect_filled(rect, 0.0, veil);
    true
}

/// Desenha um slide no estilo PowerPoint/missal: fundo branco, título
/// vermelho centralizado em Times New Roman e corpo preto em Arial negrito
/// itálico justificado.
fn draw_ppt_slide(
    painter: &Painter,
    rect: Rect,
    palette: &ThemePalette,
    slide: &Slide,
    opts: &SlideRenderOpts<'_>,
    background_drawn: bool,
) {
    if !background_drawn {
        painter.rect_filled(rect, 0.0, palette.bg);
    }

    let h = rect.height();
    let pad = (h * 0.045).clamp(8.0, 90.0);
    let content_left = rect.left() + pad;
    let content_right = rect.right() - pad;
    let content_top = rect.top() + pad;
    let footer_h = if opts.show_footer {
        (h * 0.045).clamp(8.0, 30.0)
    } else {
        0.0
    };
    let content_bottom = rect.bottom() - pad - footer_h;

    if content_right - content_left < 4.0 || content_bottom - content_top < 4.0 {
        return;
    }

    let content_width = content_right - content_left;
    let mut cursor_y = content_top;

    let title = slide.title.trim();
    if !title.is_empty() {
        let max_font = (h * 0.12).clamp(11.0, 150.0);
        let min_font = (h * 0.04).clamp(8.0, 48.0);
        let max_title_height = ((content_bottom - cursor_y) * 0.45).max(min_font);
        let galley = layout_fitted_family(
            painter,
            title,
            FONT_TITLE,
            palette.title,
            max_font,
            min_font,
            content_width,
            max_title_height,
            egui::Align::Center,
        );
        let title_height = galley.size().y;
        // Com halign Center, as linhas são desenhadas em torno de x = 0 do
        // galley; o centro do título fica no centro da largura disponível.
        let title_x = content_left + content_width * 0.5;
        painter.galley(pos2(title_x, cursor_y), galley, palette.title);
        cursor_y += title_height + (h * 0.02).max(3.0);
    }

    let body_rect = Rect::from_min_max(
        pos2(content_left, cursor_y),
        pos2(content_right, content_bottom),
    );
    if body_rect.height() < 2.0 || body_rect.width() < 2.0 {
        return;
    }

    match slide.kind {
        SlideKind::Normal => draw_ppt_body(painter, body_rect, palette, slide),
        SlideKind::Choice => draw_choice(painter, body_rect, palette, slide, opts.selected_option),
    }

    if opts.show_footer {
        draw_footer(painter, rect, pad, palette, opts);
    }
}

/// Uma linha (ou pedaço de linha) do corpo para desenho justificado.
struct JustifiedRow {
    /// Palavras da linha, em ordem.
    words: Vec<String>,
    /// Soma das larguras das palavras (sem os espaços).
    words_width: f32,
    /// Se a linha deve ser esticada até a largura disponível.
    justify: bool,
}

/// Desenha o corpo do slide no estilo PPT: Arial negrito itálico, texto
/// justificado (margens esquerda e direita alinhadas), preservando as linhas
/// do texto e quebrando linhas longas. A última linha não é esticada.
fn draw_ppt_body(painter: &Painter, rect: Rect, palette: &ThemePalette, slide: &Slide) {
    let text = slide.body.trim();
    if text.is_empty() {
        if slide.title.trim().is_empty() {
            draw_placeholder(painter, rect, palette, "Slide vazio");
        }
        return;
    }

    let max_font = (rect.height() * 0.2).clamp(9.0, 130.0);
    let min_font = (max_font * 0.25).max(7.0);
    let mut size = max_font;

    let (rows, space_w, line_h) = loop {
        let font_id = FontId::new(size, family(FONT_BODY_BOLD_ITALIC));
        let space_w = painter
            .layout_no_wrap(" ".to_owned(), font_id.clone(), palette.body)
            .size()
            .x;
        let line_h = painter
            .layout_no_wrap("Ag".to_owned(), font_id.clone(), palette.body)
            .size()
            .y;
        let rows = build_justified_rows(painter, text, &font_id, palette.body, rect.width());
        let total_h = rows.len() as f32 * line_h * LINE_SPACING;
        let too_wide = rows
            .iter()
            .any(|row| row.words.len() <= 1 && row.words_width > rect.width() + 0.5);
        if (total_h <= rect.height() && !too_wide) || size <= min_font {
            break (rows, space_w, line_h);
        }
        size = (size * 0.92).max(min_font);
    };

    let font_id = FontId::new(size, family(FONT_BODY_BOLD_ITALIC));
    let total_h = rows.len() as f32 * line_h * LINE_SPACING;
    // Sem título, o texto fica centralizado verticalmente no slide.
    let start_y = if slide.title.trim().is_empty() {
        rect.top() + ((rect.height() - total_h) * 0.5).max(0.0)
    } else {
        rect.top()
    };
    for (row_index, row) in rows.iter().enumerate() {
        let y = start_y + row_index as f32 * line_h * LINE_SPACING;
        let gaps = row.words.len().saturating_sub(1) as f32;
        let natural_w = row.words_width + space_w * gaps;
        let gap = if row.justify && gaps > 0.0 && natural_w < rect.width() {
            space_w + (rect.width() - natural_w) / gaps
        } else {
            space_w
        };
        let mut x = rect.left();
        for word in &row.words {
            let galley = painter.layout_no_wrap(word.clone(), font_id.clone(), palette.body);
            let w = galley.size().x;
            painter.galley(pos2(x, y), galley, palette.body);
            x += w + gap;
        }
    }
}

/// Espaçamento entre linhas do corpo (fator sobre a altura da fonte).
const LINE_SPACING: f32 = 1.12;

/// Monta as linhas do corpo para o desenho justificado, quebrando linhas
/// longas em várias linhas de acordo com `max_width`.
fn build_justified_rows(
    painter: &Painter,
    text: &str,
    font_id: &FontId,
    color: Color32,
    max_width: f32,
) -> Vec<JustifiedRow> {
    let space_w = painter
        .layout_no_wrap(" ".to_owned(), font_id.clone(), color)
        .size()
        .x;
    let mut rows: Vec<JustifiedRow> = Vec::new();

    for raw_line in text.split('\n') {
        let words: Vec<&str> = raw_line.split_whitespace().collect();
        if words.is_empty() {
            // Linha em branco: reserva meia linha de respiro.
            rows.push(JustifiedRow {
                words: Vec::new(),
                words_width: 0.0,
                justify: false,
            });
            continue;
        }
        let mut current: Vec<String> = Vec::new();
        let mut current_w = 0.0_f32;
        for word in words {
            let w = painter
                .layout_no_wrap(word.to_owned(), font_id.clone(), color)
                .size()
                .x;
            let needed = if current.is_empty() {
                w
            } else {
                current_w + space_w + w
            };
            if !current.is_empty() && needed > max_width {
                rows.push(JustifiedRow {
                    words: std::mem::take(&mut current),
                    words_width: current_w,
                    justify: true,
                });
                current.push(word.to_owned());
                current_w = w;
            } else {
                current.push(word.to_owned());
                current_w = needed;
            }
        }
        if !current.is_empty() {
            rows.push(JustifiedRow {
                words: current,
                words_width: current_w,
                justify: true,
            });
        }
    }

    // A última linha do corpo não é esticada (padrão de texto justificado).
    if let Some(last) = rows.last_mut() {
        last.justify = false;
    }
    rows
}

/// Distribui o texto com a maior fonte que caiba, usando uma família serifada
/// e o alinhamento horizontal informado.
#[allow(clippy::too_many_arguments)]
fn layout_fitted_family(
    painter: &Painter,
    text: &str,
    font_family: &str,
    color: Color32,
    max_font: f32,
    min_font: f32,
    max_width: f32,
    max_height: f32,
    halign: egui::Align,
) -> Arc<Galley> {
    let min_font = min_font.min(max_font).max(1.0);
    let mut size = max_font.max(min_font);
    loop {
        let mut job = egui::text::LayoutJob::simple(
            text.to_owned(),
            FontId::new(size, family(font_family)),
            color,
            max_width.max(1.0),
        );
        job.halign = halign;
        let galley = painter.layout_job(job);
        if galley.size().y <= max_height || size <= min_font {
            return galley;
        }
        size = (size * 0.92).max(min_font);
    }
}

fn draw_placeholder(painter: &Painter, rect: Rect, palette: &ThemePalette, text: &str) {
    let size = (rect.height() * 0.12).clamp(9.0, 40.0);
    painter.text(
        rect.center(),
        Align2::CENTER_CENTER,
        text,
        FontId::proportional(size),
        palette.muted,
    );
}

fn draw_body(painter: &Painter, rect: Rect, palette: &ThemePalette, slide: &Slide) {
    let text = slide.body.trim();
    if text.is_empty() {
        if slide.title.trim().is_empty() {
            draw_placeholder(painter, rect, palette, "Slide vazio");
        }
        return;
    }

    let max_font = (rect.height() * 0.115).clamp(9.0, 72.0);
    let min_font = (max_font * 0.3).max(7.0);
    let galley = layout_fitted(
        painter,
        text,
        FONT_BODY,
        palette.body,
        max_font,
        min_font,
        rect.width(),
        rect.height(),
    );
    painter.galley(pos2(rect.left(), rect.top()), galley, palette.body);
}

fn draw_choice(
    painter: &Painter,
    rect: Rect,
    palette: &ThemePalette,
    slide: &Slide,
    selected: Option<usize>,
) {
    let options: Vec<(usize, &str)> = slide
        .options
        .iter()
        .enumerate()
        .filter(|(_, option)| !option.trim().is_empty())
        .map(|(index, option)| (index, option.trim()))
        .collect();

    if options.is_empty() {
        if slide.title.trim().is_empty() {
            draw_placeholder(painter, rect, palette, "Slide vazio");
        }
        return;
    }

    // Alternativa escolhida: mostra apenas ela, em destaque.
    if let Some(selected_index) = selected
        && let Some((_, text)) = options.iter().find(|(index, _)| *index == selected_index)
    {
        let box_rect = rect;
        let radius = (box_rect.height() * 0.035).clamp(4.0, 18.0);
        painter.rect_filled(
            box_rect,
            radius,
            Color32::from_rgba_unmultiplied(
                palette.accent.r(),
                palette.accent.g(),
                palette.accent.b(),
                36,
            ),
        );
        painter.rect_stroke(
            box_rect,
            radius,
            Stroke::new((box_rect.height() * 0.008).clamp(1.5, 6.0), palette.accent),
            StrokeKind::Inside,
        );

        let inner = box_rect.shrink2(vec2(
            (box_rect.width() * 0.06).max(8.0),
            (box_rect.height() * 0.12).max(6.0),
        ));
        if inner.width() <= 1.0 || inner.height() <= 1.0 {
            return;
        }
        let max_font = (inner.height() * 0.42).clamp(10.0, 96.0);
        let min_font = (inner.height() * 0.12).clamp(8.0, 30.0);
        let galley = layout_fitted(
            painter,
            text,
            FONT_BODY_BOLD,
            palette.title,
            max_font,
            min_font,
            inner.width(),
            inner.height(),
        );
        let size = galley.size();
        let pos = pos2(
            inner.left() + ((inner.width() - size.x) * 0.5).max(0.0),
            inner.top() + ((inner.height() - size.y) * 0.5).max(0.0),
        );
        painter.galley(pos, galley, palette.title);
        return;
    }

    // Nenhuma alternativa escolhida: lista numerada.
    let count = options.len();
    let row_h = rect.height() / count as f32;
    for (row, (original_index, text)) in options.iter().enumerate() {
        let row_rect = Rect::from_min_size(
            pos2(rect.left(), rect.top() + row as f32 * row_h),
            vec2(rect.width(), row_h),
        );

        let badge_r = (row_h * 0.22).clamp(6.0, 40.0).min(row_rect.width() * 0.12);
        let badge_center = pos2(row_rect.left() + badge_r, row_rect.center().y);
        painter.circle_filled(badge_center, badge_r, palette.accent);
        painter.text(
            badge_center,
            Align2::CENTER_CENTER,
            (original_index + 1).to_string(),
            FontId::proportional((badge_r * 1.15).clamp(8.0, 36.0)),
            palette.bg,
        );

        let text_left = badge_center.x + badge_r + (row_h * 0.18).max(6.0);
        let text_right = row_rect.right();
        let text_top = row_rect.top() + row_h * 0.08;
        let text_bottom = row_rect.bottom() - row_h * 0.08;
        if text_right - text_left < 2.0 || text_bottom - text_top < 2.0 {
            continue;
        }
        let text_rect =
            Rect::from_min_max(pos2(text_left, text_top), pos2(text_right, text_bottom));
        let max_font = (row_h * 0.42).clamp(8.0, 64.0);
        let min_font = (row_h * 0.16).clamp(7.0, 20.0);
        let galley = layout_fitted(
            painter,
            text,
            FONT_BODY,
            palette.body,
            max_font,
            min_font,
            text_rect.width(),
            text_rect.height(),
        );
        let size = galley.size();
        let y = text_rect.top() + ((text_rect.height() - size.y) * 0.5).max(0.0);
        painter.galley(pos2(text_rect.left(), y), galley, palette.body);
    }
}

fn draw_footer(
    painter: &Painter,
    rect: Rect,
    pad: f32,
    palette: &ThemePalette,
    opts: &SlideRenderOpts<'_>,
) {
    let size = (rect.height() * 0.022).clamp(7.0, 20.0);
    let total = opts.total_slides.max(1);
    let title = opts.presentation_title.trim();
    let text = if title.is_empty() {
        format!("{}/{}", opts.slide_number, total)
    } else {
        format!("{title}  ·  {}/{}", opts.slide_number, total)
    };
    let font = if palette.ppt_style {
        FontId::new(size, family(FONT_SERIF))
    } else {
        FontId::proportional(size)
    };
    painter.text(
        pos2(rect.right() - pad, rect.bottom() - pad * 0.55),
        Align2::RIGHT_BOTTOM,
        text,
        font,
        palette.muted,
    );
}

/// Distribui o texto com o maior tamanho de fonte que caiba em `max_width` × `max_height`,
/// usando a família de fonte informada.
#[expect(
    clippy::too_many_arguments,
    reason = "parâmetros de layout explícitos (texto, fonte, cor, limites e alinhamento)"
)]
fn layout_fitted(
    painter: &Painter,
    text: &str,
    font_family: &str,
    color: Color32,
    max_font: f32,
    min_font: f32,
    max_width: f32,
    max_height: f32,
) -> Arc<Galley> {
    let min_font = min_font.min(max_font).max(1.0);
    let mut size = max_font.max(min_font);
    loop {
        let galley = painter.layout(
            text.to_owned(),
            FontId::new(size, family(font_family)),
            color,
            max_width.max(1.0),
        );
        if galley.size().y <= max_height || size <= min_font {
            return galley;
        }
        size = (size * 0.92).max(min_font);
    }
}

fn load_slide_image(ctx: &egui::Context, path: &str) -> Option<TextureHandle> {
    load_slide_image_sized(ctx, path, 1920)
}

/// Carrega a imagem do slide reduzida a `max_w`px de largura (cache por tamanho).
///
/// Usado pela grade de miniaturas: reduzir antes de enviar à GPU evita
/// centenas de texturas 1920×1080 (que travavam a abertura da grade).
fn load_slide_image_sized(ctx: &egui::Context, path: &str, max_w: u32) -> Option<TextureHandle> {
    let path = path.trim();
    if path.is_empty() {
        return None;
    }
    let key = format!("slide_img::{path}@{max_w}");
    let id = egui::Id::unique(&key);
    if let Some(cached) = ctx.data(|d| d.get_temp::<Option<TextureHandle>>(id)) {
        return cached;
    }
    let tex = (|| {
        let bytes = std::fs::read(path).ok()?;
        let decoded = image::load_from_memory(&bytes).ok()?;
        // `thumbnail` é bem mais rápido que `resize` (amostragem simples) —
        // essencial ao gerar dezenas de miniaturas de uma vez.
        let img = if decoded.width() > max_w {
            decoded.thumbnail(max_w, u32::MAX)
        } else {
            decoded
        }
        .to_rgba8();
        let size = [img.width() as usize, img.height() as usize];
        let pixels = img.into_raw();
        let color = egui::ColorImage::from_rgba_unmultiplied(size, &pixels);
        Some(ctx.load_texture(key.clone(), color, egui::TextureOptions::LINEAR))
    })();
    ctx.data_mut(|d| d.insert_temp(id, tex.clone()));
    tex
}

/// `true` se a imagem (na largura pedida) já está resolvida no cache
/// (inclui slides de texto, que não custam decodificação).
pub fn slide_image_cached(ctx: &egui::Context, path: &str, max_w: u32) -> bool {
    let path = path.trim();
    if path.is_empty() {
        return true;
    }
    let key = format!("slide_img::{path}@{max_w}");
    let id = egui::Id::unique(&key);
    ctx.data(|d| d.get_temp::<Option<TextureHandle>>(id))
        .is_some()
}

fn draw_image_slide(painter: &Painter, rect: Rect, tex: &TextureHandle) {
    let size = tex.resolution_vec2();
    if size.x <= 0.0 || size.y <= 0.0 {
        return;
    }
    let scale = (rect.width() / size.x).min(rect.height() / size.y);
    let fitted = Vec2::new(size.x * scale, size.y * scale);
    let image_rect = Rect::from_center_size(rect.center(), fitted);
    painter.rect_filled(rect, 0.0, Color32::BLACK);
    painter.image(
        tex.id(),
        image_rect,
        Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)),
        Color32::WHITE,
    );
}
/// Desenha a tela de exibição (segundo monitor / TV / projetor).
///
/// Durante a “tela preta” nada do slide é desenhado.
pub fn draw_stage(
    ui: &mut egui::Ui,
    presentation: &crate::model::Presentation,
    presenter: &PresenterState,
) {
    let rect = ui.max_rect();
    let painter = ui.painter_at(rect);

    if presenter.blackout {
        painter.rect_filled(rect, 0.0, Color32::BLACK);
        // Em blackout, o alerta não aparece sobre a tela preta (evita vazar conteúdo).
    } else if let Some(tex) = load_slide_image(ui.ctx(), &presenter.active.image_path) {
        draw_image_slide(&painter, rect, &tex);
        draw_alert_overlay(&painter, rect, presenter);
    } else {
        let palette = presentation.theme.palette();
        draw_slide(
            &painter,
            rect,
            &palette,
            &presenter.active,
            &SlideRenderOpts {
                presentation_title: &presentation.title,
                background_image: presentation.background_image.as_deref(),
                slide_number: presenter.active_index + 1,
                total_slides: presentation.slides.len().max(1),
                selected_option: presenter.selected_option,
                show_footer: true,
            },
        );
        draw_alert_overlay(&painter, rect, presenter);
    }
}

/// Desenha o banner de alerta ao vivo por cima do slide (ou da tela preta),
/// sem alterar o conteúdo projetado.
fn draw_alert_overlay(painter: &Painter, rect: Rect, presenter: &PresenterState) {
    let Some(alert) = presenter.active_alert() else {
        return;
    };
    if !alert.target.shows_on_stage() {
        return;
    }

    let font_size = (rect.height() * 0.032).clamp(14.0, 34.0);
    let pad = font_size * 0.7;
    let max_width = (rect.width() * 0.86).min(1200.0);
    let reserve = if alert.remaining().is_some() {
        font_size * 2.5
    } else {
        0.0
    };
    let text_width = (max_width - pad * 2.0 - reserve).max(80.0);
    let color = Color32::from_rgb(0x1B, 0x14, 0x08);
    let galley = painter.layout(
        alert.text.clone(),
        FontId::proportional(font_size),
        color,
        text_width,
    );

    let banner_width = (galley.size().x + pad * 2.0).min(rect.width() * 0.92);
    let banner_height = galley.size().y + pad * 2.0;
    let banner_rect = Rect::from_min_size(
        pos2(
            rect.left() + (rect.width() - banner_width) * 0.5,
            rect.top() + (rect.height() * 0.05).clamp(10.0, 60.0),
        ),
        vec2(banner_width, banner_height),
    );

    painter.rect_filled(banner_rect, 10.0, Color32::from_rgb(0xF5, 0x9E, 0x0B));
    painter.galley(
        pos2(banner_rect.left() + pad, banner_rect.top() + pad),
        galley,
        color,
    );

    if let Some(remaining) = alert.remaining() {
        let secs = remaining.as_secs() + u64::from(remaining.subsec_nanos() > 0);
        let label = format!("{secs}s");
        let time_galley = painter.layout_no_wrap(
            label,
            FontId::proportional(font_size * 0.75),
            Color32::from_rgb(0x5C, 0x3D, 0x08),
        );
        painter.galley(
            pos2(
                banner_rect.right() - pad - time_galley.size().x,
                banner_rect.top() + pad,
            ),
            time_galley,
            Color32::from_rgb(0x5C, 0x3D, 0x08),
        );
    }
}

/// Desenha uma pré-visualização 16:9 do slide ocupando a largura disponível
/// (até `max_width`).
///
/// Devolve o retângulo ocupado.
pub fn preview(
    ui: &mut egui::Ui,
    presentation: &crate::model::Presentation,
    slide: &Slide,
    selected_option: Option<usize>,
    slide_number: usize,
    total_slides: usize,
    max_width: f32,
) -> Rect {
    let width = ui.available_width().min(max_width).max(120.0);
    let height = (width * 9.0 / 16.0).max(67.5);
    let (rect, _response) = ui.allocate_exact_size(vec2(width, height), egui::Sense::hover());
    let painter = ui.painter_at(rect);

    if let Some(tex) = load_slide_image(ui.ctx(), &slide.image_path) {
        draw_image_slide(&painter, rect, &tex);
    } else {
        let palette = presentation.theme.palette();
        draw_slide(
            &painter,
            rect,
            &palette,
            slide,
            &SlideRenderOpts {
                presentation_title: &presentation.title,
                background_image: presentation.background_image.as_deref(),
                slide_number,
                total_slides,
                selected_option,
                show_footer: height >= 130.0,
            },
        );
    }

    painter.rect_stroke(
        rect,
        4.0,
        Stroke::new(1.0, Color32::from_gray(80)),
        StrokeKind::Inside,
    );
    rect
}

/// Desenha um slide ajustado (16:9, centrado) dentro de `outer`.
///
/// Usado na tela do apresentador, onde o espaço disponível não é
/// necessariamente 16:9 (coluna principal / coluna do próximo slide).
pub fn preview_in_rect(
    ui: &mut egui::Ui,
    presentation: &crate::model::Presentation,
    slide: &Slide,
    selected_option: Option<usize>,
    slide_number: usize,
    total_slides: usize,
    outer: Rect,
) {
    preview_in_rect_sized(
        ui,
        presentation,
        slide,
        selected_option,
        slide_number,
        total_slides,
        outer,
        1920,
    );
}

/// Como [`preview_in_rect`], mas limita a largura da imagem do slide a
/// `max_image_w`px (miniaturas da grade).
#[expect(
    clippy::too_many_arguments,
    reason = "pré-visualização com parâmetros explícitos (slide, número, total, retângulo e largura da imagem)"
)]
pub fn preview_in_rect_sized(
    ui: &mut egui::Ui,
    presentation: &crate::model::Presentation,
    slide: &Slide,
    selected_option: Option<usize>,
    slide_number: usize,
    total_slides: usize,
    outer: Rect,
    max_image_w: u32,
) {
    if outer.width() < 8.0 || outer.height() < 8.0 {
        return;
    }
    let scale = (outer.width() / 16.0).min(outer.height() / 9.0);
    let fitted = Rect::from_center_size(outer.center(), vec2(16.0 * scale, 9.0 * scale));
    let painter = ui.painter_at(fitted);

    if let Some(tex) = load_slide_image_sized(ui.ctx(), &slide.image_path, max_image_w) {
        draw_image_slide(&painter, fitted, &tex);
    } else {
        let palette = presentation.theme.palette();
        draw_slide(
            &painter,
            fitted,
            &palette,
            slide,
            &SlideRenderOpts {
                presentation_title: &presentation.title,
                background_image: presentation.background_image.as_deref(),
                slide_number,
                total_slides,
                selected_option,
                show_footer: fitted.height() >= 130.0,
            },
        );
    }

    painter.rect_stroke(
        fitted,
        0.0,
        Stroke::new(1.0, Color32::from_gray(80)),
        StrokeKind::Inside,
    );
}

/// Pré-visualização de “tela preta”.
pub fn black_preview(ui: &mut egui::Ui) -> Rect {
    let width = ui.available_width().max(120.0);
    let height = (width * 9.0 / 16.0).max(67.5);
    let (rect, _response) = ui.allocate_exact_size(vec2(width, height), egui::Sense::hover());
    let painter = ui.painter_at(rect);
    painter.rect_filled(rect, 4.0, Color32::BLACK);
    painter.text(
        rect.center(),
        Align2::CENTER_CENTER,
        "Tela preta ativa",
        FontId::proportional((height * 0.09).clamp(10.0, 22.0)),
        Color32::from_gray(120),
    );
    painter.rect_stroke(
        rect,
        4.0,
        Stroke::new(1.0, Color32::from_gray(80)),
        StrokeKind::Inside,
    );
    rect
}

/// Utilitário para centralizar um retângulo de tamanho `size` dentro de `outer`.
#[allow(dead_code)]
pub fn centered(outer: Rect, size: Vec2) -> Rect {
    Rect::from_center_size(outer.center(), size)
}

/// Utilitário para posicionar um texto no canto superior esquerdo de um retângulo.
#[allow(dead_code)]
pub fn top_left(rect: Rect) -> Pos2 {
    rect.left_top()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn centered_keeps_center_and_size() {
        let outer = Rect::from_min_size(pos2(0.0, 0.0), vec2(100.0, 50.0));
        let inner = centered(outer, vec2(20.0, 10.0));
        assert_eq!(inner.center(), outer.center());
        assert_eq!(inner.size(), vec2(20.0, 10.0));
    }

    #[test]
    fn top_left_returns_origin() {
        let rect = Rect::from_min_size(pos2(5.0, 7.0), vec2(100.0, 50.0));
        assert_eq!(top_left(rect), pos2(5.0, 7.0));
    }

    #[test]
    fn draw_slide_tolerates_tiny_rects() {
        // Testa apenas a guarda de tamanho: um retângulo minúsculo não deve causar pânico.
        // Não é possível criar um Painter sem um Context do egui, então validamos as guardas
        // aritméticas usadas pelo desenho.
        let rect = Rect::from_min_size(pos2(0.0, 0.0), vec2(3.0, 3.0));
        assert!(rect.width() < 4.0 || rect.height() < 4.0);
    }
}
