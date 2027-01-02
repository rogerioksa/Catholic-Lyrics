//! Interface do editor: abas, lista de slides, edição e biblioteca.

use egui::{Color32, RichText, StrokeKind, pos2};
use std::path::Path;

use crate::app::{CatholicLyricsApp, EditorTab, LibraryPreviewScope};
use crate::library::LibraryKind;
use crate::model::{
    NO_SECTION_LABEL, SECTION_OPTIONS, Severity, Slide, SlideKind, StructurePreset, ValidationIssue,
};
use crate::render;
use crate::theme::ThemeId;

pub const ACCENT: Color32 = Color32::from_rgb(0xF5, 0x9E, 0x0B);
pub const ACCENT_DARK: Color32 = Color32::from_rgb(0xB4, 0x53, 0x09);
// #F87171: 6.41:1 sobre o painel e 6.02:1 sobre as janelas (WCAG AA).
pub const ERROR_COLOR: Color32 = Color32::from_rgb(0xF8, 0x71, 0x71);
pub const WARNING_COLOR: Color32 = Color32::from_rgb(0xF5, 0x9E, 0x0B);
pub const SUCCESS_COLOR: Color32 = Color32::from_rgb(0x22, 0xC5, 0x5E);

/// Cor associada à gravidade de um problema.
pub fn issue_color(severity: Severity) -> Color32 {
    match severity {
        Severity::Error => ERROR_COLOR,
        Severity::Warning => WARNING_COLOR,
    }
}

/// Exibe um problema de validação como texto colorido.
pub fn show_issue(ui: &mut egui::Ui, issue: &ValidationIssue) {
    let prefix = match issue.slide {
        Some(index) => format!("{} — Slide {}:", issue.severity.label(), index + 1),
        None => format!("{}:", issue.severity.label()),
    };
    ui.colored_label(
        issue_color(issue.severity),
        format!("{prefix} {}", issue.message),
    );
}

/// Desenha a interface completa do editor.
pub fn show_editor(app: &mut CatholicLyricsApp, ui: &mut egui::Ui) {
    handle_shortcuts(app, ui.ctx());
    app.poll_lyrics_fetch();
    app.poll_updates();
    top_bar(app, ui);

    if let Some(msg) = app.busy_message.clone() {
        egui::Window::new("Processando")
            .collapsible(false)
            .resizable(false)
            .anchor(egui::Align2::CENTER_CENTER, [0.0, 0.0])
            .show(ui.ctx(), |ui| {
                ui.label(msg);
                ui.add_space(6.0);
                ui.add(egui::Spinner::new());
                ui.add_space(4.0);
                ui.weak("A interface continua responsiva enquanto a tarefa termina.");
            });
    }

    match app.editor_tab {
        EditorTab::Principal => home::tab_principal(app, ui),
        EditorTab::Montagem => workspace::tab_montagem(app, ui),
        EditorTab::Biblioteca => workspace::tab_biblioteca(app, ui),
        EditorTab::Sobre => home::tab_sobre(app, ui),
        EditorTab::Avisos => tools::tab_avisos(app, ui),
        EditorTab::Sorteio => tools::tab_sorteio(app, ui),
        EditorTab::Bingo => tools::tab_bingo(app, ui),
        EditorTab::Configuracoes => tools::tab_configuracoes(app, ui),
    }

    modals::pending_action_modal(app, ui.ctx());
    modals::pending_stage_action_modal(app, ui.ctx());
    modals::pending_backup_restore_modal(app, ui.ctx());
    modals::confirm_modal(app, ui.ctx());
    modals::help_window(app, ui.ctx());
}

fn handle_shortcuts(app: &mut CatholicLyricsApp, ctx: &egui::Context) {
    // Evita disparar atalhos globais enquanto ha modais de confirmacao pendentes.
    if app.pending_action.is_some()
        || app.pending_stage_action.is_some()
        || app.pending_backup_restore.is_some()
        || app.pending_issues.is_some()
        || app.show_help
    {
        return;
    }
    let (new, save, save_as, open, present) = ctx.input_mut(|input| {
        let save_as = input.consume_key(
            egui::Modifiers::COMMAND | egui::Modifiers::SHIFT,
            egui::Key::S,
        );
        let save = !save_as && input.consume_key(egui::Modifiers::COMMAND, egui::Key::S);
        (
            input.consume_key(egui::Modifiers::COMMAND, egui::Key::N),
            save,
            save_as,
            input.consume_key(egui::Modifiers::COMMAND, egui::Key::O),
            input.consume_key(egui::Modifiers::NONE, egui::Key::F5),
        )
    });
    if new {
        app.request_new();
    }
    if save {
        app.action_save();
    }
    if save_as {
        app.action_save_as();
    }
    if open {
        app.request_open();
    }
    if present {
        app.request_present();
    }
}

fn top_bar(app: &mut CatholicLyricsApp, ui: &mut egui::Ui) {
    egui::Panel::top("editor_top").show(ui, |ui| {
        ui.add_space(6.0);
        ui.horizontal_wrapped(|ui| {
            ui.add(
                egui::Image::new(egui::include_image!("../../assets/brand/favicon.png"))
                    .fit_to_exact_size(egui::vec2(28.0, 28.0)),
            );
            ui.label(
                RichText::new("Catholic Lyrics")
                    .size(24.0)
                    .strong()
                    .color(ACCENT),
            );
            ui.label(RichText::new("• letras e celebrações").weak());
            ui.separator();

            for tab in [
                EditorTab::Principal,
                EditorTab::Montagem,
                EditorTab::Biblioteca,
            ] {
                let selected = app.editor_tab == tab;
                let text = RichText::new(tab.label()).strong();
                let btn = egui::Button::new(text).selected(selected);
                if ui.add(btn).clicked() {
                    app.editor_tab = tab;
                }
            }
            ui.menu_button("Ferramentas", |ui| {
                if ui.button("Avisos").clicked() {
                    app.editor_tab = EditorTab::Avisos;
                    ui.close();
                }
                ui.separator();
                if ui.button("Configurar Sorteio").clicked() {
                    app.editor_tab = EditorTab::Sorteio;
                    ui.close();
                }
                ui.separator();
                if ui.button("Configurar Bingo").clicked() {
                    app.editor_tab = EditorTab::Bingo;
                    ui.close();
                }
            });
            let config_selected = app.editor_tab == EditorTab::Configuracoes;
            if ui
                .add(
                    egui::Button::new(RichText::new(EditorTab::Configuracoes.label()).strong())
                        .selected(config_selected),
                )
                .on_hover_text("Backup e configurações do Catholic Lyrics")
                .clicked()
            {
                app.editor_tab = EditorTab::Configuracoes;
            }
            let sobre_selected = app.editor_tab == EditorTab::Sobre;
            if ui
                .add(
                    egui::Button::new(RichText::new(EditorTab::Sobre.label()).strong())
                        .selected(sobre_selected),
                )
                .clicked()
            {
                app.editor_tab = EditorTab::Sobre;
            }

            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                let present_icon = egui::Image::new(egui::include_image!("../../assets/brand/app-icon.png"))
                    .fit_to_exact_size(egui::vec2(22.0, 22.0))
                    .corner_radius(5.0);
                let present = egui::Button::image_and_text(
                    present_icon,
                    RichText::new("Apresentar (F5)")
                        .strong()
                        .size(15.0)
                        .color(Color32::from_rgb(0x1A, 0x14, 0x08)),
                )
                .fill(ACCENT)
                .min_size(egui::vec2(152.0, 36.0))
                .corner_radius(6.0)
                .stroke(egui::Stroke::new(1.0, ACCENT_DARK));
                if ui
                    .add(present)
                    .on_hover_text("Inicia o modo apresentador (F5)")
                    .clicked()
                {
                    app.request_present();
                }
                if ui.button("Ajuda").clicked() {
                    app.show_help = !app.show_help;
                }
                let status = app.file_label();
                let color = if app.dirty {
                    ACCENT
                } else {
                    ui.visuals().weak_text_color()
                };
                ui.colored_label(color, status);
            });
        });

        // Arquivo/Título/Tema: somente na aba Montagem.
        if app.editor_tab == EditorTab::Montagem {
            ui.add_space(4.0);
            ui.horizontal_wrapped(|ui| {
                ui.menu_button("Arquivo", |ui| {
                    if ui.button("Nova apresentação (Ctrl+N)").clicked() {
                        app.request_new();
                        ui.close();
                    }
                    ui.separator();
                    if ui.button("Abrir… (Ctrl+O)").clicked() {
                        app.request_open();
                        ui.close();
                    }
                    if ui.button("Salvar (Ctrl+S)").clicked() {
                        app.action_save();
                        ui.close();
                    }
                    if ui.button("Salvar como… (Ctrl+Shift+S)").clicked() {
                        app.action_save_as();
                        ui.close();
                    }
                });

                ui.separator();
                ui.label("Título:");
                let mut title = app.presentation.title.clone();
                let title_edit = egui::TextEdit::singleline(&mut title)
                    .desired_width(260.0)
                    .hint_text("Título da apresentação");
                if ui.add(title_edit).changed() {
                    app.presentation.title = title;
                    app.dirty = true;
                }

                ui.label("Tema:");
                let current_theme = app.presentation.theme;
                egui::ComboBox::from_id_salt("theme_combo")
                    .selected_text(current_theme.label())
                    .show_ui(ui, |ui| {
                        for theme in ThemeId::ALL {
                            if ui
                                .selectable_value(&mut app.presentation.theme, theme, theme.label())
                                .changed()
                            {
                                app.dirty = true;
                            }
                        }
                    });

                if ui
                    .button("Salvar")
                    .on_hover_text("Salva a apresentação atual (Ctrl+S)")
                    .clicked()
                {
                    app.action_save();
                }
                if ui
                    .button("Salvar como missas…")
                    .on_hover_text(
                        "Salva a playlist como missa em biblioteca/missas/AAAA/MM/ (sem sobrescrever)",
                    )
                    .clicked()
                    && let Err(err) = app.save_as_missa()
                {
                    app.toast(err, true);
                }
            });
        }
        ui.add_space(4.0);
    });
}


mod home;
mod tools;

/// Largura mínima para manter as três colunas da Montagem lado a lado.
const MONTAGEM_COMPACT_WIDTH: f32 = 760.0;


mod workspace;
mod modals;
pub use workspace::slide_editor_ui;
pub use modals::{confirm_modal, pending_action_modal, pending_backup_restore_modal, pending_stage_action_modal};
