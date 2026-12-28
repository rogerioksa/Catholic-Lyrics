//! Interface do editor: abas, lista de slides, edição e biblioteca.

use egui::{Color32, RichText, StrokeKind, pos2};
use std::path::Path;

use crate::app::{CatholicLyricsApp, EditorTab};
use crate::library::LibraryItemKind;
use crate::model::{
    NO_SECTION_LABEL, SECTION_OPTIONS, Severity, Slide, SlideKind, StructurePreset, ValidationIssue,
};
use crate::render;
use crate::theme::ThemeId;

pub const ACCENT: Color32 = Color32::from_rgb(0xF5, 0x9E, 0x0B);
pub const ACCENT_DARK: Color32 = Color32::from_rgb(0xB4, 0x53, 0x09);
pub const ERROR_COLOR: Color32 = Color32::from_rgb(0xEF, 0x44, 0x44);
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
    top_bar(app, ui);

    match app.editor_tab {
        EditorTab::Principal => tab_principal(app, ui),
        EditorTab::Montagem => tab_montagem(app, ui),
        EditorTab::Biblioteca => tab_biblioteca(app, ui),
        EditorTab::Sobre => tab_sobre(app, ui),
        EditorTab::Avisos => tab_avisos(app, ui),
        EditorTab::Sorteio => tab_sorteio(app, ui),
        EditorTab::Bingo => tab_bingo(app, ui),
        EditorTab::Configuracoes => tab_configuracoes(app, ui),
    }

    pending_action_modal(app, ui.ctx());
    confirm_modal(app, ui.ctx());
    help_window(app, ui.ctx());
}

fn handle_shortcuts(app: &mut CatholicLyricsApp, ctx: &egui::Context) {
    let (new, save_as, save, open, present) = ctx.input_mut(|input| {
        let save_as = input.consume_key(
            egui::Modifiers::COMMAND | egui::Modifiers::SHIFT,
            egui::Key::S,
        );
        (
            input.consume_key(egui::Modifiers::COMMAND, egui::Key::N),
            save_as,
            input.consume_key(egui::Modifiers::COMMAND, egui::Key::S),
            input.consume_key(egui::Modifiers::COMMAND, egui::Key::O),
            input.consume_key(egui::Modifiers::NONE, egui::Key::F5),
        )
    });
    if new {
        app.request_new();
    }
    if save_as {
        app.action_save_as();
    }
    if save {
        app.action_save();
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
                egui::Image::new(egui::include_image!("../assets/brand/favicon.png"))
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
            ui.menu_button("Festas", |ui| {
                ui.label(RichText::new("Avisos").strong());
                if ui.button("Montar avisos").clicked() {
                    app.editor_tab = EditorTab::Avisos;
                    ui.close();
                }
                if ui
                    .button("Apresentar avisos")
                    .on_hover_text("Inicia a sequência manual no projetor")
                    .clicked()
                {
                    app.start_avisos();
                    ui.close();
                }
                if ui
                    .button("Imagem + relógio")
                    .on_hover_text("Exibe a imagem configurada com o relógio local")
                    .clicked()
                {
                    app.start_image_clock();
                    ui.close();
                }

                ui.separator();
                ui.label(RichText::new("Sorteio e Bingo").strong());
                if ui.button("Configurar Sorteio").clicked() {
                    app.editor_tab = EditorTab::Sorteio;
                    ui.close();
                }
                if ui.button("Iniciar Sorteio").clicked() {
                    app.start_sorteio();
                    ui.close();
                }
                ui.separator();
                if ui.button("Configurar Bingo").clicked() {
                    app.editor_tab = EditorTab::Bingo;
                    ui.close();
                }
                if ui.button("Bingo · chamadas automáticas").clicked() {
                    app.start_bingo(true);
                    ui.close();
                }
                if ui.button("Bingo · chamadas manuais").clicked() {
                    app.start_bingo(false);
                    ui.close();
                }
            });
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

            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if ui
                    .button(RichText::new("▶ Apresentar (F5)").strong())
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
                    if ui.button("Exportar HTML…").clicked() {
                        app.action_export_html();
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
                    .on_hover_text("Salva a apresentação (Ctrl+S)")
                    .clicked()
                {
                    app.action_save();
                }
            });
        }
        ui.add_space(4.0);
    });
}

fn tab_principal(app: &mut CatholicLyricsApp, ui: &mut egui::Ui) {
    egui::CentralPanel::default().show(ui, |ui| {
        egui::ScrollArea::vertical().id_salt("principal_scroll").auto_shrink([false, false]).show(ui, |ui| {
            ui.add_space(18.0);
            ui.label(
                RichText::new("Bem-vindo ao Catholic Lyrics")
                    .size(30.0)
                    .strong()
                    .color(ACCENT),
            );
            ui.label(RichText::new("Monte a celebração, cadastre músicas/orações e projete com segurança.").size(16.0).weak());
            ui.add_space(12.0);
            ui.group(|ui| {
                ui.label(RichText::new("O que é Catholic Lyrics").strong());
                ui.label(
                    "Um construtor e apresentador de celebrações: monte a apresentação, cadastre músicas, orações e preces na biblioteca para reutilizar, importe arquivos do PowerPoint (.pptx/.ppt — como texto ou como imagens) e projete em dois monitores, com tela do apresentador (próximo slide, notas e grade de miniaturas).",
                );
            });
            ui.add_space(16.0);

            ui.horizontal_wrapped(|ui| {
                stat_card(ui, "Slides", &app.presentation.slides.len().to_string());
                stat_card(ui, "Biblioteca", &app.library.items.len().to_string());
                stat_card(ui, "Estrutura", app.presentation.structure.short_label());
                stat_card(ui, "Tema", app.presentation.theme.label());
            });

            ui.add_space(14.0);
            ui.group(|ui| {
                ui.label(RichText::new("Últimas apresentações").strong());
                if app.presentation_history.is_empty() {
                    ui.weak(
                        "Nenhuma apresentação projetada ainda. Clique em “Apresentar (F5)” — as 5 projeções mais recentes ficam registradas aqui.",
                    );
                } else {
                    let history = app.presentation_history.clone();
                    for entry in history {
                        let slides_noun = if entry.slide_count == 1 { "slide" } else { "slides" };
                        let label = format!(
                            "{} · {} · {} {}",
                            entry.title, entry.presented_at, entry.slide_count, slides_noun
                        );
                        let clicked = if entry.path.is_empty() {
                            ui.label(label).clicked()
                        } else {
                            ui.button(label)
                                .on_hover_text(format!("Abrir {}", entry.path))
                                .clicked()
                        };
                        if clicked && !entry.path.is_empty() {
                            app.request_open_path(std::path::PathBuf::from(&entry.path));
                        }
                    }
                }
            });

            ui.add_space(18.0);
            ui.group(|ui| {
                ui.label(RichText::new("Como usar").strong());
                ui.label("1. Cadastre músicas, orações e preces na aba Biblioteca.");
                ui.label("2. Na aba Montagem, busque um item da biblioteca e clique para inserir os slides.");
                ui.label("3. Ajuste texto, ordem e seção dos slides.");
                ui.label("4. Clique em “Apresentar (F5)” para projetar.");
            });

            ui.add_space(14.0);
            ui.group(|ui| {
                ui.label(RichText::new("Dica").strong());
                ui.label("Use a busca por trecho (ex.: “gloria”, “aleluia”, “pai nosso”) para inserir rapidamente durante a montagem.");
            });
            ui.add_space(18.0);
        });
    });
}

/// Aba Montagem em tela cheia: lista de slides à esquerda, edição/preview à direita.
fn tab_montagem(app: &mut CatholicLyricsApp, ui: &mut egui::Ui) {
    egui::Panel::left("editor_slides")
        .resizable(true)
        .default_size(330.0)
        .min_size(240.0)
        .show(ui, |ui| {
            slide_list_body(app, ui);
        });
    egui::CentralPanel::default().show(ui, |ui| {
        slide_editor_body(app, ui);
    });
    library_export_window(app, ui.ctx());
}

fn tab_avisos(app: &mut CatholicLyricsApp, ui: &mut egui::Ui) {
    egui::CentralPanel::default().show(ui, |ui| {
        ui.add_space(8.0);
        ui.horizontal_wrapped(|ui| {
            ui.heading("Avisos");
            ui.weak("Monte a sequência; durante a projeção, avance manualmente.");
            if ui.button("▶ Apresentar").clicked() {
                app.start_avisos();
            }
        });
        ui.add_space(8.0);

        let mut changed = false;
        ui.horizontal_wrapped(|ui| {
            if ui.button("+ Texto").clicked() {
                app.avisos.items.push(crate::avisos::AvisoItem::text(
                    format!("Aviso {}", app.avisos.items.len() + 1),
                    "Digite o texto do aviso",
                ));
                app.avisos_selected = Some(app.avisos.items.len() - 1);
                changed = true;
            }
            if ui.button("+ Imagem").clicked()
                && let Some(path) = rfd::FileDialog::new()
                    .add_filter("Imagens", &["png", "jpg", "jpeg"])
                    .pick_file()
            {
                let title = path
                    .file_stem()
                    .and_then(|value| value.to_str())
                    .unwrap_or("Imagem")
                    .to_string();
                app.avisos
                    .items
                    .push(crate::avisos::AvisoItem::image(title, path.display().to_string()));
                app.avisos_selected = Some(app.avisos.items.len() - 1);
                changed = true;
            }
            if ui.button("+ Vídeo").clicked()
                && let Some(path) = rfd::FileDialog::new()
                    .add_filter("Vídeos", &["mp4", "webm", "mov", "m4v"])
                    .pick_file()
            {
                let title = path
                    .file_stem()
                    .and_then(|value| value.to_str())
                    .unwrap_or("Vídeo")
                    .to_string();
                app.avisos
                    .items
                    .push(crate::avisos::AvisoItem::video(title, path.display().to_string()));
                app.avisos_selected = Some(app.avisos.items.len() - 1);
                changed = true;
            }

            ui.add(
                egui::TextEdit::singleline(&mut app.youtube_input)
                    .hint_text("Link do YouTube")
                    .desired_width(240.0),
            );
            if ui.button("+ YouTube").clicked() {
                match crate::avisos::youtube_embed_url(&app.youtube_input) {
                    Ok(_) => {
                        app.avisos.items.push(crate::avisos::AvisoItem::youtube(
                            "Vídeo do YouTube",
                            app.youtube_input.trim(),
                        ));
                        app.avisos_selected = Some(app.avisos.items.len() - 1);
                        app.youtube_input.clear();
                        changed = true;
                    }
                    Err(error) => app.toast(error, true),
                }
            }
        });

        ui.add_space(8.0);
        ui.group(|ui| {
            ui.horizontal_wrapped(|ui| {
                ui.label(RichText::new("Imagem fixa do relógio:").strong());
                if let Some(path) = app.avisos.clock_image_path.clone() {
                    ui.monospace(&path);
                    if ui.button("Trocar").clicked()
                        && let Some(new_path) = rfd::FileDialog::new()
                            .add_filter("Imagens", &["png", "jpg", "jpeg"])
                            .pick_file()
                    {
                        app.avisos.clock_image_path = Some(new_path.display().to_string());
                        changed = true;
                    }
                    if ui.button("Remover").clicked() {
                        app.avisos.clock_image_path = None;
                        changed = true;
                    }
                    if ui.button("Exibir imagem + relógio").clicked() {
                        app.start_image_clock();
                    }
                } else if ui.button("Selecionar imagem…").clicked()
                    && let Some(path) = rfd::FileDialog::new()
                        .add_filter("Imagens", &["png", "jpg", "jpeg"])
                        .pick_file()
                {
                    app.avisos.clock_image_path = Some(path.display().to_string());
                    changed = true;
                }
            });
        });
        ui.add_space(8.0);

        if app.avisos.items.is_empty() {
            ui.centered_and_justified(|ui| {
                ui.weak("Adicione textos, imagens ou vídeos. Os caminhos dos arquivos são mantidos como selecionados.");
            });
        } else {
            let selected = app
                .avisos_selected
                .unwrap_or(0)
                .min(app.avisos.items.len() - 1);
            app.avisos_selected = Some(selected);

            ui.columns(2, |columns| {
                columns[0].heading(format!("Sequência ({})", app.avisos.items.len()));
                egui::ScrollArea::vertical()
                    .id_salt("avisos_items")
                    .show(&mut columns[0], |ui| {
                        for (index, item) in app.avisos.items.iter().enumerate() {
                            let icon = match &item.conteudo {
                                crate::avisos::AvisoConteudo::Texto(_) => "T",
                                crate::avisos::AvisoConteudo::Imagem(_) => "▧",
                                crate::avisos::AvisoConteudo::VideoArquivo(_) => "▶",
                                crate::avisos::AvisoConteudo::Youtube(_) => "YT",
                            };
                            let title = if item.titulo.trim().is_empty() {
                                format!("Item {}", index + 1)
                            } else {
                                item.titulo.clone()
                            };
                            if ui
                                .selectable_label(
                                    selected == index,
                                    format!("{:02}  {icon}  {title}", index + 1),
                                )
                                .clicked()
                            {
                                app.avisos_selected = Some(index);
                            }
                        }
                    });
                columns[0].horizontal(|ui| {
                    if ui.button("↑").clicked() && selected > 0 {
                        changed |= app.avisos.move_item(selected, selected - 1);
                        app.avisos_selected = Some(selected - 1);
                    }
                    if ui
                        .button("↓")
                        .clicked()
                        && selected + 1 < app.avisos.items.len()
                    {
                        changed |= app.avisos.move_item(selected, selected + 1);
                        app.avisos_selected = Some(selected + 1);
                    }
                    if ui.button("Remover").clicked() {
                        app.avisos.items.remove(selected);
                        app.avisos_selected = if app.avisos.items.is_empty() {
                            None
                        } else {
                            Some(selected.min(app.avisos.items.len() - 1))
                        };
                        changed = true;
                    }
                });

                columns[1].heading("Editar item");
                if let Some(item) = app.avisos.items.get_mut(selected) {
                    if columns[1]
                        .add(egui::TextEdit::singleline(&mut item.titulo).hint_text("Título"))
                        .changed()
                    {
                        changed = true;
                    }
                    columns[1].add_space(6.0);
                    match &mut item.conteudo {
                        crate::avisos::AvisoConteudo::Texto(text) => {
                            if columns[1]
                                .add(
                                    egui::TextEdit::multiline(text)
                                        .desired_rows(12)
                                        .hint_text("Texto do aviso"),
                                )
                                .changed()
                            {
                                changed = true;
                            }
                        }
                        crate::avisos::AvisoConteudo::Imagem(path)
                        | crate::avisos::AvisoConteudo::VideoArquivo(path) => {
                            columns[1].label("Arquivo selecionado:");
                            if columns[1].text_edit_singleline(path).changed() {
                                changed = true;
                            }
                            if !Path::new(path).is_file() {
                                columns[1].colored_label(
                                    ERROR_COLOR,
                                    "Arquivo não encontrado neste caminho.",
                                );
                            }
                        }
                        crate::avisos::AvisoConteudo::Youtube(url) => {
                            if columns[1]
                                .add(
                                    egui::TextEdit::singleline(url)
                                        .hint_text("https://www.youtube.com/watch?v=…"),
                                )
                                .changed()
                            {
                                changed = true;
                            }
                            if let Err(error) = crate::avisos::youtube_embed_url(url) {
                                columns[1].colored_label(ERROR_COLOR, error);
                            }
                        }
                    }
                }
            });
        }

        ui.add_space(8.0);
        ui.weak(format!("Arquivo da lista: {}", app.avisos_path.display()));
        if changed
            && let Err(error) = app.avisos.save(&app.avisos_path)
        {
            app.toast(error, true);
        }
    });
}

fn tab_sorteio(app: &mut CatholicLyricsApp, ui: &mut egui::Ui) {
    egui::CentralPanel::default().show(ui, |ui| {
        ui.heading("Sorteio numérico");
        ui.label(
            "Configure uma faixa ou uma lista própria. Os números são sorteados sem repetição.",
        );
        ui.add_space(10.0);

        let mut changed = false;
        ui.group(|ui| {
            ui.horizontal_wrapped(|ui| {
                ui.label(RichText::new("Imagem de fundo:").strong());
                if let Some(path) = app.modulos.sorteio.imagem_fundo.clone() {
                    ui.monospace(&path);
                    if ui.button("Trocar imagem…").clicked()
                        && let Some(path) = rfd::FileDialog::new()
                            .add_filter("Imagens", &["png", "jpg", "jpeg"])
                            .pick_file()
                    {
                        app.modulos.sorteio.imagem_fundo = Some(path.display().to_string());
                        changed = true;
                    }
                    if ui.button("Remover").clicked() {
                        app.modulos.sorteio.imagem_fundo = None;
                        changed = true;
                    }
                } else if ui.button("Selecionar imagem…").clicked()
                    && let Some(path) = rfd::FileDialog::new()
                        .add_filter("Imagens", &["png", "jpg", "jpeg"])
                        .pick_file()
                {
                    app.modulos.sorteio.imagem_fundo = Some(path.display().to_string());
                    changed = true;
                }
            });
        });

        ui.add_space(10.0);
        ui.horizontal(|ui| {
            ui.label(RichText::new("Origem dos números:").strong());
            changed |= ui
                .radio_value(
                    &mut app.modulos.sorteio.fonte,
                    crate::sorteio::SorteioFonte::Faixa,
                    "Faixa numérica",
                )
                .changed();
            changed |= ui
                .radio_value(
                    &mut app.modulos.sorteio.fonte,
                    crate::sorteio::SorteioFonte::Lista,
                    "Números e faixas personalizadas",
                )
                .changed();
        });

        match app.modulos.sorteio.fonte {
            crate::sorteio::SorteioFonte::Faixa => {
                ui.horizontal(|ui| {
                    ui.label("De");
                    changed |= ui
                        .add(
                            egui::DragValue::new(&mut app.modulos.sorteio.minimo)
                                .range(0..=u32::MAX),
                        )
                        .changed();
                    ui.label("até");
                    changed |= ui
                        .add(
                            egui::DragValue::new(&mut app.modulos.sorteio.maximo)
                                .range(0..=u32::MAX),
                        )
                        .changed();
                });
            }
            crate::sorteio::SorteioFonte::Lista => {
                ui.label(
                    "Informe números ou faixas; separe cada item por vírgula ou ponto e vírgula:",
                );
                changed |= ui
                    .add(
                        egui::TextEdit::multiline(&mut app.modulos.sorteio.numeros_lista)
                            .desired_rows(4)
                            .hint_text("Ex.: 1 - 150, 250 - 350, 1000 - 1500"),
                    )
                    .changed();
            }
        }

        ui.horizontal(|ui| {
            ui.label("Quantidade de números:");
            changed |= ui
                .add(
                    egui::DragValue::new(&mut app.modulos.sorteio.quantidade)
                        .range(1..=crate::sorteio::MAX_POOL_SIZE),
                )
                .changed();
        });

        match app.modulos.sorteio.pool() {
            Ok(pool) => {
                ui.weak(format!(
                    "{} números disponíveis; serão sorteados {}.",
                    pool.len(),
                    app.modulos.sorteio.quantidade
                ));
            }
            Err(error) => {
                ui.colored_label(ERROR_COLOR, error);
            }
        }
        ui.add_space(12.0);
        if app.mode == crate::app::Mode::Sorteio {
            crate::sorteio::show_sorteio_controls(app, ui);
        } else if ui
            .add_enabled(
                app.modulos.sorteio.pool().is_ok(),
                egui::Button::new("Iniciar sorteio"),
            )
            .clicked()
        {
            app.start_sorteio();
        }
        if changed {
            app.save_modulos();
        }
        ui.add_space(6.0);
        ui.weak(format!(
            "Configuração salva em {}",
            app.modulos_path.display()
        ));
    });
}

fn tab_bingo(app: &mut CatholicLyricsApp, ui: &mut egui::Ui) {
    egui::CentralPanel::default().show(ui, |ui| {
        ui.heading("Bingo");
        ui.label("Faixa 1–90, sem repetição. Escolha chamada automática pelo sistema ou entrada manual.");
        ui.add_space(10.0);

        let mut changed = false;
        ui.group(|ui| {
            ui.horizontal_wrapped(|ui| {
                ui.label(RichText::new("Imagem de fundo:").strong());
                if let Some(path) = app.modulos.bingo.imagem_fundo.clone() {
                    ui.monospace(&path);
                    if ui.button("Trocar imagem…").clicked()
                        && let Some(path) = rfd::FileDialog::new()
                            .add_filter("Imagens", &["png", "jpg", "jpeg"])
                            .pick_file()
                    {
                        app.modulos.bingo.imagem_fundo = Some(path.display().to_string());
                        changed = true;
                    }
                    if ui.button("Remover").clicked() {
                        app.modulos.bingo.imagem_fundo = None;
                        changed = true;
                    }
                } else if ui.button("Selecionar imagem…").clicked()
                    && let Some(path) = rfd::FileDialog::new()
                        .add_filter("Imagens", &["png", "jpg", "jpeg"])
                        .pick_file()
                {
                    app.modulos.bingo.imagem_fundo = Some(path.display().to_string());
                    changed = true;
                }
            });
        });
        if changed {
            app.save_modulos();
        }

        if app.mode == crate::app::Mode::Bingo {
            crate::sorteio::show_bingo_controls(app, ui);
        } else {
            ui.add_space(16.0);
            ui.horizontal(|ui| {
                if ui.button("▶ Iniciar com chamadas automáticas").clicked() {
                    app.start_bingo(true);
                }
                if ui.button("Iniciar para chamada manual").clicked() {
                    app.start_bingo(false);
                }
            });
        }
        ui.add_space(8.0);
        ui.weak("A projeção destaca a chamada atual e mostra o histórico. Não há cartelas nem apuração de ganhadores.");
        ui.weak(format!(
            "Configuração salva em {}",
            app.modulos_path.display()
        ));
    });
}

fn tab_configuracoes(app: &mut CatholicLyricsApp, ui: &mut egui::Ui) {
    egui::CentralPanel::default().show(ui, |ui| {
        egui::ScrollArea::vertical()
            .id_salt("configuracoes_scroll")
            .auto_shrink([false, false])
            .show(ui, |ui| {
                ui.add_space(8.0);
                ui.heading("Configurações");
                ui.weak("Gerencie backups dos dados do Catholic Lyrics.");
                ui.add_space(12.0);

                ui.group(|ui| {
                    ui.label(RichText::new("Backup").strong());
                    ui.add_space(4.0);
                    let data_dir = crate::library::default_app_data_dir();
                    ui.label("Inclui os arquivos da pasta de dados do aplicativo:");
                    ui.monospace(data_dir.display().to_string());
                    ui.add_space(4.0);
                    ui.label(
                        "Conteúdo típico: biblioteca, missas, histórico, avisos e configurações.",
                    );
                    if let Some(path) = &app.file_path {
                        ui.add_space(4.0);
                        ui.label(format!(
                            "A apresentação atual também será incluída: {}",
                            path.display()
                        ));
                    }
                    ui.add_space(8.0);
                    if ui
                        .button("Criar backup (.zip)")
                        .on_hover_text("Gera um arquivo ZIP com os dados do projeto")
                        .clicked()
                    {
                        app.backup_project_files();
                    }
                });
                ui.add_space(18.0);
            });
    });
}

fn tab_sobre(app: &mut CatholicLyricsApp, ui: &mut egui::Ui) {
    egui::CentralPanel::default().show(ui, |ui| {
        egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
            ui.add_space(18.0);
            ui.label(
                RichText::new("Sobre Catholic Lyrics")
                    .size(30.0)
                    .strong()
                    .color(ACCENT),
            );
            ui.add_space(6.0);
            ui.weak(format!("Versão {}", env!("CARGO_PKG_VERSION")));

            ui.add_space(14.0);
            ui.group(|ui| {
                ui.label(RichText::new("O sistema").strong());
                ui.label(
                    "Catholic Lyrics ajuda a organizar letras, orações e apresentações de celebrações: monta apresentações em JSON com estrutura de seções, mantém uma biblioteca reutilizável de músicas, orações e preces, importa PowerPoint (.pptx/.ppt) como texto ou imagens e projeta em dois monitores com tela do apresentador.",
                );
            });

            ui.add_space(12.0);
            ui.group(|ui| {
                ui.label(RichText::new("Código-fonte e tecnologia").strong());
                ui.label("Aplicativo desktop em Rust (crate `slides`), interface com egui/eframe, sem serviços externos.");
                ui.label("Principais dependências: egui/eframe (interface), serde/serde_json (arquivos JSON), zip + roxmltree (leitura de .pptx), image (miniaturas/imagens de slides) e rfd (diálogos de arquivo).");
                ui.add_space(4.0);
                ui.label(RichText::new("Estrutura do código (src/)").strong());
                for line in [
                    "main.rs — entrada: linha de comando ou interface gráfica",
                    "cli.rs — comandos de terminal (importar, exportar, apresentar…)",
                    "app.rs — estado da aplicação e ações (arquivos, biblioteca, histórico)",
                    "editor.rs — telas: Principal (criação + biblioteca), Sobre e edição de slides",
                    "presenter.rs / presenter_state.rs — tela do apresentador e seu estado",
                    "library.rs — biblioteca de músicas/orações/preces (busca e inserção)",
                    "import.rs — importação de PowerPoint (.pptx nativo; .ppt via PowerPoint/LibreOffice)",
                    "model.rs — modelo da apresentação, slides e seções da celebração",
                    "render.rs / theme.rs — desenho dos slides e temas visuais",
                    "storage.rs — salvar/abrir JSON e exportar HTML",
                ] {
                    ui.monospace(line);
                }
            });

            ui.add_space(12.0);
            ui.group(|ui| {
                ui.label(RichText::new("Arquivos gerados").strong());
                ui.label("Apresentações em JSON; biblioteca em `biblioteca.json` ao lado do executável (buscada também na pasta do arquivo aberto) e histórico recente em `historico.json`.");
                ui.label("Slides importados como imagens são salvos como PNGs na pasta `<nome>_slides` ao lado do JSON de saída.");
            });

            ui.add_space(12.0);
            ui.group(|ui| {
                ui.label(RichText::new("Versões").strong());
                ui.monospace(format!("Versão atual: {}", env!("CARGO_PKG_VERSION")));
                ui.monospace(format!("Compilador: {}", env!("RUSTC_VERSION")));
                ui.add_space(6.0);
                ui.monospace(format!(
                    "Schema das apresentações: {}",
                    crate::model::SCHEMA_VERSION
                ));
                ui.monospace(format!(
                    "Schema da biblioteca: {}",
                    crate::library::LIBRARY_SCHEMA_VERSION
                ));
                ui.add_space(6.0);
                ui.label("Licença do projeto: MIT (ver Cargo.toml).");
            });

            let _ = app;
            ui.add_space(18.0);
        });
    });
}

fn stat_card(ui: &mut egui::Ui, label: &str, value: &str) {
    egui::Frame::group(ui.style()).show(ui, |ui| {
        ui.set_min_width(140.0);
        ui.label(RichText::new(label).weak());
        ui.label(RichText::new(value).size(22.0).strong().color(ACCENT));
    });
}

/// Aba Biblioteca em tela cheia: lista de arquivos à esquerda, cadastro à direita.
fn tab_biblioteca(app: &mut CatholicLyricsApp, ui: &mut egui::Ui) {
    egui::CentralPanel::default().show(ui, |ui| {
        egui::ScrollArea::vertical()
            .id_salt("biblioteca_scroll")
            .auto_shrink([false, false])
            .show(ui, |ui| {
                library_body(app, ui);
                ui.add_space(18.0);
            });
    });
}

fn library_body(app: &mut CatholicLyricsApp, ui: &mut egui::Ui) {
    ui.add_space(6.0);
    ui.horizontal_wrapped(|ui| {
        ui.heading("Cadastro / Biblioteca");
        ui.weak("Cadastre músicas, orações e preces para inserir na projeção.");
    });
    ui.add_space(4.0);
    ui.horizontal_wrapped(|ui| {
        if ui
            .button("Novo")
            .on_hover_text("Adiciona um item vazio na categoria selecionada.")
            .clicked()
        {
            app.library_add_item(app.library_kind);
        }
        if ui
            .button("Salvar")
            .on_hover_text(
                "Grava a biblioteca no arquivo vinculado (pergunta o caminho se ainda não houver)",
            )
            .clicked()
        {
            app.action_library_save();
        }
        ui.separator();
        let status = match (&app.library_path, app.library_dirty) {
            (Some(path), true) => format!("{} • alterações não salvas", path.display()),
            (Some(path), false) => path.display().to_string(),
            (None, true) => "sem arquivo • alterações não salvas".to_string(),
            (None, false) => "sem arquivo".to_string(),
        };
        let color = if app.library_dirty {
            ACCENT
        } else {
            ui.visuals().weak_text_color()
        };
        ui.colored_label(color, status);
    });

    ui.separator();
    ui.columns(2, |cols| {
            cols[0].heading("Arquivos cadastrados");
            cols[0].horizontal_wrapped(|ui| {
                for kind in LibraryItemKind::ALL {
                    let selected = app.library_kind == kind;
                    if ui.selectable_label(selected, kind.label()).clicked() {
                        app.library_kind = kind;
                        app.ensure_library_selection_for_kind();
                    }
                }
            });
            cols[0].add(
                egui::TextEdit::singleline(&mut app.library_query)
                    .hint_text("Buscar por título ou trecho…")
                    .desired_width(f32::INFINITY),
            );
            app.ensure_library_selection_for_kind();
            let results = app.library_search_results_for_kind(app.library_kind);
            cols[0].weak(format!("{} resultado(s)", results.len()));
            cols[0].separator();
            cols[0].weak("Clique em um arquivo para editar à direita; Excluir apaga o item.");
            let mut clicked: Option<usize> = None;
            let mut remove_idx: Option<usize> = None;
            egui::ScrollArea::vertical().id_salt("library_list").max_height(520.0).auto_shrink([false, false]).show(&mut cols[0], |ui| {
                for &idx in &results {
                    let Some(item) = app.library.items.get(idx) else { continue; };
                    let title = if item.title.trim().is_empty() { "(sem título)".to_string() } else { item.title.trim().to_string() };
                    let label = format!("{} · {}", item.kind.label(), title);
                    let selected = idx == app.library_selected;
                    ui.horizontal(|ui| {
                        if ui.selectable_label(selected, label).clicked() { clicked = Some(idx); }
                        if ui
                            .small_button("Excluir")
                            .on_hover_text(format!("Excluir “{title}” da biblioteca"))
                            .clicked()
                        {
                            remove_idx = Some(idx);
                        }
                    });
                }
            });
            if let Some(idx) = clicked { app.library_selected = idx; }
            if let Some(idx) = remove_idx {
                app.library_selected = idx;
                app.library_remove_item();
            }

            cols[1].heading("Cadastro / edição");
            let current_idx = if results.contains(&app.library_selected) {
                Some(app.library_selected)
            } else {
                results.first().copied()
            };
            if let Some(idx) = current_idx {
                app.library_selected = idx;
            }
            if app.library.items.is_empty() {
                cols[1].weak("Nenhum item. Use “Novo”, ou cole um texto abaixo.");
            } else if let Some(idx) = current_idx {
                let mut changed = false;
                {
                    let item = &mut app.library.items[idx];
                    cols[1].horizontal(|ui| {
                        ui.label("Tipo:");
                        for kind in LibraryItemKind::ALL {
                            if ui.selectable_value(&mut item.kind, kind, kind.label()).changed() { changed = true; }
                        }
                    });
                    cols[1].label("Título");
                    if cols[1].add(egui::TextEdit::singleline(&mut item.title).desired_width(f32::INFINITY)).changed() { changed = true; }
                    cols[1].label("Conteúdo — letra da música / oração (blocos separados por linha em branco viram slides)");
                    if cols[1].add(egui::TextEdit::multiline(&mut item.content).desired_width(f32::INFINITY).desired_rows(18)).changed() { changed = true; }
                    cols[1].label("Fonte / autor (opcional)");
                    if cols[1].add(egui::TextEdit::singleline(&mut item.source).desired_width(f32::INFINITY)).changed() { changed = true; }
                    cols[1].label("Tags (opcional, separadas por vírgula)");
                    if cols[1].add(egui::TextEdit::singleline(&mut item.tags).desired_width(f32::INFINITY)).changed() { changed = true; }
                    cols[1].label("Seção sugerida (opcional)");
                    let mut section = item.suggested_section.clone();
                    egui::ComboBox::from_id_salt("library_suggested_section")
                        .selected_text(if section.trim().is_empty() { "Sem seção".to_string() } else { section.clone() })
                        .show_ui(&mut cols[1], |ui| {
                            ui.selectable_value(&mut section, String::new(), "Sem seção");
                            for sec in SECTION_OPTIONS { ui.selectable_value(&mut section, sec.to_string(), sec); }
                        });
                    if section != item.suggested_section { item.suggested_section = section; changed = true; }

                    let blocks = crate::library::split_content_blocks(&item.content).len();
                    cols[1].weak(format!("{blocks} bloco(s)/slide(s)"));

                }
                if changed {
                    app.library_dirty = true;
                }
            } else {
                cols[1].weak("Nenhum item nesta categoria. Use “Novo”.");
            }
        });
}

fn slide_list_body(app: &mut CatholicLyricsApp, ui: &mut egui::Ui) {
    let issues = app.presentation.validate();

    {
        ui.add_space(6.0);
        ui.heading(format!("Slides ({})", app.presentation.slides.len()));
        ui.horizontal_wrapped(|ui| {
            if ui.button("Remover").clicked() {
                app.remove_slide();
            }
            if ui.button("Subir").clicked() {
                app.move_slide(-1);
            }
            if ui.button("Descer").clicked() {
                app.move_slide(1);
            }
        });

        if !issues.is_empty() {
            let errors = issues
                .iter()
                .filter(|i| i.severity == Severity::Error)
                .count();
            let warnings = issues.len() - errors;
            let color = if errors > 0 {
                ERROR_COLOR
            } else {
                WARNING_COLOR
            };
            ui.colored_label(color, format!("{errors} erro(s) · {warnings} aviso(s)"));
        }

        ui.separator();

        egui::CollapsingHeader::new("Missas (arquivos)")
            .default_open(false)
            .show(ui, |ui| {
                let mut query = ui.data_mut(|d| {
                    d.get_temp::<String>(egui::Id::new("missas_query"))
                        .unwrap_or_default()
                });
                ui.add(
                    egui::TextEdit::singleline(&mut query)
                        .hint_text("Buscar arquivo de missa…")
                        .desired_width(f32::INFINITY),
                );
                ui.data_mut(|d| d.insert_temp(egui::Id::new("missas_query"), query.clone()));

                let query_norm = crate::model::normalize_text(&query);
                let files = app.missa_files();
                egui::ScrollArea::vertical()
                    .id_salt("missas_files")
                    .max_height(180.0)
                    .auto_shrink([false, false])
                    .show(ui, |ui| {
                        let mut shown = 0usize;
                        for path in files {
                            let name = path
                                .file_stem()
                                .and_then(|n| n.to_str())
                                .unwrap_or("arquivo")
                                .to_string();
                            if !query_norm.is_empty()
                                && !crate::model::normalize_text(&name).contains(&query_norm)
                            {
                                continue;
                            }
                            shown += 1;
                            if ui
                                .selectable_label(false, &name)
                                .on_hover_text(path.display().to_string())
                                .clicked()
                            {
                                app.request_open_path(path);
                            }
                        }
                        if shown == 0 {
                            ui.weak("Nenhum arquivo encontrado na pasta missas.");
                        }
                    });
            });

        ui.separator();
        ui.label(RichText::new("Inserir da biblioteca").strong());
        let response = ui.add(
            egui::TextEdit::singleline(&mut app.library_query)
                .hint_text("Buscar música, oração ou prece? (Enter insere)")
                .desired_width(f32::INFINITY),
        );
        let query_active = !app.library_query.trim().is_empty();
        // Item a inserir neste quadro (clique em um resultado ou Enter).
        let mut insert_index: Option<usize> = None;

        if query_active || response.has_focus() {
            let results = app.library_search_results();
            if results.is_empty() {
                ui.weak("Nenhum item encontrado.");
            } else {
                // Mantém o destaque sempre dentro dos resultados (para o Enter).
                if !results.contains(&app.library_selected) {
                    app.library_selected = results[0];
                }

                // Setas ↑/↓ movem o destaque enquanto digita na busca.
                if response.has_focus() {
                    let down = ui
                        .input_mut(|i| i.consume_key(egui::Modifiers::NONE, egui::Key::ArrowDown));
                    let up =
                        ui.input_mut(|i| i.consume_key(egui::Modifiers::NONE, egui::Key::ArrowUp));
                    if (down || up)
                        && let Some(pos) =
                            results.iter().position(|idx| *idx == app.library_selected)
                    {
                        let new_pos = if down {
                            (pos + 1).min(results.len() - 1)
                        } else {
                            pos.saturating_sub(1)
                        };
                        app.library_selected = results[new_pos];
                    }
                }

                // Enter na busca insere o item destacado (igual a clicar nele).
                let enter_pressed = ui.input(|i| i.key_pressed(egui::Key::Enter));
                if enter_pressed && (response.has_focus() || response.lost_focus()) {
                    insert_index = Some(app.library_selected);
                }

                egui::ScrollArea::vertical()
                    .id_salt("library_quick_results")
                    .max_height(220.0)
                    .show(ui, |ui| {
                        for idx in results.into_iter().take(50) {
                            let Some(item) = app.library.items.get(idx) else {
                                continue;
                            };
                            let label = format!(
                                "{} · {}",
                                item.kind.label(),
                                if item.title.trim().is_empty() {
                                    "(sem título)"
                                } else {
                                    item.title.trim()
                                }
                            );
                            if ui
                                .selectable_label(idx == app.library_selected, label)
                                .on_hover_text(
                                    "Clique para inserir na apresentação (Enter insere o item destacado)",
                                )
                                .clicked()
                            {
                                insert_index = Some(idx);
                                app.library_selected = idx;
                            }
                        }
                    });
            }
            ui.horizontal(|ui| {
                ui.weak("Clique em um item ou pressione Enter para inserir na apresentação.");
                if query_active && ui.small_button("Limpar busca").clicked() {
                    app.library_query.clear();
                }
            });
        } else {
            ui.horizontal(|ui| {
                let count = app.library.items.len();
                ui.weak(format!(
                    "{count} item(ns) cadastrado(s) — gerenciar na aba Biblioteca"
                ));
            });
        }

        // Seção sugerida + inserir na projeção (aplicada ao item destacado).
        if !app.library.items.is_empty() {
            let idx = app
                .library_selected
                .min(app.library.items.len().saturating_sub(1));
            app.library_selected = idx;
            let mut changed = false;
            let mut insert_clicked = false;
            {
                let item = &mut app.library.items[idx];
                let item_title = if item.title.trim().is_empty() {
                    item.kind.label().to_string()
                } else {
                    item.title.trim().to_string()
                };
                ui.label(format!("Seção sugerida de “{item_title}” (opcional)"));
                let mut section = item.suggested_section.clone();
                egui::ComboBox::from_id_salt("montagem_suggested_section")
                    .selected_text(if section.trim().is_empty() {
                        "Sem seção".to_string()
                    } else {
                        section.clone()
                    })
                    .show_ui(ui, |ui| {
                        ui.selectable_value(&mut section, String::new(), "Sem seção");
                        for sec in SECTION_OPTIONS {
                            ui.selectable_value(&mut section, sec.to_string(), sec);
                        }
                    });
                if section != item.suggested_section {
                    item.suggested_section = section;
                    changed = true;
                }
                ui.horizontal(|ui| {
                    if ui
                        .button("Inserir na projeção")
                        .on_hover_text("Insere os slides do item destacado na apresentação")
                        .clicked()
                    {
                        insert_clicked = true;
                    }
                    let blocks = crate::library::split_content_blocks(&item.content).len();
                    ui.weak(format!("{blocks} bloco(s)/slide(s) ao inserir"));
                });
            }
            if changed {
                app.library_dirty = true;
            }
            if insert_clicked {
                insert_index = Some(idx);
            }
        }

        if let Some(idx) = insert_index {
            app.insert_library_item_into_presentation(idx);
        }

        ui.separator();

        let mut clicked_slide: Option<(usize, bool, bool)> = None;
        let mut save_as_requested = false;
        let mut previous_section: Option<String> = None;
        let groups = crate::model::group_slides(&app.presentation.slides);
        let total_slides = app.presentation.slides.len();

        let mut row_rects: Vec<(usize, egui::Rect)> = Vec::new();
        let mut loaded_this_frame: usize = 0;
        const NEW_THUMBS_PER_FRAME: usize = 6;
        const THUMB_MAX_W: u32 = 240;

        let list_output = egui::ScrollArea::vertical()
            .id_salt("slides_list_scroll")
            .auto_shrink([false, false])
            .show(ui, |ui| {
                for group in groups {
                    // Cabeçalho de seção sempre que a seção muda.
                    if previous_section.as_deref() != Some(group.section.as_str()) {
                        previous_section = Some(group.section.clone());
                        let label = if group.section.is_empty() {
                            NO_SECTION_LABEL
                        } else {
                            group.section.as_str()
                        };
                        ui.add_space(4.0);
                        ui.label(
                            RichText::new(label.to_uppercase())
                                .small()
                                .strong()
                                .color(ACCENT),
                        );
                    }

                    if let Some(song_title) = &group.title {
                        // Grupo da música: cabeçalho recolhível + slides em miniatura.
                        egui::CollapsingHeader::new(
                            RichText::new(format!(
                                "{}  ({} slides)",
                                song_title,
                                group.indices.len()
                            ))
                            .strong(),
                        )
                        .id_salt(("song_group", group.indices[0]))
                        .default_open(true)
                        .show(ui, |ui| {
                            for &index in &group.indices {
                                if let Some(action) = slide_list_row(
                                    ui,
                                    &app.presentation,
                                    index,
                                    app.is_slide_selected(index),
                                    &issues,
                                    &mut loaded_this_frame,
                                    NEW_THUMBS_PER_FRAME,
                                    THUMB_MAX_W,
                                    &mut row_rects,
                                ) {
                                    match action {
                                        SlideRowClick::Select => {
                                            clicked_slide = Some((index, false, false))
                                        }
                                        SlideRowClick::Toggle => {
                                            clicked_slide = Some((index, true, false))
                                        }
                                        SlideRowClick::Range => {
                                            clicked_slide = Some((index, false, true))
                                        }
                                        SlideRowClick::SaveAs => {
                                            if !app.is_slide_selected(index) {
                                                clicked_slide = Some((index, false, false));
                                            }
                                            save_as_requested = true;
                                        }
                                    }
                                }
                            }
                        });
                    } else {
                        for &index in &group.indices {
                            if let Some(action) = slide_list_row(
                                ui,
                                &app.presentation,
                                index,
                                app.is_slide_selected(index),
                                &issues,
                                &mut loaded_this_frame,
                                NEW_THUMBS_PER_FRAME,
                                THUMB_MAX_W,
                                &mut row_rects,
                            ) {
                                match action {
                                    SlideRowClick::Select => {
                                        clicked_slide = Some((index, false, false))
                                    }
                                    SlideRowClick::Toggle => {
                                        clicked_slide = Some((index, true, false))
                                    }
                                    SlideRowClick::Range => {
                                        clicked_slide = Some((index, false, true))
                                    }
                                    SlideRowClick::SaveAs => {
                                        if !app.is_slide_selected(index) {
                                            clicked_slide = Some((index, false, false));
                                        }
                                        save_as_requested = true;
                                    }
                                }
                            }
                        }
                    }
                }
            });

        if let Some((index, toggle, range)) = clicked_slide {
            if toggle {
                app.toggle_slide_selection(index);
            } else if range {
                app.extend_slide_selection(index);
            } else {
                app.select_slide_only(index);
            }
            ui.ctx().request_repaint();
        }
        if save_as_requested {
            let indices = app.selected_slide_indices();
            let title = indices
                .first()
                .and_then(|i| app.presentation.slides.get(*i))
                .map(|slide| slide.title.trim().to_string())
                .filter(|title| !title.is_empty())
                .unwrap_or_else(|| "Novo item".to_string());
            app.library_export = Some(crate::app::LibraryExportDraft {
                title,
                kind: app.library_kind,
                indices,
            });
        }

        // Arrastar e soltar: reordena os slides da lista.
        let list_rect = list_output.inner_rect;
        let pointer = ui.ctx().pointer_latest_pos();
        let dragging = egui::DragAndDrop::payload::<SlideDragPayload>(ui.ctx());
        let mut drop_target: Option<usize> = None;

        if let Some(payload) = dragging.as_ref() {
            // Fantasma da miniatura acompanhando o ponteiro.
            if let Some(pointer) = pointer {
                let ghost = egui::Rect::from_center_size(pointer, egui::vec2(120.0, 67.5));
                let layer =
                    egui::LayerId::new(egui::Order::Tooltip, ui.id().with("slide_drag_ghost"));
                let painter = ui.ctx().layer_painter(layer);
                painter.rect_filled(
                    ghost,
                    4.0,
                    Color32::from_rgba_unmultiplied(ACCENT.r(), ACCENT.g(), ACCENT.b(), 60),
                );
                painter.rect_stroke(
                    ghost,
                    4.0,
                    egui::Stroke::new(2.0, ACCENT),
                    StrokeKind::Inside,
                );
                painter.text(
                    ghost.center(),
                    egui::Align2::CENTER_CENTER,
                    format!("{:02}", payload.0 + 1),
                    egui::FontId::proportional(20.0),
                    ACCENT,
                );
            }

            // Posição de soltura: antes do primeiro slide cujo centro está abaixo do ponteiro.
            if let Some(pointer) = pointer
                && list_rect.expand2(egui::vec2(0.0, 16.0)).contains(pointer)
                && !row_rects.is_empty()
            {
                let target = row_rects
                    .iter()
                    .find(|(_, rect)| pointer.y < rect.center().y)
                    .map(|(index, _)| *index)
                    .unwrap_or(total_slides);
                drop_target = Some(target);

                // Linha laranja indicando onde o slide vai entrar.
                let y = row_rects
                    .iter()
                    .find(|(index, _)| *index == target)
                    .map(|(_, rect)| rect.top() - 2.0)
                    .unwrap_or_else(|| {
                        row_rects
                            .last()
                            .map(|(_, rect)| rect.bottom() + 2.0)
                            .unwrap_or(pointer.y)
                    });
                ui.painter().line_segment(
                    [
                        pos2(list_rect.left() + 2.0, y),
                        pos2(list_rect.right() - 2.0, y),
                    ],
                    egui::Stroke::new(3.0, ACCENT),
                );
            }
        }

        let released = ui.ctx().input(|i| i.pointer.any_released());
        if released
            && dragging.is_some()
            && let Some(target) = drop_target
            && let Some(payload) = egui::DragAndDrop::take_payload::<SlideDragPayload>(ui.ctx())
        {
            let from = payload.0;
            let to = if target > from { target - 1 } else { target };
            if app.move_slide_to(from, to) {
                ui.ctx().request_repaint();
            }
        }
    }
}

/// Carga do arrastar-e-soltar da lista de slides (índice de origem).
#[derive(Clone, Copy, Debug)]
struct SlideDragPayload(usize);

#[derive(Clone, Copy, Debug)]
enum SlideRowClick {
    Select,
    Toggle,
    Range,
    SaveAs,
}

/// Desenha uma linha da lista de slides com a miniatura do slide no lugar do nome.
#[allow(clippy::too_many_arguments)]
fn slide_list_row(
    ui: &mut egui::Ui,
    presentation: &crate::model::Presentation,
    index: usize,
    selected: bool,
    issues: &[ValidationIssue],
    loaded_this_frame: &mut usize,
    max_new_thumbs: usize,
    thumb_max_w: u32,
    row_rects: &mut Vec<(usize, egui::Rect)>,
) -> Option<SlideRowClick> {
    let Some(slide) = presentation.slides.get(index) else {
        return None;
    };
    let total = presentation.slides.len();

    let row_width = ui.available_width().max(120.0);
    let thumb_w = (row_width * 0.5).clamp(96.0, 210.0);
    let thumb_h = thumb_w * 9.0 / 16.0;
    let row_h = thumb_h.max(40.0);

    let (row_rect, response) =
        ui.allocate_exact_size(egui::vec2(row_width, row_h), egui::Sense::click_and_drag());
    response.dnd_set_drag_payload(SlideDragPayload(index));
    row_rects.push((index, row_rect));

    // `selected` vem do chamador (suporta multi-seleção).
    let has_error = issues
        .iter()
        .any(|issue| issue.slide == Some(index) && issue.severity == Severity::Error);
    let has_warning = issues
        .iter()
        .any(|issue| issue.slide == Some(index) && issue.severity == Severity::Warning);

    let painter = ui.painter_at(row_rect);
    if selected {
        painter.rect_filled(
            row_rect,
            4.0,
            Color32::from_rgba_unmultiplied(ACCENT.r(), ACCENT.g(), ACCENT.b(), 36),
        );
    } else if response.hovered() {
        painter.rect_filled(
            row_rect,
            4.0,
            Color32::from_rgba_unmultiplied(255, 255, 255, 12),
        );
    }

    let thumb_rect = egui::Rect::from_min_size(
        pos2(row_rect.left() + 2.0, row_rect.center().y - thumb_h * 0.5),
        egui::vec2(thumb_w, thumb_h),
    );

    let is_image = !slide.image_path.trim().is_empty();
    let visible = row_rect.intersects(ui.clip_rect().expand2(egui::vec2(0.0, 220.0)));
    let cached = render::slide_image_cached(ui.ctx(), &slide.image_path, thumb_max_w);
    let can_load = !is_image || cached || *loaded_this_frame < max_new_thumbs;

    if visible && can_load {
        if is_image && !cached {
            *loaded_this_frame += 1;
        }
        render::preview_in_rect_sized(
            ui,
            presentation,
            slide,
            None,
            index + 1,
            total,
            thumb_rect,
            thumb_max_w,
        );
    } else {
        painter.rect_filled(thumb_rect, 0.0, Color32::from_rgb(0x22, 0x25, 0x2E));
    }

    painter.rect_stroke(
        thumb_rect,
        0.0,
        egui::Stroke::new(
            1.5,
            if selected {
                ACCENT
            } else {
                Color32::from_gray(70)
            },
        ),
        StrokeKind::Inside,
    );

    // Número do slide e marcador de erro/aviso (sem o nome do slide).
    let text_left = thumb_rect.right() + 8.0;
    let number_color = if has_error {
        ERROR_COLOR
    } else if has_warning {
        WARNING_COLOR
    } else if selected {
        ACCENT
    } else {
        ui.visuals().text_color()
    };
    painter.text(
        pos2(text_left, row_rect.center().y),
        egui::Align2::LEFT_CENTER,
        format!("{:02}", index + 1),
        egui::FontId::proportional(15.0),
        number_color,
    );
    let marker = if has_error {
        "(!)"
    } else if has_warning {
        "(?)"
    } else {
        ""
    };
    if !marker.is_empty() {
        painter.text(
            pos2(text_left, row_rect.center().y + 16.0),
            egui::Align2::LEFT_CENTER,
            marker,
            egui::FontId::proportional(12.0),
            number_color,
        );
    }

    let mut action = None;
    response.context_menu(|ui| {
        if ui
            .button("Salvar selecionado(s) na biblioteca...")
            .clicked()
        {
            action = Some(SlideRowClick::SaveAs);
            ui.close();
        }
    });

    if action.is_none() && response.clicked() {
        let modifiers = ui.input(|i| i.modifiers);
        action = Some(if modifiers.command || modifiers.ctrl {
            SlideRowClick::Toggle
        } else if modifiers.shift {
            SlideRowClick::Range
        } else {
            SlideRowClick::Select
        });
    }
    action
}

fn library_export_window(app: &mut CatholicLyricsApp, ctx: &egui::Context) {
    let Some(mut draft) = app.library_export.clone() else {
        return;
    };
    let mut open = true;
    let mut save_now = false;
    let mut cancel = false;

    egui::Window::new("Salvar na biblioteca")
        .open(&mut open)
        .collapsible(false)
        .resizable(false)
        .anchor(egui::Align2::CENTER_CENTER, [0.0, 0.0])
        .show(ctx, |ui| {
            ui.label("Crie um novo item da biblioteca a partir dos slides selecionados.");
            ui.add_space(6.0);
            ui.label("Título");
            ui.add(egui::TextEdit::singleline(&mut draft.title).desired_width(320.0));
            ui.add_space(6.0);
            ui.label("Categoria / pasta");
            ui.horizontal_wrapped(|ui| {
                for kind in LibraryItemKind::ALL {
                    ui.selectable_value(&mut draft.kind, kind, kind.label());
                }
            });
            let dest = crate::library::library_item_path(
                &crate::library::default_library_base_dir(),
                draft.kind,
                &draft.title,
            );
            ui.add_space(6.0);
            ui.small(format!("Destino: {}", dest.display()));
            ui.small(format!("{} slide(s) selecionado(s).", draft.indices.len()));
            ui.add_space(10.0);
            ui.horizontal(|ui| {
                if ui.button("Salvar").clicked() {
                    save_now = true;
                }
                if ui.button("Cancelar").clicked() {
                    cancel = true;
                }
            });
        });

    if save_now {
        match app.save_selected_slides_as_library_item(&draft.indices, draft.kind, &draft.title) {
            Ok(path) => {
                app.toast(
                    format!("Item salvo na biblioteca: {}", path.display()),
                    false,
                );
                app.library_export = None;
            }
            Err(err) => {
                app.toast(err, true);
                app.library_export = Some(draft);
            }
        }
    } else if cancel || !open {
        app.library_export = None;
    } else {
        app.library_export = Some(draft);
    }
}

fn slide_editor_body(app: &mut CatholicLyricsApp, ui: &mut egui::Ui) {
    if app.presentation.slides.is_empty() {
        ui.vertical_centered(|ui| {
            ui.add_space(48.0);
            ui.heading("Nenhum slide na apresentação");
            ui.label("Crie o primeiro slide para começar.");
            ui.add_space(8.0);
            if ui.button("+ Criar primeiro slide").clicked() {
                app.add_slide();
            }
        });
        return;
    }

    if app.selected_slide >= app.presentation.slides.len() {
        app.selected_slide = app.presentation.slides.len() - 1;
    }
    let index = app.selected_slide;

    egui::ScrollArea::vertical()
            .auto_shrink([false, false])
            .show(ui, |ui| {
                ui.horizontal(|ui| {
                    ui.heading(format!("Slide {}", index + 1));
                    ui.weak(format!("de {}", app.presentation.slides.len()));
                });
                ui.add_space(4.0);

                let snapshot = app.presentation.slides[index].clone();

                if snapshot.kind == SlideKind::Choice && !snapshot.options.is_empty() {
                    ui.horizontal_wrapped(|ui| {
                        ui.label("Pré-visualizar alternativa:");
                        for (option_index, option) in snapshot.options.iter().enumerate() {
                            let selected = app.preview_option == Some(option_index);
                            if ui
                                .selectable_label(selected, format!("{}", option_index + 1))
                                .on_hover_text(option.as_str())
                                .clicked()
                            {
                                app.preview_option = if selected {
                                    None
                                } else {
                                    Some(option_index)
                                };
                            }
                        }
                    });
                }

                render::preview(
                    ui,
                    &app.presentation,
                    &snapshot,
                    app.preview_option,
                    index + 1,
                    app.presentation.slides.len(),
                    560.0,
                );

                // O formulário “Conteúdo do slide” não fica na Montagem; a edição
                // de texto/alternativas acontece na janela “Edição ao vivo” (Ctrl+E).

                let slide_issues: Vec<ValidationIssue> = app
                    .presentation
                    .validate()
                    .into_iter()
                    .filter(|issue| issue.slide == Some(index))
                    .collect();
                if !slide_issues.is_empty() {
                    ui.add_space(8.0);
                    ui.separator();
                    ui.heading("Pontos de atenção neste slide");
                    for issue in &slide_issues {
                        show_issue(ui, issue);
                    }
                }

                ui.add_space(10.0);
                ui.separator();
                ui.weak(
                    "Dica: pressione F5 para entrar no modo apresentador. Lá, edições ao vivo não aparecem ao público até você clicar em “Atualizar slide ativo”.",
                );
            });
}

/// Formulário reutilizado (editor e modo apresentador) para editar um slide.
///
/// Devolve `true` se algo foi modificado.
pub fn slide_editor_ui(ui: &mut egui::Ui, slide: &mut Slide, id_salt: &str, index: usize) -> bool {
    let mut changed = false;

    ui.push_id((id_salt, index), |ui| {
        ui.label(RichText::new("Título do slide").strong());
        // Multilinha para suportar títulos com quebra de linha (comuns em PPTs importados).
        let title_rows = slide.title.split('\n').count().clamp(1, 3);
        if ui
            .add(
                egui::TextEdit::multiline(&mut slide.title)
                    .hint_text("Ex.: Bem-vindos à celebração")
                    .desired_rows(title_rows)
                    .desired_width(f32::INFINITY),
            )
            .changed()
        {
            changed = true;
        }

        ui.add_space(4.0);
        ui.label(RichText::new("Tipo de slide").strong());
        let previous_kind = slide.kind;
        egui::ComboBox::from_id_salt("slide_kind")
            .selected_text(slide.kind.label())
            .width(260.0)
            .show_ui(ui, |ui| {
                ui.selectable_value(
                    &mut slide.kind,
                    SlideKind::Normal,
                    SlideKind::Normal.label(),
                );
                ui.selectable_value(
                    &mut slide.kind,
                    SlideKind::Choice,
                    SlideKind::Choice.label(),
                );
            });
        if slide.kind != previous_kind {
            changed = true;
            if slide.kind == SlideKind::Choice && slide.options.is_empty() {
                slide.options = vec![String::new(), String::new(), String::new()];
            }
        }

        // A seção/rito do slide é definida em “Seção sugerida” no painel lateral
        // da Montagem (ou na Biblioteca), ao inserir o item na apresentação.
        ui.add_space(4.0);
        match slide.kind {
            SlideKind::Normal => {
                ui.label(RichText::new("Texto do slide").strong());
                ui.weak("Uma linha por parágrafo.");
                if ui
                    .add(
                        egui::TextEdit::multiline(&mut slide.body)
                            .hint_text("Bem-vindos à celebração!\nCanto de entrada")
                            .desired_rows(6)
                            .desired_width(f32::INFINITY),
                    )
                    .changed()
                {
                    changed = true;
                }
            }
            SlideKind::Choice => {
                ui.label(RichText::new("Alternativas").strong());
                ui.weak(
                    "Durante a apresentação o operador escolhe qual alternativa o público verá.",
                );
                let mut remove_index: Option<usize> = None;
                for (option_index, option) in slide.options.iter_mut().enumerate() {
                    ui.horizontal(|ui| {
                        ui.label(format!("{}", option_index + 1));
                        let width = (ui.available_width() - 92.0).max(120.0);
                        if ui
                            .add(
                                egui::TextEdit::singleline(option)
                                    .hint_text(format!("Alternativa {}", option_index + 1))
                                    .desired_width(width),
                            )
                            .changed()
                        {
                            changed = true;
                        }
                        if ui.button("Remover").clicked() {
                            remove_index = Some(option_index);
                        }
                    });
                }
                if let Some(remove_index) = remove_index {
                    slide.options.remove(remove_index);
                    changed = true;
                }
                if ui.button("+ Adicionar alternativa").clicked() {
                    slide.options.push(String::new());
                    changed = true;
                }
            }
        }

        ui.add_space(4.0);
        ui.label(RichText::new("Notas do apresentador").strong());
        ui.weak("Visíveis apenas na janela de controle, nunca para o público.");
        if ui
            .add(
                egui::TextEdit::multiline(&mut slide.notes)
                    .hint_text("Anotações, lembretes, tempo…")
                    .desired_rows(3)
                    .desired_width(f32::INFINITY),
            )
            .changed()
        {
            changed = true;
        }
    });

    changed
}

/// Modal de confirmação exibido quando há alterações não salvas antes de
/// criar uma apresentação nova ou abrir outra.
pub fn pending_action_modal(app: &mut CatholicLyricsApp, ctx: &egui::Context) {
    if app.pending_action.is_none() {
        return;
    }
    let mut save_first = false;
    let mut discard = false;
    let mut cancel = false;

    egui::Window::new("Alterações não salvas")
        .collapsible(false)
        .resizable(false)
        .anchor(egui::Align2::CENTER_CENTER, [0.0, 0.0])
        .show(ctx, |ui| {
            ui.label("Existem alterações não salvas na apresentação atual.");
            ui.label("O que deseja fazer antes de continuar?");
            ui.add_space(8.0);
            ui.horizontal(|ui| {
                if ui.button("Salvar e continuar").clicked() {
                    save_first = true;
                }
                if ui.button("Descartar alterações").clicked() {
                    discard = true;
                }
                if ui.button("Cancelar").clicked() {
                    cancel = true;
                }
            });
        });

    if save_first {
        app.resolve_pending_action(true);
    } else if discard {
        app.resolve_pending_action(false);
    } else if cancel {
        app.cancel_pending_action();
    }
}

/// Modal de confirmação exibido quando a validação encontra problemas antes de apresentar.
pub fn confirm_modal(app: &mut CatholicLyricsApp, ctx: &egui::Context) {
    let Some(issues) = app.pending_issues.clone() else {
        return;
    };

    let mut go_to: Option<Option<usize>> = None;
    let mut present_anyway = false;

    egui::Window::new("Antes de apresentar")
        .collapsible(false)
        .resizable(false)
        .anchor(egui::Align2::CENTER_CENTER, [0.0, 0.0])
        .show(ctx, |ui| {
            ui.label(format!(
                "O app encontrou {} ponto(s) de atenção:",
                issues.len()
            ));
            ui.add_space(6.0);
            for issue in &issues {
                ui.horizontal_wrapped(|ui| {
                    let color = issue_color(issue.severity);
                    match issue.slide {
                        Some(index) => {
                            ui.colored_label(
                                color,
                                format!("{} · Slide {}:", issue.severity.label(), index + 1),
                            );
                            ui.label(&issue.message);
                            if ui.small_button("Ir para").clicked() {
                                go_to = Some(Some(index));
                            }
                        }
                        None => {
                            ui.colored_label(color, format!("{}:", issue.severity.label()));
                            ui.label(&issue.message);
                        }
                    }
                });
            }
            ui.add_space(10.0);
            ui.separator();
            ui.horizontal(|ui| {
                if ui
                    .button("Corrigir agora")
                    .on_hover_text("Volta ao editor no primeiro slide com problema")
                    .clicked()
                {
                    go_to = Some(issues.iter().find_map(|issue| issue.slide));
                }
                if ui
                    .add(
                        egui::Button::new(RichText::new("Apresentar mesmo assim").strong())
                            .fill(ACCENT_DARK),
                    )
                    .clicked()
                {
                    present_anyway = true;
                }
            });
        });

    if present_anyway {
        app.pending_issues = None;
        app.enter_presenter();
    } else if let Some(target) = go_to {
        app.pending_issues = None;
        if let Some(index) = target {
            app.selected_slide = index.min(app.presentation.slides.len().saturating_sub(1));
            app.preview_option = None;
        }
    }
}

fn help_window(app: &mut CatholicLyricsApp, ctx: &egui::Context) {
    if !app.show_help {
        return;
    }
    let mut open = true;
    egui::Window::new("Ajuda")
        .open(&mut open)
        .collapsible(false)
        .resizable(false)
        .default_width(520.0)
        .show(ctx, |ui| {
            ui.heading("Fluxo básico");
            ui.label("1. Monte os slides na lista à esquerda.");
            ui.label("2. Edite título, texto, alternativas e notas.");
            ui.label("3. Clique em “Apresentar (F5)”.");
            ui.label("4. A janela de exibição abre no segundo monitor / projetor.");
            ui.label("5. Controle pelos botões, pela grade de slides ou pelo teclado.");

            ui.add_space(8.0);
            ui.heading("Atalhos no editor");
            ui.label("Ctrl+N — nova apresentação");
            ui.label("Ctrl+O — abrir apresentação");
            ui.label("Ctrl+S — salvar");
            ui.label("Ctrl+Shift+S — salvar como");
            ui.label("F5 — iniciar o modo apresentador");

            ui.add_space(8.0);
            ui.heading("Atalhos no modo apresentador");
            ui.label("Seta direita, PageDown ou espaço — próximo slide");
            ui.label("Seta esquerda ou PageUp — slide anterior");
            ui.label("Home / End — primeiro / último slide");
            ui.label("B — tela preta / mostrar slide");
            ui.label("F — alternar entre monitor (tela cheia) e janela flutuante");
            ui.label("Esc — sair do modo apresentador");

            ui.add_space(8.0);
            ui.heading("Dois monitores");
            ui.label("Windows: pressione Windows + P e escolha “Estender” (não “Duplicar”).");
            ui.label("No modo apresentador, escolha o monitor da exibição na barra de ferramentas.");
            ui.label("A janela de controle continua visível no seu monitor, com o próximo slide e as notas.");

            ui.add_space(8.0);
            ui.heading("Arquivos");
            ui.label("Apresentações são salvas em JSON e podem ser exportadas como HTML.");
            ui.label("Arraste um arquivo .json para a janela para abri-lo diretamente.");
            ui.label("Se houver alterações não salvas, o app pergunta antes de descartá-las.");

            ui.add_space(8.0);
            ui.heading("Seções da celebração");
            ui.label("Cada slide pode pertencer a: Ritos Iniciais, Liturgia da Palavra, Liturgia Eucarística ou Ritos Finais.");
            ui.label("Estruturas de seções disponíveis (importação e linha de comando):");
            for preset in StructurePreset::ALL {
                ui.label(format!("• {}", preset.label()));
            }
            ui.label("Na importação/CLI, os slides são classificados por palavras-chave (Canto de Abertura, Primeira Leitura, Salmo, Evangelho, Oração Eucarística, Pai Nosso, Cordeiro de Deus, Bênção Final, Canto Final, etc.).");
            ui.label("Slides sem palavras-chave herdam a seção do slide anterior; a capa vai para a primeira seção.");
            ui.label("Quando a estrutura tem 3 seções, o conteúdo de Liturgia da Palavra e Liturgia Eucarística fica na seção do meio.");
            ui.label("Na Montagem, use “Seção sugerida” (painel lateral) ou na Biblioteca para definir a seção do item antes de inseri-lo.");
            ui.label("A linha de comando pode reclassificar um JSON com `slides estrutura` e importar já estruturado com `slides importar --estrutura`.");

            ui.add_space(8.0);

        });
    app.show_help = open;
}
