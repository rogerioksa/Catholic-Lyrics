//! Interface do modo apresentador: barra de controle, pré-visualizações,
//! janela de exibição (segundo monitor) e edição ao vivo.

use std::path::PathBuf;

#[cfg(not(windows))]
use std::time::{SystemTime, UNIX_EPOCH};

use egui::{Color32, RichText, Stroke, StrokeKind, pos2, vec2};

use crate::app::CatholicLyricsApp;
use crate::editor::{self, ACCENT, ACCENT_DARK, WARNING_COLOR};
use crate::model::{NO_SECTION_LABEL, Severity, SlideKind, section_label};
use crate::presenter_state::{AlertDuration, AlertTarget};
use crate::render;

/// Fundo escuro da tela do apresentador (estilo PowerPoint).
const BG: Color32 = Color32::from_rgb(0x1B, 0x1B, 0x1B);
const FG_DIM: Color32 = Color32::from_rgb(0xC8, 0xC8, 0xC8);
const LINE: Color32 = Color32::from_rgb(0x3A, 0x3A, 0x3A);

/// Desenha o modo apresentador completo, no layout da tela do apresentador
/// do PowerPoint: slide atual à esquerda, próximo slide e anotações à
/// direita, cronômetro/relógio no topo e navegação embaixo.
pub fn show_presenter(app: &mut CatholicLyricsApp, ui: &mut egui::Ui) {
    // Mantém cronômetro, relógio e expiração do alerta atualizando.
    ui.ctx()
        .request_repaint_after(std::time::Duration::from_millis(200));
    app.presenter.clear_expired_alert();

    let exit_from_keys = handle_keys(app, ui.ctx());
    if exit_from_keys {
        app.exit_presenter();
        // Apresentador isolado (aberto em outro processo pelo editor): ao
        // sair do apresentador, fecha apenas este processo.
        if app.presenter_isolated {
            ui.ctx().send_viewport_cmd(egui::ViewportCommand::Close);
        }
        return;
    }

    let exit_from_stage = show_stage(app, ui.ctx());
    if exit_from_stage {
        app.exit_presenter();
        if app.presenter_isolated {
            ui.ctx().send_viewport_cmd(egui::ViewportCommand::Close);
        }
        return;
    }

    if app.presenter.slide_grid_open {
        grid_panel(app, ui);
        return;
    }

    right_panel(app, ui);
    bottom_bar(app, ui);
    main_panel(app, ui);
    if app.presenter.edit_open {
        edit_window(app, ui.ctx());
    }
    if app.presenter.alert_open {
        alert_window(app, ui.ctx());
    }
}

/// Hora local atual como `HH:MM:SS` (relógio no topo da tela do apresentador).
#[cfg(windows)]
pub(crate) fn local_clock_hms() -> String {
    #[repr(C)]
    struct Systemtime {
        year: u16,
        month: u16,
        day_of_week: u16,
        day: u16,
        hour: u16,
        minute: u16,
        second: u16,
        milliseconds: u16,
    }
    unsafe extern "system" {
        fn GetLocalTime(st: *mut Systemtime);
    }
    let mut st = Systemtime {
        year: 0,
        month: 0,
        day_of_week: 0,
        day: 0,
        hour: 0,
        minute: 0,
        second: 0,
        milliseconds: 0,
    };
    unsafe { GetLocalTime(&mut st) };
    format!("{:02}:{:02}:{:02}", st.hour, st.minute, st.second)
}

/// Hora atual como `HH:MM:SS` em UTC (fora do Windows).
#[cfg(not(windows))]
pub(crate) fn local_clock_hms() -> String {
    let secs = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs() % 86_400)
        .unwrap_or(0);
    format!(
        "{:02}:{:02}:{:02}",
        secs / 3600,
        (secs % 3600) / 60,
        secs % 60
    )
}

/// Data/hora local como `dd/mm/aaaa hh:mm` (histórico de apresentações).
#[cfg(windows)]
pub(crate) fn local_datetime_br() -> String {
    #[repr(C)]
    struct Systemtime {
        year: u16,
        month: u16,
        day_of_week: u16,
        day: u16,
        hour: u16,
        minute: u16,
        second: u16,
        milliseconds: u16,
    }
    unsafe extern "system" {
        fn GetLocalTime(st: *mut Systemtime);
    }
    let mut st = Systemtime {
        year: 0,
        month: 0,
        day_of_week: 0,
        day: 0,
        hour: 0,
        minute: 0,
        second: 0,
        milliseconds: 0,
    };
    unsafe { GetLocalTime(&mut st) };
    format!(
        "{:02}/{:02}/{} {:02}:{:02}",
        st.day, st.month, st.year, st.hour, st.minute
    )
}

/// Data/hora em UTC como `dd/mm/aaaa hh:mm` (fora do Windows).
#[cfg(not(windows))]
pub(crate) fn local_datetime_br() -> String {
    let secs = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0) as i64;
    let days = secs.div_euclid(86_400);
    let tod = secs.rem_euclid(86_400);
    // Algoritmo civil a partir dos dias desde 1970-01-01 (Howard Hinnant).
    let z = days + 719_468;
    let era = if z >= 0 { z } else { z - 146_096 } / 146_097;
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let y = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let year = if m <= 2 { y + 1 } else { y };
    format!(
        "{d:02}/{m:02}/{year} {:02}:{:02}",
        tod / 3600,
        (tod % 3600) / 60
    )
}

/// Duração no formato do cronômetro do PowerPoint: `0:00:06`.
fn format_hms(duration: std::time::Duration) -> String {
    let total = duration.as_secs();
    format!(
        "{}:{:02}:{:02}",
        total / 3600,
        (total % 3600) / 60,
        total % 60
    )
}

/// Atalhos globais do modo apresentador. Devolve `true` se pediu para sair.
fn handle_keys(app: &mut CatholicLyricsApp, ctx: &egui::Context) -> bool {
    // Enquanto um campo de texto está em foco, as teclas editam o texto.
    if ctx.egui_wants_keyboard_input() {
        return false;
    }

    let (next, prev, first, last, blackout, fullscreen, grid, edit, alert, exit) =
        ctx.input_mut(|input| {
            (
                input.consume_key(egui::Modifiers::NONE, egui::Key::ArrowRight)
                    || input.consume_key(egui::Modifiers::NONE, egui::Key::PageDown)
                    || input.consume_key(egui::Modifiers::NONE, egui::Key::Space)
                    || input.consume_key(egui::Modifiers::NONE, egui::Key::Enter)
                    || input.consume_key(egui::Modifiers::NONE, egui::Key::ArrowDown)
                    || input.consume_key(egui::Modifiers::NONE, egui::Key::N),
                input.consume_key(egui::Modifiers::NONE, egui::Key::ArrowLeft)
                    || input.consume_key(egui::Modifiers::NONE, egui::Key::PageUp)
                    || input.consume_key(egui::Modifiers::NONE, egui::Key::ArrowUp)
                    || input.consume_key(egui::Modifiers::NONE, egui::Key::Backspace)
                    || input.consume_key(egui::Modifiers::NONE, egui::Key::P),
                input.consume_key(egui::Modifiers::NONE, egui::Key::Home),
                input.consume_key(egui::Modifiers::NONE, egui::Key::End),
                input.consume_key(egui::Modifiers::NONE, egui::Key::B)
                    || input.consume_key(egui::Modifiers::NONE, egui::Key::Period),
                input.consume_key(egui::Modifiers::NONE, egui::Key::F)
                    || input.consume_key(egui::Modifiers::NONE, egui::Key::F5),
                input.consume_key(egui::Modifiers::NONE, egui::Key::G),
                input.consume_key(egui::Modifiers::COMMAND, egui::Key::E),
                input.consume_key(egui::Modifiers::ALT, egui::Key::A),
                input.consume_key(egui::Modifiers::NONE, egui::Key::Escape),
            )
        });

    if next {
        app.presenter.next(&app.presentation);
    }
    if prev {
        app.presenter.prev(&app.presentation);
    }
    if first {
        app.presenter.first(&app.presentation);
    }
    if last {
        app.presenter.last(&app.presentation);
    }
    if blackout {
        app.presenter.toggle_blackout();
    }
    if fullscreen {
        app.presenter.toggle_fullscreen();
    }
    if grid {
        app.presenter.slide_grid_open = !app.presenter.slide_grid_open;
    }
    if edit {
        app.presenter.edit_open = !app.presenter.edit_open;
    }
    if alert {
        app.presenter.alert_open = !app.presenter.alert_open;
    }
    // Com a grade ou o compositor de alerta abertos, Esc apenas fecha a janela.
    if exit && app.presenter.slide_grid_open {
        app.presenter.slide_grid_open = false;
        return false;
    }
    if exit && app.presenter.alert_open {
        app.presenter.alert_open = false;
        return false;
    }
    exit
}

/// Ícones desenhados à mão (a fonte padrão não tem glifos geométricos
/// como ◀ ▶ ↺ ✎, que apareceriam como caixinhas).
#[derive(Clone, Copy, PartialEq, Eq)]
enum IconKind {
    Pause,
    Play,
    Restart,
    Prev,
    Next,
    Refresh,
    Blackout,
    /// Grade de miniaturas (ícone de quadrados do PowerPoint).
    Grid,
}

/// Botão só com ícone, desenhado com formas do painter. Devolve `true` se clicado.
fn icon_button(ui: &mut egui::Ui, kind: IconKind, tip: &str) -> bool {
    icon_button_stateful(ui, kind, tip, false)
}

/// Variante com estado ativo visível (ex.: tela preta ligada).
fn icon_button_stateful(ui: &mut egui::Ui, kind: IconKind, tip: &str, active: bool) -> bool {
    let (rect, response) = ui.allocate_exact_size(vec2(30.0, 30.0), egui::Sense::click());
    let painter = ui.painter_at(rect);
    if active {
        painter.rect_filled(rect, 6.0, ACCENT_DARK);
        painter.rect_stroke(rect, 6.0, Stroke::new(1.0, ACCENT), StrokeKind::Inside);
    } else if response.hovered() {
        painter.rect_filled(rect, 6.0, Color32::from_gray(55));
    }
    let c = rect.center();
    let stroke = Stroke::new(2.0, FG_DIM);
    match kind {
        IconKind::Pause => {
            painter.vline(c.x - 4.0, c.y - 8.0..=c.y + 8.0, stroke);
            painter.vline(c.x + 4.0, c.y - 8.0..=c.y + 8.0, stroke);
        }
        IconKind::Play | IconKind::Next => {
            painter.add(egui::Shape::convex_polygon(
                vec![
                    pos2(c.x - 6.0, c.y - 9.0),
                    pos2(c.x - 6.0, c.y + 9.0),
                    pos2(c.x + 9.0, c.y),
                ],
                FG_DIM,
                Stroke::NONE,
            ));
        }
        IconKind::Prev => {
            painter.add(egui::Shape::convex_polygon(
                vec![
                    pos2(c.x + 6.0, c.y - 9.0),
                    pos2(c.x + 6.0, c.y + 9.0),
                    pos2(c.x - 9.0, c.y),
                ],
                FG_DIM,
                Stroke::NONE,
            ));
        }
        IconKind::Restart => {
            painter.circle_stroke(c, 9.0, stroke);
            // Ponta da seta no topo, apontando para a direita.
            painter.add(egui::Shape::convex_polygon(
                vec![
                    pos2(c.x + 2.0, c.y - 13.0),
                    pos2(c.x + 12.0, c.y - 9.0),
                    pos2(c.x + 3.0, c.y - 5.0),
                ],
                FG_DIM,
                Stroke::NONE,
            ));
        }
        IconKind::Refresh => {
            painter.circle_stroke(c, 10.0, stroke);
            painter.hline(egui::Rangef::new(c.x - 5.0, c.x + 5.0), c.y, stroke);
            painter.vline(c.x, egui::Rangef::new(c.y - 5.0, c.y + 5.0), stroke);
        }
        IconKind::Blackout => {
            let r = egui::Rect::from_center_size(c, vec2(20.0, 14.0));
            painter.rect_stroke(r, 2.0, stroke, StrokeKind::Inside);
            painter.rect_filled(
                egui::Rect::from_min_size(r.min, vec2(10.0, 14.0)),
                0.0,
                FG_DIM,
            );
        }
        IconKind::Grid => {
            // Três quadrados preenchidos + um maior vazado (como no ícone da foto).
            painter.rect_filled(
                egui::Rect::from_min_size(pos2(c.x - 11.0, c.y - 11.0), vec2(8.0, 8.0)),
                1.0,
                FG_DIM,
            );
            painter.rect_filled(
                egui::Rect::from_min_size(pos2(c.x + 1.0, c.y - 11.0), vec2(8.0, 8.0)),
                1.0,
                FG_DIM,
            );
            painter.rect_filled(
                egui::Rect::from_min_size(pos2(c.x - 11.0, c.y - 1.0), vec2(8.0, 12.0)),
                1.0,
                FG_DIM,
            );
            painter.rect_stroke(
                egui::Rect::from_min_size(pos2(c.x + 1.0, c.y - 1.0), vec2(12.0, 12.0)),
                1.0,
                Stroke::new(2.5, FG_DIM),
                StrokeKind::Inside,
            );
        }
    }
    response.on_hover_text(tip).clicked()
}

/// Mostra a janela de exibição (segundo monitor / projetor).
/// Devolve `true` se o usuário pediu para sair com Esc dentro dessa janela.
fn show_stage(app: &mut CatholicLyricsApp, ctx: &egui::Context) -> bool {
    if !app.presenter.stage_open {
        return false;
    }

    let stage_id = egui::ViewportId::from_hash_of("slides-stage");
    let title = if app.presentation.title.trim().is_empty() {
        "Catholic Lyrics · Exibição".to_string()
    } else {
        format!(
            "Catholic Lyrics · Exibição — {}",
            app.presentation.title.trim()
        )
    };
    let builder = egui::ViewportBuilder::default()
        .with_title(title)
        .with_min_inner_size([480.0, 270.0])
        .with_resizable(true);

    // Importante: em tela cheia (monitor alvo) NÃO definimos `inner_size`; o egui
    // aplicaria esse tamanho depois de entrar em tela cheia, encolhendo a janela.
    let builder = match app.presenter.stage_monitor {
        Some(monitor) => builder
            .with_monitor(monitor)
            .with_fullscreen(true)
            .with_decorations(false),
        None => builder
            .with_inner_size([1280.0, 720.0])
            .with_fullscreen(false)
            .with_decorations(true),
    };
    // A apresentação imediata (emergência) sempre fica por cima das demais
    // janelas, garantindo prioridade na exibição.
    let builder = if app.presenter_priority {
        builder.with_always_on_top()
    } else {
        builder
    };

    let mut exit_requested = false;
    {
        let presentation = &app.presentation;
        let presenter = &mut app.presenter;
        ctx.show_viewport_immediate(stage_id, builder, |ui, _class| {
            render::draw_stage(ui, presentation, presenter);

            if ui.input(|input| input.viewport().close_requested()) {
                presenter.stage_open = false;
            }
            if ui.input(|input| input.key_pressed(egui::Key::Escape)) {
                exit_requested = true;
            }
        });
    }
    if app.presenter_priority && !app.presenter_stage_focused {
        app.presenter_stage_focused = true;
        ctx.send_viewport_cmd_to(stage_id, egui::ViewportCommand::Focus);
    }

    exit_requested
}

/// Painel direito: próximo slide e anotações ("Sem Anotações.").
fn right_panel(app: &mut CatholicLyricsApp, ui: &mut egui::Ui) {
    egui::Panel::right("presenter_right")
        .resizable(true)
        .default_size(380.0)
        .min_size(280.0)
        .frame(
            egui::Frame::new()
                .fill(BG)
                .inner_margin(egui::Margin::symmetric(14, 2)),
        )
        .show(ui, |ui| {
            // Linha vertical separando do slide atual.
            let rect = ui.max_rect();
            ui.painter_at(rect).line_segment(
                [
                    pos2(rect.left() + 0.5, rect.top()),
                    pos2(rect.left() + 0.5, rect.bottom()),
                ],
                Stroke::new(1.0, LINE),
            );

            // Rodapé fixo do painel: botão físico que substitui o “fechar” da
            // barra de título (desabilitado no modo apresentador).
            egui::Panel::bottom("presenter_close_panel")
                .frame(egui::Frame::new().inner_margin(egui::Margin::symmetric(0, 8)))
                .show(ui, |ui| {
                    let close_button =
                        egui::Button::new(RichText::new("Fechar janela").size(15.0).strong())
                            .min_size(vec2(ui.available_width(), 34.0));
                    if ui
                        .add(close_button)
                        .on_hover_text("Fecha a janela do Catholic Lyrics")
                        .clicked()
                    {
                        ui.ctx().send_viewport_cmd(egui::ViewportCommand::Close);
                    }
                });

            egui::ScrollArea::vertical()
                .id_salt("presenter_notes_scroll")
                .auto_shrink([false, false])
                .show(ui, |ui| {
                    ui.add_space(6.0);
                    ui.horizontal(|ui| {
                        ui.label(RichText::new("Próximo slide").color(FG_DIM).size(15.0));
                    });
                    ui.add_space(4.0);

                    let next_rect = {
                        let width = ui.available_width();
                        let height = (width * 9.0 / 16.0).max(67.5);
                        let (rect, _) =
                            ui.allocate_exact_size(vec2(width, height), egui::Sense::hover());
                        rect
                    };
                    match app.presentation.slides.get(app.presenter.active_index + 1) {
                        Some(next) => {
                            let next = next.clone();
                            render::preview_in_rect(
                                ui,
                                &app.presentation,
                                &next,
                                None,
                                app.presenter.active_index + 2,
                                app.presentation.slides.len(),
                                next_rect,
                            );
                            // Clique no próximo slide avança para ele.
                            let response = ui.interact(
                                next_rect,
                                ui.scope_id().with("next_slide_click"),
                                egui::Sense::click(),
                            );
                            if response.hovered() {
                                ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
                            }
                            if response
                                .on_hover_text("Clique para avançar para este slide")
                                .clicked()
                            {
                                app.presenter.next(&app.presentation);
                            }
                        }
                        None => {
                            ui.weak("Este é o último slide.");
                        }
                    }

                    ui.add_space(10.0);
                    let rect = ui.max_rect();
                    ui.painter_at(rect).line_segment(
                        [pos2(rect.left(), rect.top()), pos2(rect.right(), rect.top())],
                        Stroke::new(1.0, LINE),
                    );
                    ui.add_space(8.0);

                    let notes = app
                        .presentation
                        .slides
                        .get(app.presenter.active_index)
                        .map(|slide| slide.notes.trim().to_string())
                        .unwrap_or_default();
                    let size = (15.0 * app.presenter.notes_zoom).clamp(10.0, 34.0);
                    if notes.is_empty() {
                        ui.label(RichText::new("Sem Anotações.").color(FG_DIM).size(size));
                    } else {
                        ui.label(RichText::new(notes).color(FG_DIM).size(size));
                    }
                    if app.presenter.has_pending_changes(&app.presentation) {
                        ui.add_space(8.0);
                        ui.colored_label(
                            WARNING_COLOR,
                            "Há edições ainda não exibidas ao público (Ctrl+E edita; o ícone de atualizar na barra inferior aplica).",
                        );
                    }
                });
        });
}

/// Painel inferior em três colunas iguais: ferramentas à esquerda,
/// navegação centrada e tamanho da fonte das anotações (A−/A+) à direita.
fn bottom_bar(app: &mut CatholicLyricsApp, ui: &mut egui::Ui) {
    egui::Panel::bottom("presenter_bottom")
        .frame(egui::Frame::new().fill(BG))
        .show(ui, |ui| {
            ui.set_height(38.0);
            ui.add_space(4.0);
            ui.columns(3, |cols| {
                // Esquerda: grade de miniaturas, atualizar (se pendente) e tela preta.
                cols[0].with_layout(egui::Layout::left_to_right(egui::Align::Center), |ui| {
                    if icon_button(
                        ui,
                        IconKind::Grid,
                        "Ver todos os slides (grade de miniaturas) — G",
                    ) {
                        app.presenter.slide_grid_open = !app.presenter.slide_grid_open;
                    }
                    let pending = app.presenter.has_pending_changes(&app.presentation);
                    let mut refresh_clicked = false;
                    if pending {
                        ui.colored_label(WARNING_COLOR, "Alterações pendentes");
                        refresh_clicked = ui
                            .button(RichText::new("Atualizar no ar").strong())
                            .on_hover_text("Aplica as edições feitas ao público")
                            .clicked();
                        refresh_clicked |= icon_button(
                            ui,
                            IconKind::Refresh,
                            "Atualizar slide ativo (aplica as edições ao público)",
                        );
                    }
                    if refresh_clicked {
                        app.presenter.refresh_active(&app.presentation);
                    }
                    let blackout_active = app.presenter.blackout;
                    let blackout_tip = if blackout_active {
                        "Tela preta ATIVA (B ou .) — clique para mostrar o slide"
                    } else {
                        "Tela preta (B ou .) / mostrar slide"
                    };
                    if icon_button_stateful(ui, IconKind::Blackout, blackout_tip, blackout_active) {
                        app.presenter.toggle_blackout();
                    }
                });

                // Centro: anterior / “Slide X de N” / próximo, verdadeiramente centrado.
                let total = app.presentation.slides.len().max(1);
                let mut current = app.presenter.active_index + 1;
                cols[1].vertical_centered(|ui| {
                    ui.add_space(2.0);
                    ui.horizontal(|ui| {
                        if icon_button(ui, IconKind::Prev, "Slide anterior") && current > 1 {
                            current -= 1;
                        }
                        ui.label(
                            RichText::new(format!("Slide {current} de {total}"))
                                .size(16.0)
                                .color(FG_DIM),
                        );
                        if icon_button(ui, IconKind::Next, "Próximo slide") && current < total {
                            current += 1;
                        }
                    });
                });
                if current != app.presenter.active_index + 1 {
                    app.presenter.go_to(&app.presentation, current - 1);
                }

                // Direita: alerta ao vivo e zoom das anotações.
                cols[2].with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    let alert_color = if app.presenter.active_alert().is_some() {
                        ACCENT
                    } else {
                        FG_DIM
                    };
                    if ui
                        .button(
                            RichText::new("Alerta (Alt+A)")
                                .color(alert_color)
                                .size(13.0),
                        )
                        .on_hover_text("Enviar mensagem temporária sem trocar o slide")
                        .clicked()
                    {
                        app.presenter.alert_open = !app.presenter.alert_open;
                    }
                    if ui
                        .button(RichText::new("A+").size(14.0))
                        .on_hover_text("Aumentar fonte das anotações")
                        .clicked()
                    {
                        app.presenter.notes_zoom = (app.presenter.notes_zoom * 1.15).min(2.2);
                    }
                    if ui
                        .button(RichText::new("A−").size(14.0))
                        .on_hover_text("Diminuir fonte das anotações")
                        .clicked()
                    {
                        app.presenter.notes_zoom = (app.presenter.notes_zoom / 1.15).max(0.6);
                    }
                });
            });
            ui.add_space(4.0);
        });
}

/// Grade geral de miniaturas (ícone de grade da barra inferior).
///
/// Substitui a tela do apresentador: cada miniatura pode ser clicada para
/// ir direto para aquele slide (e fecha a grade). O slide atual fica com
/// borda laranja e o número em laranja, como no PowerPoint.
fn grid_panel(app: &mut CatholicLyricsApp, ui: &mut egui::Ui) {
    const HIGHLIGHT: Color32 = Color32::from_rgb(0xE8, 0x6B, 0x3A);

    egui::CentralPanel::default()
        .frame(egui::Frame::new().fill(Color32::from_rgb(0x12, 0x12, 0x12)))
        .show(ui, |ui| {
            let mut jump: Option<usize> = None;
            let viewport_h = ui.available_height();
            // Deslocamento da rolagem no frame anterior (para só decodificar
            // as miniaturas próximas da viewport).
            let scroll_id = ui.scope_id().with("grid_scroll_y");
            let scroll_y = ui
                .ctx()
                .data(|d| d.get_temp::<f32>(scroll_id))
                .unwrap_or(0.0);

            let output = egui::ScrollArea::vertical()
                .auto_shrink([false, false])
                .show(ui, |ui| {
                    ui.add_space(14.0);

                    let avail = ui.available_width();
                    let spacing = 18.0_f32;
                    let cols = ((avail / 310.0) as usize).clamp(1, 6).max(1);
                    let cell_w = ((avail - spacing * (cols as f32 + 1.0)) / cols as f32).max(80.0);
                    let thumb_h = cell_w * 9.0 / 16.0;
                    let active = app.presenter.active_index;
                    let mut content_y = 14.0_f32;
                    let mut loaded_this_frame = 0usize;

                    for (row, chunk) in app.presentation.slides.chunks(cols).enumerate() {
                        let row_visible = content_y + thumb_h >= scroll_y - 160.0
                            && content_y <= scroll_y + viewport_h + 160.0;
                        content_y += thumb_h + 22.0 + 14.0;
                        ui.horizontal(|ui| {
                            ui.add_space(spacing);
                            for (offset, slide) in chunk.iter().enumerate() {
                                let index = row * cols + offset;
                                let (cell, _) = ui.allocate_exact_size(
                                    vec2(cell_w, thumb_h + 22.0),
                                    egui::Sense::hover(),
                                );
                                let thumb =
                                    egui::Rect::from_min_size(cell.min, vec2(cell_w, thumb_h));

                                let slide = slide.clone();
                                // Só decodifica miniaturas visíveis (ou perto da
                                // viewport): decodificar as 129 de uma vez travava
                                // a abertura da grade em builds de depuração.
                                let cached =
                                    render::slide_image_cached(ui.ctx(), &slide.image_path, 360);
                                if row_visible && (cached || loaded_this_frame < 4) {
                                    if !cached {
                                        loaded_this_frame += 1;
                                    }
                                    render::preview_in_rect_sized(
                                        ui,
                                        &app.presentation,
                                        &slide,
                                        None,
                                        index + 1,
                                        app.presentation.slides.len(),
                                        thumb,
                                        360,
                                    );
                                } else {
                                    let painter = ui.painter_at(thumb);
                                    painter.rect_filled(
                                        thumb,
                                        0.0,
                                        Color32::from_rgb(0x2A, 0x2A, 0x2A),
                                    );
                                }

                                let painter = ui.painter_at(thumb);
                                if index == active {
                                    painter.rect_stroke(
                                        thumb,
                                        0.0,
                                        Stroke::new(3.0, HIGHLIGHT),
                                        StrokeKind::Inside,
                                    );
                                }

                                let num_color = if index == active {
                                    HIGHLIGHT
                                } else {
                                    Color32::from_gray(150)
                                };
                                painter.text(
                                    pos2(cell.left(), thumb.bottom() + 4.0),
                                    egui::Align2::LEFT_TOP,
                                    (index + 1).to_string(),
                                    egui::FontId::proportional(14.0),
                                    num_color,
                                );

                                let response = ui.interact(
                                    thumb,
                                    ui.scope_id().with(("grid_thumb", index)),
                                    egui::Sense::click(),
                                );
                                if response.clicked() {
                                    jump = Some(index);
                                }
                                if response.hovered() {
                                    ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
                                }

                                ui.add_space(spacing);
                            }
                        });
                        ui.add_space(14.0);
                    }

                    ui.horizontal(|ui| {
                        ui.add_space(spacing);
                        ui.weak(
                            "Clique em um slide para ir até ele · Esc ou G volta ao apresentador",
                        );
                    });
                    ui.add_space(14.0);
                });
            ui.ctx().data_mut(|d| {
                d.insert_temp(scroll_id, output.state.clamped_offset().y);
            });

            if let Some(index) = jump {
                app.presenter.go_to(&app.presentation, index);
                app.presenter.slide_grid_open = false;
            }
        });
}

/// Área principal: cronômetro/relógio no topo, seletor de arquivo e o slide atual em tela cheia.
fn main_panel(app: &mut CatholicLyricsApp, ui: &mut egui::Ui) {
    let mut pending_path: Option<PathBuf> = None;
    let mut pending_open = false;

    egui::CentralPanel::default()
        .frame(
            egui::Frame::new()
                .fill(BG)
                .inner_margin(egui::Margin::symmetric(14, 2)),
        )
        .show(ui, |ui| {
            ui.add_space(6.0);
            ui.horizontal(|ui| {
                ui.label(
                    RichText::new(format_hms(app.presenter.elapsed()))
                        .size(20.0)
                        .color(FG_DIM),
                );
                let (pause_kind, pause_tip) = if app.presenter.timer_paused {
                    (IconKind::Play, "Retomar cronômetro")
                } else {
                    (IconKind::Pause, "Pausar cronômetro")
                };
                if icon_button(ui, pause_kind, pause_tip) {
                    app.presenter.toggle_timer_pause();
                }
                if icon_button(ui, IconKind::Restart, "Reiniciar cronômetro") {
                    app.presenter.restart_timer();
                }

                ui.separator();
                ui.add_space(6.0);
                ui.label(RichText::new("Exibição:").color(FG_DIM));
                let current_monitor = app.presenter.stage_monitor;
                let monitor_label = match current_monitor {
                    Some(0) => "Monitor 1 (tela cheia)".to_string(),
                    Some(1) => "Monitor 2 (tela cheia)".to_string(),
                    Some(m) => format!("Monitor {} (tela cheia)", m + 1),
                    None => "Janela flutuante".to_string(),
                };
                egui::ComboBox::from_id_salt("presenter_monitor_select")
                    .selected_text(monitor_label)
                    .width(190.0)
                    .show_ui(ui, |ui| {
                        if ui
                            .selectable_label(current_monitor == Some(0), "Monitor 1 (tela cheia)")
                            .clicked()
                        {
                            app.presenter.set_stage_monitor(Some(0));
                        }
                        if ui
                            .selectable_label(current_monitor == Some(1), "Monitor 2 (tela cheia)")
                            .clicked()
                        {
                            app.presenter.set_stage_monitor(Some(1));
                        }
                        if ui
                            .selectable_label(current_monitor == Some(2), "Monitor 3 (tela cheia)")
                            .clicked()
                        {
                            app.presenter.set_stage_monitor(Some(2));
                        }
                        if ui
                            .selectable_label(current_monitor.is_none(), "Janela flutuante")
                            .clicked()
                        {
                            app.presenter.set_stage_monitor(None);
                        }
                    });
                let stage_status = match current_monitor {
                    Some(n) => format!("Palco: Monitor {} (tela cheia)", n + 1),
                    None => "Palco: janela flutuante".to_string(),
                };
                ui.colored_label(ACCENT, stage_status);
                ui.add_space(10.0);

                // Seletor de arquivo: troca a missa exibida por outra gerada na montagem.
                let current_label = {
                    let title = app.presentation.title.trim();
                    if !title.is_empty() {
                        title.to_string()
                    } else if let Some(path) = &app.file_path {
                        path.file_stem()
                            .and_then(|name| name.to_str())
                            .unwrap_or("Sem título")
                            .to_string()
                    } else {
                        "Sem título".to_string()
                    }
                };
                egui::ComboBox::from_id_salt("presenter_file_selector")
                    .width(300.0)
                    .selected_text(current_label)
                    .show_ui(ui, |ui| {
                        let current_path = app
                            .file_path
                            .as_ref()
                            .map(|path| path.display().to_string());
                        for entry in app.presentation_history.clone() {
                            if entry.path.is_empty() {
                                continue;
                            }
                            let is_current = current_path.as_deref() == Some(entry.path.as_str());
                            let label = format!("{} · {}", entry.title, entry.presented_at);
                            if ui.selectable_label(is_current, label).clicked() && !is_current {
                                pending_path = Some(PathBuf::from(&entry.path));
                            }
                        }
                        ui.separator();
                        if ui.button("Abrir arquivo da montagem…").clicked() {
                            pending_open = true;
                            ui.close();
                        }
                    });
                if ui
                    .button("Abrir…")
                    .on_hover_text(
                        "Abrir outro arquivo de apresentação e projetar do primeiro slide",
                    )
                    .clicked()
                {
                    pending_open = true;
                }

                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    ui.label(RichText::new(local_clock_hms()).size(20.0).color(FG_DIM));
                    if app.presenter_priority {
                        ui.label(
                            RichText::new("Apresentação imediata (prioridade)")
                                .size(13.0)
                                .color(ACCENT),
                        );
                    }
                });
            });
            ui.add_space(6.0);

            let outer = ui.available_rect_before_wrap();
            if app.presenter.blackout {
                let slide = app.presenter.active.clone();
                let painter = ui.painter_at(outer);
                painter.rect_filled(outer, 0.0, Color32::BLACK);
                painter.text(
                    outer.center(),
                    egui::Align2::CENTER_CENTER,
                    "Tela preta",
                    egui::FontId::proportional(28.0),
                    Color32::from_gray(110),
                );
                let _ = slide;
            } else {
                let slide = app.presenter.active.clone();
                render::preview_in_rect(
                    ui,
                    &app.presentation,
                    &slide,
                    app.presenter.selected_option,
                    app.presenter.active_index + 1,
                    app.presentation.slides.len().max(1),
                    outer,
                );
                // Clique no slide avança (como no PowerPoint).
                let response = ui.interact(
                    outer,
                    ui.scope_id().with("presenter_main_click"),
                    egui::Sense::click(),
                );
                if response.clicked() {
                    app.presenter.next(&app.presentation);
                }
            }
        });

    if pending_open {
        if let Some(path) = crate::storage::open_dialog() {
            app.open_presentation_for_presenting(&path);
        }
    } else if let Some(path) = pending_path {
        app.open_presentation_for_presenting(&path);
    }
}

/// Janela flutuante de edição ao vivo (antes era o painel central).
fn edit_window(app: &mut CatholicLyricsApp, ctx: &egui::Context) {
    let mut open = app.presenter.edit_open;
    egui::Window::new("Edição ao vivo")
        .open(&mut open)
        .default_width(460.0)
        .default_height(560.0)
        .show(ctx, |ui| {
            edit_panel_body(app, ui);
        });
    app.presenter.edit_open = open;
}

/// Janela flutuante para enviar ou dispensar um alerta ao vivo.
fn alert_window(app: &mut CatholicLyricsApp, ctx: &egui::Context) {
    let mut open = app.presenter.alert_open;
    egui::Window::new("Alerta ao vivo")
        .open(&mut open)
        .default_width(440.0)
        .show(ctx, |ui| {
            ui.label("A mensagem aparece por cima do slide sem interromper a apresentação.");
            ui.add_space(4.0);

            ui.add(
                egui::TextEdit::multiline(&mut app.presenter.alert_draft)
                    .desired_rows(3)
                    .hint_text("Ex.: comunhão em 5 minutos, cantores preparem o hino final"),
            );

            ui.add_space(6.0);
            ui.label(RichText::new("Duração").strong());
            ui.horizontal_wrapped(|ui| {
                for duration in [
                    AlertDuration::Seconds10,
                    AlertDuration::Seconds30,
                    AlertDuration::Permanent,
                ] {
                    if ui
                        .selectable_label(
                            app.presenter.alert_duration == duration,
                            duration.label(),
                        )
                        .clicked()
                    {
                        app.presenter.alert_duration = duration;
                    }
                }
            });

            ui.add_space(6.0);
            ui.label(RichText::new("Destino").strong());
            ui.horizontal_wrapped(|ui| {
                for target in [AlertTarget::Stage, AlertTarget::Return, AlertTarget::Both] {
                    let retorno_indisponivel =
                        matches!(target, AlertTarget::Return | AlertTarget::Both);
                    let response = ui.add_enabled(
                        !retorno_indisponivel,
                        egui::Button::selectable(
                            app.presenter.alert_target == target,
                            target.label(),
                        ),
                    );
                    if retorno_indisponivel {
                        response.on_hover_text("Disponível com a Visão do Palco");
                    } else if response.clicked() {
                        app.presenter.alert_target = target;
                    }
                }
            });
            ui.weak("Exibição é a tela do público; retorno será a Visão do Palco.");

            ui.add_space(8.0);
            ui.separator();
            ui.horizontal(|ui| {
                if ui
                    .button(RichText::new("Enviar alerta").color(ACCENT))
                    .clicked()
                {
                    if app.presenter.show_alert(
                        app.presenter.alert_draft.clone(),
                        app.presenter.alert_duration,
                        app.presenter.alert_target,
                    ) {
                        app.presenter.alert_draft.clear();
                        app.presenter.alert_open = false;
                    } else {
                        app.toast("Digite a mensagem do alerta antes de enviar.", true);
                    }
                }
                if ui.button("Dispensar").clicked() {
                    app.presenter.dismiss_alert();
                }
                if let Some(alert) = app.presenter.active_alert() {
                    let remaining = alert
                        .remaining()
                        .map(|d| format!("{} s", d.as_secs() + 1))
                        .unwrap_or_else(|| "permanente".into());
                    ui.label(
                        RichText::new(format!("Ativo · {remaining}"))
                            .color(ACCENT)
                            .size(12.0),
                    );
                } else {
                    ui.weak("Nenhum alerta ativo");
                }
            });
        });
    app.presenter.alert_open = open;
}

/// Painel central: edição ao vivo do slide ativo + grade para pular para qualquer slide.
fn edit_panel_body(app: &mut CatholicLyricsApp, ui: &mut egui::Ui) {
    if app.presentation.slides.is_empty() {
        ui.centered_and_justified(|ui| {
            ui.label("Nenhum slide para editar.");
        });
        return;
    }

    let index = app
        .presenter
        .active_index
        .min(app.presentation.slides.len() - 1);

    egui::ScrollArea::vertical()
            .auto_shrink([false, false])
            .show(ui, |ui| {
                ui.heading(format!("Edição ao vivo · Slide {}", index + 1));
                ui.weak(
                    "Alterações aqui não mudam o que o público vê até você clicar em “Atualizar slide ativo” (ou trocar de slide).",
                );
                ui.add_space(4.0);

                if app.presentation.slides[index].kind == SlideKind::Choice {
                    ui.label(
                        RichText::new("Alternativas — clique na que foi anunciada").strong(),
                    );
                    let options = app.presentation.slides[index].options.clone();
                    let mut selected: Option<usize> = None;
                    let mut clear = false;
                    ui.horizontal_wrapped(|ui| {
                        for (option_index, option) in options.iter().enumerate() {
                            let label = format!(
                                "{} · {}",
                                option_index + 1,
                                truncate_text(option.trim(), 36)
                            );
                            let is_selected = app.presenter.selected_option == Some(option_index);
                            if ui
                                .selectable_label(is_selected, label)
                                .on_hover_text(option.as_str())
                                .clicked()
                            {
                                selected = Some(option_index);
                            }
                        }
                        if app.presenter.selected_option.is_some()
                            && ui.button("Mostrar todas").clicked()
                        {
                            clear = true;
                        }
                    });
                    if let Some(option_index) = selected {
                        app.presenter.select_option(option_index);
                    }
                    if clear {
                        app.presenter.clear_option();
                    }
                    ui.add_space(4.0);
                }

                ui.separator();
                let changed = editor::slide_editor_ui(
                    ui,
                    &mut app.presentation.slides[index],
                    "presenter",
                    index,
                );
                if changed {
                    app.dirty = true;
                }

                let slide_issues: Vec<_> = app
                    .presentation
                    .validate()
                    .into_iter()
                    .filter(|issue| issue.slide == Some(index))
                    .collect();
                if !slide_issues.is_empty() {
                    ui.add_space(6.0);
                    ui.separator();
                    for issue in &slide_issues {
                        editor::show_issue(ui, issue);
                    }
                }

                ui.add_space(8.0);
                ui.separator();

                // Atalhos por seção (Ritos Iniciais, Liturgia da Palavra, etc.).
                let groups = app.presentation.section_groups();
                if groups.iter().any(|(label, _)| label != NO_SECTION_LABEL) {
                    ui.label(RichText::new("Ir para a seção").strong());
                    let mut jump_section: Option<usize> = None;
                    ui.horizontal_wrapped(|ui| {
                        for (label, indices) in &groups {
                            if label == NO_SECTION_LABEL {
                                continue;
                            }
                            if ui
                                .button(label.as_str())
                                .on_hover_text(format!(
                                    "{} slide(s) · começa no slide {}",
                                    indices.len(),
                                    indices[0] + 1
                                ))
                                .clicked()
                            {
                                jump_section = Some(indices[0]);
                            }
                        }
                    });
                    if let Some(slide_index) = jump_section {
                        app.presenter.go_to(&app.presentation, slide_index);
                    }
                    ui.add_space(4.0);
                }

                ui.label(
                    RichText::new(format!(
                        "Ir direto para um slide ({})",
                        app.presentation.slides.len()
                    ))
                    .strong(),
                );

                let mut jump: Option<usize> = None;
                let all_issues = app.presentation.validate();
                egui::ScrollArea::vertical()
                    .max_height(170.0)
                    .auto_shrink([false, false])
                    .show(ui, |ui| {
                        ui.horizontal_wrapped(|ui| {
                            for (slide_index, slide) in app.presentation.slides.iter().enumerate() {
                                let has_error = all_issues.iter().any(|issue| {
                                    issue.slide == Some(slide_index)
                                        && issue.severity == Severity::Error
                                });
                                let label = if has_error {
                                    format!("{:02} (!)", slide_index + 1)
                                } else {
                                    format!("{:02}", slide_index + 1)
                                };
                                let mut button = egui::Button::new(label);
                                if slide_index == index {
                                    button = button.fill(ACCENT_DARK);
                                }
                                if ui
                                    .add(button)
                                    .on_hover_text(format!(
                                        "{}\nSeção: {}",
                                        slide.display_title(slide_index + 1),
                                        section_label(&slide.section)
                                    ))
                                    .clicked()
                                {
                                    jump = Some(slide_index);
                                }
                            }
                        });
                    });

                if let Some(slide_index) = jump {
                    app.presenter.go_to(&app.presentation, slide_index);
                }
            });
}

/// Encurta um texto longo para exibição em botões.
pub fn truncate_text(text: &str, max_chars: usize) -> String {
    let count = text.chars().count();
    if count <= max_chars {
        text.to_string()
    } else if max_chars <= 1 {
        "…".to_string()
    } else {
        let mut out: String = text.chars().take(max_chars - 1).collect();
        out.push('…');
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn truncate_text_short_and_long() {
        assert_eq!(truncate_text("Curto", 10), "Curto");
        assert_eq!(truncate_text("1234567890", 10), "1234567890");
        assert_eq!(truncate_text("12345678901", 10), "123456789…");
        assert_eq!(truncate_text("Ação de graças", 8), "Ação de…");
        assert_eq!(truncate_text("abc", 1), "…");
        assert_eq!(truncate_text("ação", 2), "a…");
    }
}
