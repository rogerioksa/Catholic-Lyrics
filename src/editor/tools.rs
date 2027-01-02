use egui::{Color32, RichText};
use std::path::Path;

use crate::app::CatholicLyricsApp;
use crate::library::LibraryKind;
use crate::theme::ThemeId;

use super::{ACCENT, ACCENT_DARK, ERROR_COLOR, SUCCESS_COLOR, WARNING_COLOR};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
enum AvisosSubTab {
    #[default]
    Console,
    ConteudoEspera,
    Relogio,
    SequenciaAvisos,
}

impl AvisosSubTab {
    fn label(self) -> &'static str {
        match self {
            Self::Console => "Console",
            Self::ConteudoEspera => "Conteúdo da espera",
            Self::Relogio => "Relógio",
            Self::SequenciaAvisos => "Sequência de avisos",
        }
    }
}

pub(super) fn tab_avisos(app: &mut CatholicLyricsApp, ui: &mut egui::Ui) {
    egui::CentralPanel::default().show(ui, |ui| {
        ui.add_space(8.0);
        ui.horizontal_wrapped(|ui| {
            ui.heading("Avisos");
            ui.weak("Monte a sequência; durante a projeção, avance manualmente.");
            crate::icons::icon_slot(
                ui,
                crate::icons::Icon::Play,
                14.0,
                ui.visuals().strong_text_color(),
            );
            if ui.button("Apresentar").clicked() {
                app.request_stage_action(crate::app::StageAction::Avisos);
            }
        });
        ui.add_space(8.0);

        let sub_id = ui.make_persistent_id("avisos_subtab");
        let mut subtab = ui
            .ctx()
            .data_mut(|d| d.get_temp::<AvisosSubTab>(sub_id))
            .unwrap_or_default();
        ui.horizontal_wrapped(|ui| {
            for candidate in [
                AvisosSubTab::Console,
                AvisosSubTab::ConteudoEspera,
                AvisosSubTab::Relogio,
                AvisosSubTab::SequenciaAvisos,
            ] {
                if ui
                    .selectable_label(subtab == candidate, candidate.label())
                    .clicked()
                {
                    subtab = candidate;
                }
            }
        });
        ui.ctx().data_mut(|d| d.insert_temp(sub_id, subtab));
        ui.add_space(8.0);

        egui::ScrollArea::vertical()
            .id_salt("avisos_tab_scroll")
            .auto_shrink([false, false])
            .show(ui, |ui| {
        let mut changed = false;
        if subtab == AvisosSubTab::Console {
        // Console de exibição (palco em janela separada).
        if app.mode == crate::app::Mode::Avisos {
            let total = app.avisos.items.len();
            let current = app.avisos_player.index();
            let title = app
                .avisos
                .items
                .get(current)
                .map(|item| item.titulo.clone())
                .unwrap_or_default();
            ui.group(|ui| {
                ui.label(RichText::new("Console").strong());
                ui.label(format!("Aviso {} de {total}", current + 1));
                if !title.is_empty() {
                    ui.label(title);
                }
                ui.add_space(6.0);
                let avail = ui.available_width();
                let preview_w = ((avail - 8.0) / 2.0).clamp(160.0, 480.0);
                let left_pad = ((avail - (preview_w * 2.0 + 8.0)) / 2.0).max(0.0);
                let current_item = app.avisos.items.get(current);
                let next_item = app.avisos.items.get(current + 1);
                ui.horizontal(|ui| {
                    ui.add_space(left_pad);
                    crate::avisos::avisos_preview(ui, "Atual", current_item, preview_w);
                    crate::avisos::avisos_preview(ui, "Próximo", next_item, preview_w);
                });
                ui.add_space(6.0);
                ui.horizontal(|ui| {
                    if ui
                        .add_enabled(current > 0, egui::Button::new("Anterior"))
                        .clicked()
                    {
                        app.avisos_player.previous();
                    }
                    if ui
                        .add_enabled(current + 1 < total, egui::Button::new("Próximo"))
                        .clicked()
                    {
                        app.avisos_player.advance();
                    }
                    if ui.button("Encerrar exibição").clicked() {
                        app.exit_avisos();
                    }
                });
            });
            ui.add_space(8.0);
        } else if app.mode == crate::app::Mode::ImagemRelogio {
            let slides = app.avisos.clock_slides();
            let total = slides.len().max(1);
            let index = app.clock_slide_index.min(total - 1);
            ui.group(|ui| {
                ui.label(RichText::new("Console").strong());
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
                let avail = ui.available_width();
                let preview_w = ((avail - 8.0) / 2.0).clamp(160.0, 480.0);
                let left_pad = ((avail - (preview_w * 2.0 + 8.0)) / 2.0).max(0.0);
                let current_slide = slides.get(index);
                let next_slide = slides.get(index + 1);
                ui.horizontal(|ui| {
                    ui.add_space(left_pad);
                    crate::avisos::clock_preview(ui, "Atual", current_slide, preview_w);
                    crate::avisos::clock_preview(ui, "Próximo", next_slide, preview_w);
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
                    changed |= ui
                        .checkbox(
                            &mut app.avisos.clock_auto_advance,
                            format!(
                                "Troca automática a cada {}s",
                                app.avisos.clock_interval_secs.clamp(3, 600)
                            ),
                        )
                        .changed();
                    if ui.button("Encerrar exibição").clicked() {
                        app.exit_avisos();
                    }
                });
            });
            ui.add_space(8.0);
        } else {
            ui.group(|ui| {
                ui.label("Nenhuma projeção ativa no momento.");
                ui.weak("Inicie Avisos ou Espera para controlar por aqui.");
            });
        }

        ui.add_space(8.0);
        ui.group(|ui| {
            ui.label(RichText::new("Apresentação de espera").strong());
            ui.weak("Escolha o que aparece na espera e inicie a projeção.");
            ui.horizontal_wrapped(|ui| {
                changed |= ui.checkbox(&mut app.avisos.clock_show_images, "Imagens").changed();
                changed |= ui.checkbox(&mut app.avisos.clock_show_custom_slide, "Texto (slide personalizado)").changed();
                changed |= ui.checkbox(&mut app.avisos.clock_enabled, "Relógio").changed();
            });
            ui.add_space(4.0);
            let slide_count = app.avisos.clock_slides().len();
            if ui
                .button(RichText::new("Exibir apresentação de espera").strong())
                .on_hover_text(if slide_count == 0 {
                    "Sem conteúdo selecionado: abre a espera em tela branca"
                } else {
                    "Abre a apresentação de espera no monitor de projeção"
                })
                .clicked()
            {
                app.request_stage_action(crate::app::StageAction::Espera);
            }
            ui.weak(format!(
                "{} slide(s) na sequência ({} imagem(ns) + slide personalizado){}.",
                slide_count,
                app.avisos.clock_images.len(),
                if slide_count == 0 { " — sem conteúdo, abre em tela branca" } else { "" }
            ));
        });
        } // Console

        if subtab == AvisosSubTab::ConteudoEspera {
        ui.group(|ui| {
            ui.label(RichText::new("Conteúdo da espera").strong());
            ui.weak(
                "Antes da celebração: exibe imagens e/ou um slide personalizado em sequência. Sem conteúdo, a espera abre em tela branca.",
            );
            ui.add_space(4.0);

            let mut remove_clock: Option<usize> = None;
            ui.horizontal_wrapped(|ui| {
                ui.label("Imagens:");
                if ui
                    .button("+ Adicionar imagens…")
                    .on_hover_text("Selecione uma ou mais imagens para a apresentação de espera")
                    .clicked()
                    && let Some(paths) = rfd::FileDialog::new()
                        .add_filter("Imagens", &["png", "jpg", "jpeg"])
                        .pick_files()
                {
                    for path in paths {
                        app.avisos.clock_images.push(path.display().to_string());
                    }
                    changed = true;
                }
                if !app.avisos.clock_images.is_empty() {
                    ui.weak(format!("{} imagem(ns)", app.avisos.clock_images.len()));
                }
            });
            for (index, path) in app.avisos.clock_images.iter().enumerate() {
                let name = std::path::Path::new(path)
                    .file_name()
                    .and_then(|n| n.to_str())
                    .unwrap_or(path)
                    .to_string();
                let exists = std::path::Path::new(path).is_file();
                ui.horizontal(|ui| {
                    ui.weak(format!("{}.", index + 1));
                    if exists {
                        ui.label(name).on_hover_text(path);
                    } else {
                        ui.colored_label(ERROR_COLOR, format!("{name} (não encontrada)"))
                            .on_hover_text(path);
                    }
                    if ui.small_button("Remover").clicked() {
                        remove_clock = Some(index);
                    }
                });
            }
            if let Some(index) = remove_clock {
                app.avisos.clock_images.remove(index);
                changed = true;
            }

            ui.add_space(4.0);
            ui.label("Slide personalizado (opcional):");
            changed |= ui
                .add(
                    egui::TextEdit::singleline(&mut app.avisos.clock_slide_title)
                        .hint_text("Título (ex.: Missa da Sagrada Família)")
                        .desired_width(f32::INFINITY),
                )
                .changed();
            changed |= ui
                .add(
                    egui::TextEdit::multiline(&mut app.avisos.clock_slide_text)
                        .hint_text("Texto do slide (ex.: A missa começará em instantes)")
                        .desired_rows(2)
                        .desired_width(f32::INFINITY),
                )
                .changed();

            ui.horizontal_wrapped(|ui| {
                ui.checkbox(&mut app.avisos.clock_auto_advance, "Troca automática a cada");
                changed |= ui
                    .add(
                        egui::DragValue::new(&mut app.avisos.clock_interval_secs)
                            .range(3..=600),
                    )
                    .changed();
                ui.label("segundos");
            });

        });
        } // ConteudoEspera

        if subtab == AvisosSubTab::Relogio {
        ui.group(|ui| {
            ui.label(RichText::new("Relógio (opcional)").strong());
            ui.weak("Mostra o horário local sobre a apresentação de espera.");
            ui.add_space(4.0);
            changed |= ui
                .checkbox(&mut app.avisos.clock_enabled, "Exibir relógio")
                .changed();
            if app.avisos.clock_enabled {
                ui.horizontal_wrapped(|ui| {
                    ui.label("Posição do relógio:");
                    let positions = crate::avisos::ClockPosition::ALL;
                    egui::Grid::new("avisos_clock_position_grid")
                        .spacing([2.0, 2.0])
                        .min_col_width(0.0)
                        .show(ui, |ui| {
                            for (i, position) in positions.iter().copied().enumerate() {
                                let selected = app.avisos.clock_position == position;
                                let text = egui::RichText::new(position.icon()).size(16.0);
                                let btn = egui::Button::new(text).min_size(egui::vec2(28.0, 24.0));
                                let btn = if selected {
                                    btn.fill(ui.visuals().selection.bg_fill)
                                } else {
                                    btn
                                };
                                if ui.add(btn).on_hover_text(position.label()).clicked() && !selected {
                                    app.avisos.clock_position = position;
                                    changed = true;
                                }
                                if (i + 1) % 3 == 0 {
                                    ui.end_row();
                                }
                            }
                        });
                    ui.label("Fonte (px):");
                    changed |= ui
                        .add(
                            egui::DragValue::new(&mut app.avisos.clock_font_size)
                                .range(18..=240),
                        )
                        .changed();
                    ui.label("Cor:");
                    changed |= ui
                        .color_edit_button_srgb(&mut app.avisos.clock_color)
                        .changed();
                });
            }
        });

        ui.add_space(8.0);
        } // Relogio

        if subtab == AvisosSubTab::SequenciaAvisos {
        ui.group(|ui| {
            ui.label(RichText::new("Sequência de avisos").strong());
            ui.weak("Monte a lista exibida no modo Avisos. Os caminhos dos arquivos são mantidos como selecionados.");
            ui.add_space(4.0);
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
            });

            ui.add_space(8.0);
            if app.avisos.items.is_empty() {
                ui.centered_and_justified(|ui| {
                    ui.weak("Opcional: adicione textos ou imagens — ou apresente sem itens (tela branca).");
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
                                crate::avisos::AvisoConteudo::Texto(_) => crate::icons::Icon::Type,
                                crate::avisos::AvisoConteudo::Imagem(_) => crate::icons::Icon::Image,
                            };
                            let title = if item.titulo.trim().is_empty() {
                                format!("Item {}", index + 1)
                            } else {
                                item.titulo.clone()
                            };
                            ui.horizontal(|ui| {
                                ui.monospace(format!("{:02}", index + 1));
                                crate::icons::icon_slot(
                                    ui,
                                    icon,
                                    15.0,
                                    ui.visuals().text_color(),
                                );
                                if ui.selectable_label(selected == index, title).clicked() {
                                    app.avisos_selected = Some(index);
                                }
                            });
                        }
                    });
                columns[0].horizontal(|ui| {
                    if crate::icons::icon_button(ui, crate::icons::Icon::ArrowUp, false, "Mover para cima").clicked() && selected > 0 {
                        changed |= app.avisos.move_item(selected, selected - 1);
                        app.avisos_selected = Some(selected - 1);
                    }
                    if crate::icons::icon_button(ui, crate::icons::Icon::ArrowDown, false, "Mover para baixo")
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
                        crate::avisos::AvisoConteudo::Imagem(path) => {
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
                    }
                }
            });
        }
        });
        ui.add_space(8.0);
        ui.weak(format!("Arquivo da lista: {}", app.avisos_path.display()));
        } // SequenciaAvisos

        if changed
            && let Err(error) = app.avisos.save(&app.avisos_path)
        {
            app.toast(error, true);
        }
            });
    });
}

/// Campo para escolher a imagem de fundo do Sorteio/Bingo/apresentação.

pub(super) fn background_image_picker(ui: &mut egui::Ui, label: &str, current: &mut Option<String>) -> bool {
    let mut changed = false;
    ui.horizontal_wrapped(|ui| {
        ui.label(RichText::new(label).strong());
        if let Some(path) = current.clone() {
            ui.add(
                egui::Label::new(egui::RichText::new(
                    Path::new(&path)
                        .file_name()
                        .and_then(|n| n.to_str())
                        .unwrap_or(&path),
                ))
                .truncate(),
            )
            .on_hover_text(&path);
            if ui.button("Trocar imagem…").clicked()
                && let Some(path) = rfd::FileDialog::new()
                    .add_filter("Imagens", &["png", "jpg", "jpeg"])
                    .pick_file()
            {
                *current = Some(path.display().to_string());
                changed = true;
            }
            if ui.button("Remover").clicked() {
                *current = None;
                changed = true;
            }
        } else if ui.button("Selecionar imagem…").clicked()
            && let Some(path) = rfd::FileDialog::new()
                .add_filter("Imagens", &["png", "jpg", "jpeg"])
                .pick_file()
        {
            *current = Some(path.display().to_string());
            changed = true;
        }
    });
    changed
}

/// Aba Sorteio numérico, em duas colunas como no Holyrics: à esquerda a
/// configuração (Início, Fim, Zero (Preencher), Excluir, quantidade) e o
/// botão para iniciar; à direita a lista dos números sorteados.

pub(super) fn tab_sorteio(app: &mut CatholicLyricsApp, ui: &mut egui::Ui) {
    egui::CentralPanel::default().show(ui, |ui| {
        egui::ScrollArea::vertical()
            .id_salt("sorteio_tab_scroll")
            .auto_shrink([false, false])
            .show(ui, |ui| {
                ui.add_space(8.0);
                ui.heading("Sorteio numérico");
                ui.label(
                    "Configure a faixa, os números a excluir e inicie. Os números são sorteados sem repetição.",
                );
                ui.add_space(10.0);

                let mut changed = false;
                let pool_result = app.modulos.sorteio.pool();
                ui.columns(2, |cols| {
                    // ---------------- Esquerda: configuração ----------------
                    cols[0].group(|ui| {
                        ui.label(RichText::new("Parâmetros do sorteio").strong());
                        ui.add_space(4.0);

                        ui.horizontal_wrapped(|ui| {
                            ui.label("Início");
                            changed |= ui
                                .add(egui::DragValue::new(&mut app.modulos.sorteio.minimo).range(0..=u32::MAX).speed(1))
                                .changed();
                            ui.label("-> Fim");
                            changed |= ui
                                .add(egui::DragValue::new(&mut app.modulos.sorteio.maximo).range(0..=u32::MAX).speed(1))
                                .changed();
                            ui.add_space(8.0);
                            changed |= ui
                                .checkbox(&mut app.modulos.sorteio.incluir_zero, "Zero (Preencher)")
                                .on_hover_text("Inclui o número 0 no sorteio")
                                .changed();
                        });

                        ui.add_space(4.0);
                        ui.horizontal_wrapped(|ui| {
                            ui.label("Excluir");
                            changed |= ui
                                .add(
                                    egui::TextEdit::singleline(&mut app.modulos.sorteio.excluir)
                                        .hint_text("8, 15, 40, 70, 20-30")
                                        .desired_width(180.0),
                                )
                                .on_hover_text("Números ou faixas que não devem ser sorteados (ex.: 8, 15, 40, 70, 20-30)")
                                .changed();
                            ui.add_space(8.0);
                            ui.label("Quantidade");
                            changed |= ui
                                .add(egui::DragValue::new(&mut app.modulos.sorteio.quantidade).range(1..=crate::sorteio::MAX_POOL_SIZE).speed(1))
                                .changed();
                        });

                        if app.modulos.sorteio.fonte
                            == crate::sorteio::SorteioFonte::Lista
                        {
                            ui.add_space(4.0);
                            ui.label("Lista personalizada:");
                            changed |= ui
                                .add(
                                    egui::TextEdit::multiline(&mut app.modulos.sorteio.numeros_lista)
                                        .desired_rows(2)
                                        .desired_width(280.0)
                                        .hint_text("Ex.: 1-150, 250-350"),
                                )
                                .changed();
                            if ui.button("Usar faixa Início-Fim").clicked() {
                                app.modulos.sorteio.fonte = crate::sorteio::SorteioFonte::Faixa;
                                changed = true;
                            }
                        }

                        ui.add_space(6.0);
                        match &pool_result {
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
                    });

                    cols[0].add_space(6.0);
                    cols[0].group(|ui| {
                        changed |= background_image_picker(
                            ui,
                            "Imagem de fundo:",
                            &mut app.modulos.sorteio.imagem_fundo,
                        );
                    });

                    cols[0].add_space(10.0);
                    if app.mode == crate::app::Mode::Sorteio {
                        // Os controles do sorteio ficam abaixo da configuração.
                        cols[0].vertical(|ui| {
                            crate::sorteio::show_sorteio_controls(app, ui);
                        });
                    } else {
                        let pool_result = app.modulos.sorteio.pool();
                        let can_start = pool_result.is_ok();
                        if cols[0]
                            .add_enabled(
                                can_start,
                                egui::Button::new(
                                    RichText::new("Iniciar sorteio").strong(),
                                )
                                .min_size(egui::vec2(200.0, 34.0)),
                            )
                            .clicked()
                        {
                            app.request_stage_action(crate::app::StageAction::Sorteio);
                        }
                        if let Err(err) = pool_result {
                            cols[0].colored_label(ERROR_COLOR, err);
                        }
                    }

                    // ---------------- Direita: números sorteados ----------------
                    let drawn: Vec<u32> = app
                        .sorteio_draw
                        .as_ref()
                        .map(|draw| draw.drawn().to_vec())
                        .unwrap_or_default();
                    let total = app.modulos.sorteio.quantidade;
                    cols[1].group(|ui| {
                        crate::sorteio::show_drawn_list(
                            ui,
                            "sorteio_drawn_list",
                            &drawn,
                            total,
                            420.0,
                        );
                    });
                });

                if changed {
                    app.save_modulos();
                }
                ui.add_space(6.0);
                ui.weak(format!(
                    "Configuração salva em {}",
                    app.modulos_path.display()
                ));
            });
    });
}

/// Aba Bingo: à esquerda a configuração (quantidade de bolas, imagem de fundo
/// e controles); à direita o tabuleiro B-I-N-G-O e os números sorteados.

pub(super) fn tab_bingo(app: &mut CatholicLyricsApp, ui: &mut egui::Ui) {
    egui::CentralPanel::default().show(ui, |ui| {
        egui::ScrollArea::vertical()
            .id_salt("bingo_tab_scroll")
            .auto_shrink([false, false])
            .show(ui, |ui| {
                ui.add_space(8.0);
                ui.heading("Bingo");
                ui.label(
                    "Tabuleiro B-I-N-G-O sem repetição. Defina com quantas bolas o sorteio será realizado.",
                );
                ui.add_space(10.0);

                let mut changed = false;
                ui.columns(2, |cols| {
                    // ---------------- Esquerda: configuração e controles ----------------
                    cols[0].group(|ui| {
                        ui.label(RichText::new("Configuração").strong());
                        ui.add_space(4.0);
                        ui.horizontal(|ui| {
                            ui.label("Bolas:");
                            changed |= ui
                                .add(
                                    egui::DragValue::new(&mut app.modulos.bingo.bolas)
                                        .range(
                                            crate::sorteio::BINGO_MIN_BALLS
                                                ..=crate::sorteio::BINGO_MAX_BALLS,
                                        ),
                                )
                                .on_hover_text(
                                    "Quantidade de bolas do sorteio (5 a 90). Padrão: 75 bolas (15 por letra).",
                                )
                                .changed();
                            ui.weak(format!(
                                "de {} a {} · padrão {}",
                                crate::sorteio::BINGO_MIN_BALLS,
                                crate::sorteio::BINGO_MAX_BALLS,
                                crate::sorteio::BINGO_DEFAULT_BALLS
                            ));
                        });
                        ui.add_space(4.0);
                        changed |= background_image_picker(
                            ui,
                            "Imagem de fundo:",
                            &mut app.modulos.bingo.imagem_fundo,
                        );
                    });

                    cols[0].add_space(10.0);
                    if app.mode == crate::app::Mode::Bingo {
                        // Os controles do Bingo ficam abaixo da configuração.
                        cols[0].vertical(|ui| {
                            crate::sorteio::show_bingo_controls(app, ui);
                        });
                    } else {
                        cols[0].horizontal(|ui| {
                            crate::icons::icon_slot(
                                ui,
                                crate::icons::Icon::Play,
                                14.0,
                                ui.visuals().strong_text_color(),
                            );
                            if ui
                                .add(
                                    egui::Button::new(
                                        RichText::new("Iniciar").strong(),
                                    )
                                    .min_size(egui::vec2(120.0, 30.0)),
                                )
                                .on_hover_text(
                                    "Inicia o Bingo com chamadas automáticas pelo sistema",
                                )
                                .clicked()
                            {
                                app.request_stage_action(crate::app::StageAction::BingoAuto);
                            }
                            if ui
                                .button("Iniciar com chamada manual")
                                .on_hover_text(
                                    "Inicia o Bingo informando cada número manualmente",
                                )
                                .clicked()
                            {
                                app.request_stage_action(crate::app::StageAction::BingoManual);
                            }
                        });
                        cols[0].add_space(4.0);
                        cols[0].weak(
                            "A projeção destaca a chamada atual e marca os números já chamados no tabuleiro. Não há cartelas nem apuração de ganhadores.",
                        );
                    }

                    // ---------------- Direita: tabuleiro + sorteados ----------------
                    let bolas = app.modulos.bingo.bolas_efetivas();
                    let drawn: Vec<u32> = app
                        .bingo_draw
                        .as_ref()
                        .map(|draw| draw.drawn().to_vec())
                        .unwrap_or_default();
                    cols[1].group(|ui| {
                        ui.label(RichText::new("Tabuleiro B-I-N-G-O").strong());
                        let w = ui.available_width().max(200.0);
                        let (rect, _) = ui.allocate_exact_size(
                            egui::vec2(w, (w * 0.62).max(120.0)),
                            egui::Sense::hover(),
                        );
                        crate::sorteio::draw_bingo_board(
                            ui,
                            rect,
                            app.bingo_draw.as_ref(),
                            bolas,
                        );
                        ui.add_space(6.0);
                        crate::sorteio::show_drawn_list(
                            ui,
                            "bingo_drawn_list",
                            &drawn,
                            bolas as usize,
                            220.0,
                        );
                    });
                });

                if changed {
                    app.save_modulos();
                }
                ui.add_space(6.0);
                ui.weak(format!(
                    "Configuração salva em {}",
                    app.modulos_path.display()
                ));
            });
    });
}


pub(super) fn tab_configuracoes(app: &mut CatholicLyricsApp, ui: &mut egui::Ui) {
    egui::CentralPanel::default().show(ui, |ui| {
        egui::ScrollArea::vertical()
            .id_salt("configuracoes_scroll")
            .auto_shrink([false, false])
            .show(ui, |ui| {
                ui.add_space(8.0);
                ui.heading("Configurações");
                ui.weak("Gerencie a pasta e os tipos da biblioteca e os backups dos dados do Catholic Lyrics.");
                ui.add_space(12.0);

                ui.group(|ui| {
                    ui.label(RichText::new("Atualizações").strong());
                    ui.weak(
                        "O aplicativo verifica automaticamente, ao abrir, se há versão mais nova no GitHub. A atualização baixa o instalador da release e o silent aplica, reiniciando o aplicativo.",
                    );
                    ui.add_space(4.0);
                    ui.label(format!(
                        "Versão atual: {}",
                        env!("CARGO_PKG_VERSION")
                    ));
                    let checking = app.update_check_rx.is_some();
                    let downloading = app.update_download_rx.is_some();
                    if checking {
                        ui.label("Verificando atualizações…");
                    } else if downloading {
                        ui.label("Baixando atualização…");
                    } else if let Some(info) = &app.available_update {
                        ui.colored_label(
                            ACCENT,
                            format!("Nova versão {} disponível.", info.version),
                        );
                    } else {
                        ui.weak("Nenhuma atualização pendente.");
                    }
                    ui.add_space(4.0);
                    ui.horizontal_wrapped(|ui| {
                        if ui
                            .add_enabled(!checking && !downloading, egui::Button::new("Verificar atualizações"))
                            .clicked()
                        {
                            app.check_for_updates();
                        }
                        if app.available_update.is_some()
                            && ui
                                .add_enabled(!downloading, egui::Button::new("Baixar e atualizar agora"))
                                .clicked()
                        {
                            app.start_update_download();
                        }
                    });
                });
                ui.add_space(18.0);

                ui.group(|ui| {
                    ui.label(RichText::new("Pasta da biblioteca").strong());
                    ui.weak(
                        "Local onde ficam os arquivos da biblioteca (musicas, oracoes, preces, missas, imagens, tipos.json, avisos e configurações). Por padrão: a pasta “biblioteca” ao lado do executável.",
                    );
                    ui.add_space(4.0);
                    ui.horizontal_wrapped(|ui| {
                        ui.label("Pasta atual:");
                        ui.monospace(crate::library::default_library_base_dir().display().to_string());
                    });
                    ui.horizontal_wrapped(|ui| {
                        if ui
                            .button("Selecionar pasta…")
                            .on_hover_text("Escolhe outra pasta para guardar os arquivos da biblioteca")
                            .clicked()
                            && let Some(folder) = rfd::FileDialog::new()
                                .set_title("Escolher pasta da biblioteca")
                                .pick_folder()
                        {
                            match app.apply_library_base_dir(Some(folder)) {
                                Ok(path) => app.toast(
                                    format!("Pasta da biblioteca: {}", path.display()),
                                    false,
                                ),
                                Err(err) => app.toast(err, true),
                            }
                        }
                        if ui
                            .button("Restaurar pasta padrão")
                            .on_hover_text("Volta a usar a pasta biblioteca ao lado do executável")
                            .clicked()
                        {
                            match app.apply_library_base_dir(None) {
                                Ok(path) => app.toast(
                                    format!("Pasta da biblioteca: {}", path.display()),
                                    false,
                                ),
                                Err(err) => app.toast(err, true),
                            }
                        }
                    });
                });
                ui.add_space(18.0);

                ui.group(|ui| {
                    ui.label(RichText::new("Tipos da biblioteca").strong());
                    ui.weak(
                        "Além de Músicas, Orações e Preces, adicione novos tipos para classificar itens da biblioteca (aparecem na aba Bibliotecas, no cadastro do item e nos filtros das Montagens).",
                    );
                    ui.add_space(6.0);

                    let mut remove_index: Option<usize> = None;
                    for (index, kind) in app.library_kinds.clone().iter().enumerate() {
                        let count = app
                            .library
                            .items
                            .iter()
                            .filter(|item| &item.kind == kind)
                            .count();
                        ui.horizontal_wrapped(|ui| {
                            let is_default = [
                                LibraryKind::MUSICA,
                                LibraryKind::ORACAO,
                                LibraryKind::PRECE,
                            ]
                            .contains(&kind.label());
                            let name = RichText::new(kind.label()).strong();
                            ui.label(if is_default { name } else { name.color(ACCENT) });
                            ui.weak(format!(
                                "· {count} item(ns) · pasta biblioteca/{}",
                                kind.folder_name()
                            ));
                            if app.library_kinds.len() > 1
                                && ui
                                    .small_button("Remover")
                                    .on_hover_text(
                                        "Remove este tipo da lista (os itens já cadastrados continuam com o tipo gravado no arquivo)",
                                    )
                                    .clicked()
                            {
                                remove_index = Some(index);
                            }
                        });
                    }
                    if let Some(index) = remove_index {
                        match app.remove_library_kind(index) {
                            Ok(()) => app.toast("Tipo removido da biblioteca.", false),
                            Err(err) => app.library_kind_error = Some(err),
                        }
                    }

                    ui.add_space(8.0);
                    ui.horizontal(|ui| {
                        let response = ui.add(
                            egui::TextEdit::singleline(&mut app.new_library_kind_input)
                                .hint_text("Ex.: Aviso, Leitura, Meditação…")
                                .desired_width(260.0),
                        );
                        let enter = response.lost_focus()
                            && ui.input(|input| input.key_pressed(egui::Key::Enter));
                        if ui.button("Adicionar tipo").clicked() || enter {
                            let name = app.new_library_kind_input.clone();
                            match app.add_library_kind(&name) {
                                Ok(_) => {
                                    app.new_library_kind_input.clear();
                                    app.toast(
                                        format!("Tipo “{}” adicionado à biblioteca.", name.trim()),
                                        false,
                                    );
                                }
                                Err(err) => app.library_kind_error = Some(err),
                            }
                        }
                    });
                    if let Some(error) = &app.library_kind_error {
                        ui.colored_label(ERROR_COLOR, error);
                    }
                    ui.add_space(4.0);
                    if ui
                        .button("Restaurar tipos padrão")
                        .on_hover_text(
                            "Volta a Músicas, Orações e Preces (tipos ainda usados por itens carregados são preservados)",
                        )
                        .clicked()
                    {
                        match app.restore_default_library_kinds() {
                            Ok(()) => app.toast("Tipos padrão restaurados.", false),
                            Err(err) => app.library_kind_error = Some(err),
                        }
                    }
                    ui.add_space(4.0);
                    ui.weak(format!(
                        "Tipos salvos em {}",
                        app.library_kinds_path.display()
                    ));
                });
                ui.add_space(18.0);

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
                    ui.horizontal_wrapped(|ui| {
                        if ui
                            .button("Criar backup (.zip)")
                            .on_hover_text("Gera um arquivo ZIP com os dados do projeto")
                            .clicked()
                        {
                            app.backup_project_files();
                        }
                        if ui
                            .button("Restaurar backup (.zip)")
                            .on_hover_text("Restaura biblioteca, missas, histórico e configurações de um backup")
                            .clicked()
                        {
                            app.request_backup_restore();
                        }
                    });
                    ui.weak(
                        "Ao restaurar, os arquivos de dados atuais na pasta acima serão sobrescritos.",
                    );
                });
                ui.add_space(18.0);
            });
    });
}

