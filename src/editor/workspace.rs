use egui::{Color32, RichText, StrokeKind, pos2};
use std::path::Path;

use crate::app::{CatholicLyricsApp, EditorTab, LibraryPreviewScope};
use crate::library::LibraryKind;
use crate::model::{
    NO_SECTION_LABEL, SECTION_OPTIONS, Severity, Slide, SlideKind, StructurePreset, ValidationIssue,
};
use crate::render;
use crate::theme::ThemeId;

use super::{ACCENT, ACCENT_DARK, ERROR_COLOR, SUCCESS_COLOR, WARNING_COLOR, MONTAGEM_COMPACT_WIDTH, issue_color, show_issue};

/// Tamanho (caixa) do preview central e das miniaturas da playlist — sempre iguais.
pub(super) const PREVIEW_SLIDE_SIZE: f32 = 300.0;

fn montagem_side_widths(width: f32) -> (f32, f32) {
    // Biblioteca: estreita, só para busca e seleção.
    let left = (width * 0.16).clamp(160.0, 260.0);
    // Playlist: mais espaço para miniaturas maiores.
    let right = (width * 0.38).clamp(340.0, 620.0);
    (left, right)
}

/// Alturas dos painéis empilhados (biblioteca no topo, playlist embaixo)
/// em telas estreitas, garantindo ao menos ~120px para a prévia central.
fn montagem_stacked_heights(height: f32) -> (f32, f32) {
    let mut top = (height * 0.38).clamp(140.0, 420.0);
    let mut bottom = (height * 0.34).clamp(130.0, 380.0);
    let max_side = (height - 120.0).max(270.0);
    if top + bottom > max_side {
        let scale = max_side / (top + bottom);
        top *= scale;
        bottom *= scale;
    }
    (top, bottom)
}

/// Aba Montagem em três colunas (como no Holyrics):
/// esquerda = busca/filtros da biblioteca, meio = prévia do conteúdo,
/// direita = playlist da apresentação. Em telas estreitas, esquerda e
/// direita empilham (topo/baixo) em vez de espremer o meio.
pub(super) fn tab_montagem(app: &mut CatholicLyricsApp, ui: &mut egui::Ui) {
    let width = ui.available_width().max(0.0);
    let height = ui.available_height().max(0.0);
    if width < MONTAGEM_COMPACT_WIDTH {
        let (top_h, bottom_h) = montagem_stacked_heights(height);
        egui::Panel::top("montagem_library")
            .resizable(true)
            .default_size(top_h)
            .min_size(120.0)
            .show(ui, |ui| {
                montagem_library_body(app, ui);
            });
        egui::Panel::bottom("editor_slides")
            .resizable(true)
            .default_size(bottom_h)
            .min_size(110.0)
            .show(ui, |ui| {
                slide_list_body(app, ui);
            });
    } else {
        let (left_w, right_w) = montagem_side_widths(width);
        // Esquerda: pesquisa de músicas/orações/preces (por padrão, todas).
        egui::Panel::left("montagem_library")
            .resizable(true)
            .default_size(left_w)
            .min_size(220.0)
            .max_size(520.0)
            .show(ui, |ui| {
                montagem_library_body(app, ui);
            });
        // Direita: playlist da apresentação (slides na ordem de projeção).
        egui::Panel::right("editor_slides")
            .resizable(true)
            .default_size(right_w)
            .min_size(340.0)
            .max_size(640.0)
            .show(ui, |ui| {
                slide_list_body(app, ui);
            });
    }
    // Meio: prévia do conteúdo do item selecionado + edição do slide da playlist.
    egui::CentralPanel::default().show(ui, |ui| {
        montagem_preview_body(app, ui);
    });
    library_export_window(app, ui.ctx());
}

/// Aba Missas da coluna esquerda da Montagem: arquivos JSON de missas salvos
/// em `biblioteca/missas/`, filtrados dinamicamente pelo
/// mesmo campo de pesquisa. Clicar abre a missa na Montagem.
fn montagem_missas_list(app: &mut CatholicLyricsApp, ui: &mut egui::Ui) {
    let query_norm = crate::model::normalize_text(&app.library_query);
    let files = app.missa_files();
    let shown: Vec<std::path::PathBuf> = files
        .iter()
        .filter(|path| {
            if query_norm.is_empty() {
                return true;
            }
            let name = path
                .file_stem()
                .and_then(|n| n.to_str())
                .unwrap_or("arquivo");
            crate::model::normalize_text(name).contains(&query_norm)
        })
        .cloned()
        .collect();

    ui.weak(format!(
        "{} missa(s) · clique para abrir na Montagem",
        shown.len()
    ));
    ui.separator();

    if files.is_empty() {
        ui.weak("Nenhuma missa salva ainda. Use “Salvar como missas…” na barra superior.");
        return;
    }
    if shown.is_empty() {
        ui.weak("Nenhuma missa corresponde à busca.");
    }

    let mut open_requested: Option<std::path::PathBuf> = None;
    let list_height = (ui.available_height() - 56.0).clamp(120.0, 900.0);
    egui::ScrollArea::vertical()
        .id_salt("montagem_missas_list")
        .max_height(list_height)
        .auto_shrink([false, false])
        .show(ui, |ui| {
            for path in &shown {
                let name = path
                    .file_stem()
                    .and_then(|n| n.to_str())
                    .unwrap_or("arquivo")
                    .to_string();
                if ui
                    .selectable_label(false, &name)
                    .on_hover_text(path.display().to_string())
                    .clicked()
                {
                    open_requested = Some(path.clone());
                }
            }
        });
    if let Some(path) = open_requested {
        app.request_open_path(path);
    }

    ui.separator();
    if ui.small_button("Limpar busca").clicked() {
        app.library_query.clear();
    }
}

/// Coluna esquerda da Montagem: abas Biblioteca/Missas com campo de pesquisa.
/// Por padrão (sem busca) a Biblioteca mostra todas as músicas, orações e
/// preces; ao digitar, os resultados são filtrados na hora — os demais itens
/// somem da lista já no quadro atual (filtro dinâmico, sem precisar de Enter).
fn montagem_library_body(app: &mut CatholicLyricsApp, ui: &mut egui::Ui) {
    ui.add_space(6.0);
    let tab_id = egui::Id::unique("montagem_left_missas_tab");
    let mut show_missas = ui.data_mut(|d| d.get_temp::<bool>(tab_id).unwrap_or(false));
    ui.horizontal(|ui| {
        if ui
            .selectable_label(!show_missas, RichText::new("Biblioteca").strong())
            .clicked()
        {
            show_missas = false;
        }
        if ui
            .selectable_label(show_missas, RichText::new("Missas").strong())
            .clicked()
        {
            show_missas = true;
        }
    });
    ui.data_mut(|d| d.insert_temp(tab_id, show_missas));

    let search = ui.add(
        egui::TextEdit::singleline(&mut app.library_query)
            .hint_text(if show_missas {
                "Pesquisar missa…"
            } else {
                "Pesquisar… (música, oração ou prece)"
            })
            .desired_width(f32::INFINITY),
    );

    if show_missas {
        montagem_missas_list(app, ui);
        return;
    }

    ui.weak("Músicas, orações e preces — clique para ver a prévia no meio.");

    ui.horizontal_wrapped(|ui| {
        for group in crate::library::LibraryGroup::ALL {
            if ui
                .selectable_label(app.library_group == group, group.label())
                .clicked()
            {
                app.library_group = group;
                app.library_selected_block = None;
            }
        }
    });

    let results = app.library_search_results();
    if !results.is_empty() && !results.contains(&app.library_selected) {
        app.library_selected = results[0];
    }
    ui.weak(format!(
        "{} item(ns) · {} na biblioteca",
        results.len(),
        app.library.items.len()
    ));
    ui.separator();

    if app.library.items.is_empty() {
        ui.weak(
            "Nenhuma música, oração ou prece cadastrada. Use a aba Bibliotecas para adicionar.",
        );
        return;
    }
    if results.is_empty() {
        ui.weak("Nenhum item corresponde à busca.");
    }

    // Setas ↑/↓ e Enter enquanto digita: destacam o item e Enter insere.
    let mut insert_on_enter = false;
    if search.has_focus() {
        let down = ui.input_mut(|i| i.consume_key(egui::Modifiers::NONE, egui::Key::ArrowDown));
        let up = ui.input_mut(|i| i.consume_key(egui::Modifiers::NONE, egui::Key::ArrowUp));
        if (down || up)
            && let Some(pos) = results.iter().position(|idx| *idx == app.library_selected)
        {
            let new_pos = if down {
                (pos + 1).min(results.len().saturating_sub(1))
            } else {
                pos.saturating_sub(1)
            };
            app.library_selected = results[new_pos];
            app.library_selected_block = None;
        }
        if ui.input(|i| i.key_pressed(egui::Key::Enter)) {
            insert_on_enter = true;
        }
    }

    let mut clicked: Option<usize> = None;
    let mut double_clicked_item: Option<usize> = None;
    let list_height = (ui.available_height() - 64.0).clamp(140.0, 900.0);
    egui::ScrollArea::vertical()
        .id_salt("montagem_library_list")
        .max_height(list_height)
        .auto_shrink([false, false])
        .show(ui, |ui| {
            for &idx in &results {
                let Some(item) = app.library.items.get(idx) else {
                    continue;
                };
                let raw_title = item.title.trim();
                let title = if raw_title.is_empty() {
                    "(sem título)".to_string()
                } else {
                    // Somente o título: oculta sufixo de URL (ex.: "(https://...)") na lista.
                    let mut t = raw_title.to_string();
                    if let Some(pos) = t.rfind(" (http") {
                        t.truncate(pos);
                    }
                    t.trim().to_string()
                };
                let uses = crate::usage::count_for_item(&app.usage_events, &item.title);
                let uses_suffix = if uses > 0 {
                    format!(" · {uses}x")
                } else {
                    String::new()
                };
                let label = format!("{}{}", title, uses_suffix);
                let favorite = item.favorite;
                let selected = idx == app.library_selected;
                ui.horizontal(|ui| {
                    if crate::icons::icon_button(
                        ui,
                        crate::icons::Icon::Star,
                        favorite,
                        if favorite {
                            "Remover dos favoritos"
                        } else {
                            "Marcar como favorito"
                        },
                    )
                    .clicked()
                    {
                        app.library_toggle_favorite(idx);
                    }
                    let response = ui
                        .add(egui::Button::selectable(selected, label).truncate())
                        .on_hover_text(
                            "Clique para pré-visualizar · duplo clique insere a música completa no fim da playlist",
                        );
                    if response.double_clicked() {
                        double_clicked_item = Some(idx);
                    } else if response.clicked() {
                        clicked = Some(idx);
                    }
                });
            }
        });

    if let Some(idx) = clicked.or(double_clicked_item) {
        app.library_selected = idx;
        app.library_selected_block = None;
        app.insert_plan = None;
    }
    if let Some(idx) = double_clicked_item {
        app.insert_library_item_into_presentation(idx);
    } else if insert_on_enter && !results.is_empty() {
        app.insert_library_item_into_presentation(app.library_selected);
    }

    ui.separator();
    ui.horizontal_wrapped(|ui| {
        if ui.small_button("Limpar busca").clicked() {
            app.library_query.clear();
        }
        ui.weak("Enter ou duplo clique insere a música completa no fim da playlist.");
    });
}

/// Coluna central da Montagem: prévia do conteúdo do item selecionado da
/// biblioteca (blocos como no Holyrics), com inserir/ajustar blocos; abaixo,
/// o editor do slide selecionado na playlist.
/// Slides de prévia do item com cache (índice + hash do conteúdo): evita
/// reconstruir todos os blocos a cada frame (causa de travamento com itens longos).
fn cached_preview_slides(app: &mut CatholicLyricsApp, idx: usize) -> Vec<Slide> {
    use std::hash::{Hash, Hasher};
    let hash = {
        let item = &app.library.items[idx];
        let mut hasher = std::collections::hash_map::DefaultHasher::new();
        item.title.hash(&mut hasher);
        item.content.hash(&mut hasher);
        item.suggested_section.hash(&mut hasher);
        hasher.finish()
    };
    if let Some((cached_idx, cached_hash, slides)) = &app.preview_cache {
        if *cached_idx == idx && *cached_hash == hash {
            return slides.clone();
        }
    }
    let slides = build_item_preview_slides(&app.library.items[idx]);
    app.preview_cache = Some((idx, hash, slides.clone()));
    slides
}

fn montagem_preview_body(app: &mut CatholicLyricsApp, ui: &mut egui::Ui) {
    egui::ScrollArea::vertical()
        .id_salt("montagem_preview_scroll")
        .auto_shrink([false, false])
        .show(ui, |ui| {
            ui.add_space(6.0);

            if app.library.items.is_empty() {
                ui.heading("Prévia do conteúdo");
                ui.weak("Selecione um item da biblioteca (à esquerda) para ver a prévia aqui.");
            } else {
                let idx = app
                    .library_selected
                    .min(app.library.items.len().saturating_sub(1));
                app.library_selected = idx;

                let title = app.library.items[idx].title.trim().to_string();
                let kind = app.library.items[idx].kind.clone();
                ui.horizontal_wrapped(|ui| {
                    ui.heading(if title.is_empty() { "(sem título)" } else { &title });
                    ui.weak(format!("· {} · clique num bloco para destacar", kind.label()));
                });

                // Seção sugerida do item.
                let mut changed_section = false;
                {
                    let item = &mut app.library.items[idx];
                    ui.horizontal(|ui| {
                        ui.label("Seção sugerida:");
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
                            changed_section = true;
                        }
                    });
                }
                if changed_section {
                    app.library_dirty = true;
                }

                // Inserir tudo / ajustar blocos.
                let mut insert_all = false;
                let mut toggle_adjust = false;
                ui.horizontal_wrapped(|ui| {
                    if ui
                        .button("Inserir na playlist")
                        .on_hover_text("Insere todos os blocos do item na apresentação")
                        .clicked()
                    {
                        insert_all = true;
                    }
                    if ui
                        .button("Ajustar blocos")
                        .on_hover_text("Reordena, duplica ou oculta blocos antes de inserir, sem alterar o original")
                        .clicked()
                    {
                        toggle_adjust = true;
                    }
                    let planned = app
                        .insert_plan
                        .as_ref()
                        .filter(|plan| plan.item_id == app.library.items[idx].id)
                        .map(|plan| plan.visible_blocks().len())
                        .unwrap_or_else(|| {
                            crate::library::split_content_blocks(&app.library.items[idx].content)
                                .len()
                        });
                    ui.weak(format!("{planned} bloco(s)/slide(s) ao inserir"));
                });
                if toggle_adjust {
                    app.insert_blocks_open = !app.insert_blocks_open;
                    if app.insert_blocks_open {
                        app.insert_plan = Some(crate::library::InsertBlockPlan::for_item(
                            &app.library.items[idx],
                        ));
                    }
                }

                let mut insert_one: Option<String> = None;
                // Prévia: um slide por bloco, já no formato de apresentação (16:9).
                let preview_slides = cached_preview_slides(app, idx);
                let raw_blocks = crate::library::split_content_blocks(&app.library.items[idx].content);
                let total = preview_slides.len();
                let mut loaded_images = 0usize;
                const PER_FRAME: usize = 8;
                for (i, slide) in preview_slides.iter().enumerate() {
                    let is_image = !slide.image_path.trim().is_empty();
                    let cached = is_image
                        && render::slide_image_cached(ui.ctx(), &slide.image_path, 640);
                    let selected_block = app.library_selected_block == Some(i);
                    let mut block_clicked = false;
                    egui::Frame::group(ui.style())
                        .stroke(egui::Stroke::new(
                            if selected_block { 2.0 } else { 1.0 },
                            if selected_block {
                                ACCENT
                            } else {
                                ui.visuals().widgets.noninteractive.bg_stroke.color
                            },
                        ))
                        .show(ui, |ui| {
                            ui.set_min_width(ui.available_width());
                            let avail = ui.available_width().max(120.0);
                            let w = avail.clamp(120.0, PREVIEW_SLIDE_SIZE);
                            let h = PREVIEW_SLIDE_SIZE.min(w.max(120.0));
                            let x_off = ((avail - w) * 0.5).max(0.0);
                            // Recorte: blocos fora da área visível (com margem) viram
                            // placeholders da mesma altura — sem layout/desenho por frame.
                            let clip = ui.clip_rect();
                            let cursor_top = ui.cursor().top();
                            let far = cursor_top > clip.bottom() + 400.0
                                || cursor_top + h < clip.top() - 400.0;
                            if far {
                                let (_rect, response) = ui.allocate_exact_size(
                                    egui::vec2(avail, h),
                                    egui::Sense::click(),
                                );
                                block_clicked = response.clicked();
                                ui.allocate_exact_size(egui::vec2(avail, 24.0), egui::Sense::hover());
                            } else if is_image {
                                if cached || loaded_images < PER_FRAME {
                                    loaded_images += 1;
                                    let (rect, response) = ui.allocate_exact_size(
                                        egui::vec2(avail, h),
                                        egui::Sense::click(),
                                    );
                                    let draw_rect = egui::Rect::from_min_size(
                                        egui::pos2(rect.left() + x_off, rect.top()),
                                        egui::vec2(w, h),
                                    );
                                    render::preview_in_rect_sized(
                                        ui,
                                        &app.presentation,
                                        slide,
                                        None,
                                        i + 1,
                                        total,
                                        draw_rect,
                                        640,
                                    );
                                    block_clicked = response.clicked();
                                } else {
                                    ui.weak("Carregando imagem...");
                                }
                            } else {
                                // Blocos exibidos em tamanho reduzido.
                                let (rect, response) = ui.allocate_exact_size(
                                    egui::vec2(avail, h),
                                    egui::Sense::click(),
                                );
                                let draw_rect = egui::Rect::from_min_size(
                                    egui::pos2(rect.left() + x_off, rect.top()),
                                    egui::vec2(w, h),
                                );
                                render::preview_in_rect_sized(
                                    ui,
                                    &app.presentation,
                                    slide,
                                    None,
                                    i + 1,
                                    total,
                                    draw_rect,
                                    640,
                                );
                                block_clicked = response.clicked();
                            }
                            // Inserir só este bloco é explícito (nunca por duplo clique).
                            if !far && !raw_blocks.get(i).is_none_or(|b| b.trim().is_empty())
                                && ui
                                    .small_button("Inserir só este bloco no fim da playlist")
                                    .on_hover_text(
                                        "Insere apenas este bloco como um slide no fim da playlist",
                                    )
                                    .clicked()
                                && let Some(block) = raw_blocks.get(i).cloned()
                            {
                                insert_one = Some(block);
                            }
                        });
                    if block_clicked {
                        app.library_selected_block = Some(i);
                    }
                    ui.add_space(4.0);
                }

                if let Some(block) = insert_one {
                    app.insert_library_item_into_presentation_with_blocks(idx, vec![block]);
                } else if insert_all {
                    let plan_blocks = (if app.insert_blocks_open {
                        app.insert_plan.as_ref()
                    } else {
                        None
                    })
                    .filter(|plan| plan.item_id == app.library.items[idx].id)
                    .map(|plan| plan.visible_blocks());
                    if let Some(blocks) = plan_blocks {
                        app.insert_library_item_into_presentation_with_blocks(idx, blocks);
                        app.insert_plan = None;
                        app.insert_blocks_open = false;
                    } else {
                        app.insert_library_item_into_presentation(idx);
                    }
                } else if app.insert_blocks_open && insert_blocks_panel(app, ui, idx) {
                    if let Some(plan) = app.insert_plan.as_ref() {
                        let blocks = plan.visible_blocks();
                        app.insert_library_item_into_presentation_with_blocks(idx, blocks);
                    }
                    app.insert_plan = None;
                    app.insert_blocks_open = false;
                }
            }

            ui.add_space(10.0);
            ui.separator();
            ui.weak(
                "Dica: F5 entra no modo apresentador; edições ao vivo só aparecem após “Atualizar slide ativo”.",
            );
        });
}


pub(super) fn tab_biblioteca(app: &mut CatholicLyricsApp, ui: &mut egui::Ui) {
    let width = ui.available_width().max(0.0);
    let height = ui.available_height().max(0.0);
    let edit_body = |ui: &mut egui::Ui| {
        egui::ScrollArea::vertical()
            .id_salt("library_edit_scroll")
            .auto_shrink([false, false])
            .show(ui, |ui| {
                library_edit_body(app, ui);
            });
    };
    if width < MONTAGEM_COMPACT_WIDTH {
        let top_h = (height * 0.42).clamp(160.0, 460.0);
        egui::Panel::top("library_edit")
            .resizable(true)
            .default_size(top_h.min((height - 140.0).max(160.0)))
            .min_size(140.0)
            .show(ui, edit_body);
    } else {
        // Esquerda: seleção do item, campos e o texto da letra em destaque.
        egui::Panel::left("library_edit")
            .resizable(true)
            .default_size((width * 0.30).clamp(300.0, 460.0))
            .min_size(260.0)
            .max_size(560.0)
            .show(ui, edit_body);
    }
    // Direita (ou abaixo, em telas estreitas): toolbar + grade de previews.
    egui::CentralPanel::default().show(ui, |ui| {
        library_preview_body(app, ui);
    });
    lyrics_import_window(app, ui.ctx());
}

/// Coluna esquerda da Biblioteca: toolbar, seleção do item, campos e a letra em destaque.
fn library_edit_body(app: &mut CatholicLyricsApp, ui: &mut egui::Ui) {
    ui.add_space(6.0);
    ui.horizontal_wrapped(|ui| {
        if ui
            .button("Novo")
            .on_hover_text("Adiciona um item vazio na categoria selecionada.")
            .clicked()
        {
            let kind = app.library_kind.clone();
            app.library_add_item(kind);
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
            (Some(path), true) => format!(
                "{} • não salvo",
                path.file_name().unwrap_or_default().to_string_lossy()
            ),
            (Some(path), false) => path
                .file_name()
                .unwrap_or_default()
                .to_string_lossy()
                .to_string(),
            (None, true) => "sem arquivo • não salvo".to_string(),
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

    // Seleção do item: busca + filtros + lista compacta.
    ui.add(
        egui::TextEdit::singleline(&mut app.library_query)
            .hint_text("Buscar por título ou trecho…")
            .desired_width(f32::INFINITY),
    );
    ui.horizontal_wrapped(|ui| {
        for kind in app.library_kinds.clone() {
            let selected = app.library_kind == kind;
            if ui.selectable_label(selected, kind.label()).clicked() {
                app.library_kind = kind;
                app.ensure_library_selection_for_kind();
                app.library_selected_block = None;
            }
        }
    });
    ui.horizontal_wrapped(|ui| {
        for group in crate::library::LibraryGroup::ALL {
            if ui
                .selectable_label(app.library_group == group, group.label())
                .on_hover_text(if group == crate::library::LibraryGroup::Favorites {
                    "Mostra apenas os itens marcados como favoritos"
                } else {
                    "Filtra por momento litúrgico (tags, seção sugerida ou título)"
                })
                .clicked()
            {
                app.library_group = group;
                app.ensure_library_selection_for_kind();
                app.library_selected_block = None;
            }
        }
    });
    app.ensure_library_selection_for_kind();
    let results = app.library_search_results_for_kind(&app.library_kind);
    let mut clicked: Option<usize> = None;
    let mut remove_idx: Option<usize> = None;
    egui::ScrollArea::vertical()
        .id_salt("library_list")
        .max_height(140.0)
        .auto_shrink([false, false])
        .show(ui, |ui| {
            for &idx in &results {
                let Some(item) = app.library.items.get(idx) else {
                    continue;
                };
                let title = if item.title.trim().is_empty() {
                    "(sem título)".to_string()
                } else {
                    item.title.trim().to_string()
                };
                let uses = crate::usage::count_for_item(&app.usage_events, &item.title);
                let label = if uses > 0 {
                    format!("{} · {} · {} uso(s)", item.kind.label(), title, uses)
                } else {
                    format!("{} · {}", item.kind.label(), title)
                };
                let favorite = item.favorite;
                let selected = idx == app.library_selected;
                ui.horizontal(|ui| {
                    if crate::icons::icon_button(
                        ui,
                        crate::icons::Icon::Star,
                        favorite,
                        if favorite {
                            "Remover dos favoritos"
                        } else {
                            "Marcar como favorito"
                        },
                    )
                    .clicked()
                    {
                        app.library_toggle_favorite(idx);
                    }
                    if ui
                        .add(egui::Button::selectable(selected, label).truncate())
                        .clicked()
                    {
                        clicked = Some(idx);
                    }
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
    if let Some(idx) = clicked {
        app.library_selected = idx;
        app.library_selected_block = None;
    }
    if let Some(idx) = remove_idx {
        app.library_selected = idx;
        app.library_remove_item();
    }
    ui.weak(format!("{} resultado(s)", results.len()));
    ui.separator();

    // Campos do item selecionado.
    let current_idx = if results.contains(&app.library_selected) {
        Some(app.library_selected)
    } else {
        results.first().copied()
    };
    if let Some(idx) = current_idx {
        app.library_selected = idx;
    }

    if app.library.items.is_empty() {
        ui.weak("Nenhum item. Use “Novo” para cadastrar.");
        return;
    }
    let Some(idx) = current_idx else {
        ui.weak("Nenhum item nesta categoria. Use “Novo”.");
        return;
    };

    let mut changed = false;
    let mut fetch_clicked = false;
    {
        let item = &mut app.library.items[idx];
        ui.label("Título");
        if ui
            .add(
                egui::TextEdit::singleline(&mut item.title)
                    .hint_text("Ex.: Glória a Deus nas alturas")
                    .desired_width(f32::INFINITY),
            )
            .changed()
        {
            changed = true;
        }

        ui.horizontal_wrapped(|ui| {
            ui.label("Tipo:");
            for k in app.library_kinds.clone() {
                if ui
                    .selectable_value(&mut item.kind, k.clone(), k.label())
                    .changed()
                {
                    changed = true;
                }
            }
        });

        ui.label("Fonte / artista (opcional)");
        if ui
            .add(
                egui::TextEdit::singleline(&mut item.source)
                    .hint_text("Ex.: Com. da Vila da Penha — ou link do Vagalume")
                    .desired_width(f32::INFINITY),
            )
            .changed()
        {
            changed = true;
        }
        {
            let has_url = crate::library::extract_url(&item.source).is_some();
            ui.horizontal(|ui| {
                if app.lyrics_fetching {
                    ui.spinner();
                    ui.weak("Buscando letra no link…");
                } else {
                    if has_url {
                        crate::icons::icon_slot(
                            ui,
                            crate::icons::Icon::Search,
                            16.0,
                            ui.visuals().text_color(),
                        );
                    }
                    if ui
                        .add_enabled(
                            has_url,
                            egui::Button::new("Buscar letra pelo link (somente Vagalume)"),
                        )
                        .on_hover_text(
                            "Baixa título, artista e letra da URL em Fonte/artista — funciona apenas com links do Vagalume — e pede confirmação antes de aplicar",
                        )
                        .clicked()
                    {
                        fetch_clicked = true;
                    }
                }
            });
        }

        ui.label("Tags (opcional, separadas por vírgula)");
        if ui
            .add(egui::TextEdit::singleline(&mut item.tags).desired_width(f32::INFINITY))
            .changed()
        {
            changed = true;
        }

        ui.horizontal(|ui| {
            ui.label("Seção sugerida:");
            let mut section = item.suggested_section.clone();
            egui::ComboBox::from_id_salt("library_suggested_section")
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
            if ui
                .checkbox(&mut item.favorite, "Favorito")
                .on_hover_text("Aparece no filtro Favoritos")
                .changed()
            {
                changed = true;
            }
        });
    }

    if fetch_clicked {
        app.start_lyrics_fetch_for_item(idx);
    }

    ui.separator();
    let blocks = crate::library::split_content_blocks(&app.library.items[idx].content);
    let image_blocks: Vec<&str> = blocks
        .iter()
        .filter_map(|block| crate::library::image_block_path(block))
        .collect();
    let all_images = !blocks.is_empty() && image_blocks.len() == blocks.len();
    if all_images {
        ui.horizontal_wrapped(|ui| {
            ui.label(RichText::new("Slides em imagem").strong());
            ui.weak(format!(
                "{} imagem(ns) copiada(s) para a pasta da biblioteca",
                image_blocks.len()
            ));
        });
        for (i, relative) in image_blocks.iter().enumerate() {
            let file_name = relative.rsplit(['/', '\\']).next().unwrap_or(relative);
            let exists = crate::library::resolve_library_image_path(relative).is_file();
            ui.horizontal(|ui| {
                ui.weak(format!("{}.", i + 1));
                ui.monospace(file_name);
                if !exists {
                    ui.colored_label(ERROR_COLOR, "arquivo não encontrado");
                }
            });
        }
        ui.add_space(4.0);
        ui.weak(format!(
            "Pasta: biblioteca/{}",
            image_blocks
                .first()
                .map(|r| r.rsplit_once('/').map(|(dir, _)| dir).unwrap_or(r))
                .unwrap_or("imagens")
        ));
    } else {
        ui.horizontal_wrapped(|ui| {
            ui.label(RichText::new("Letra / oração").strong());
            ui.weak("blocos separados por linha em branco viram slides");
            if !image_blocks.is_empty() {
                ui.weak(format!("· {} bloco(s) de imagem", image_blocks.len()));
            }
        });
        {
            let item = &mut app.library.items[idx];
            // O texto da letra é o elemento central da tela: ocupa o restante do painel.
            let rows = ((ui.available_height() / ui.text_style_height(&egui::TextStyle::Body))
                .floor() as usize)
                .clamp(8, 28);
            if ui
                .add(
                    egui::TextEdit::multiline(&mut item.content)
                        .hint_text("Cole aqui a letra da música, a oração ou as preces…")
                        .desired_width(f32::INFINITY)
                        .desired_rows(rows),
                )
                .changed()
            {
                changed = true;
            }
        }
    }

    if changed {
        app.library_dirty = true;
        app.library_selected_block = None;
    }
}

/// Coluna direita da Biblioteca: toolbar de exibição + grade de previews dos blocos.
fn library_preview_body(app: &mut CatholicLyricsApp, ui: &mut egui::Ui) {
    let results = app.library_search_results_for_kind(&app.library_kind);
    let current_idx = if results.contains(&app.library_selected) {
        Some(app.library_selected)
    } else {
        results.first().copied()
    };
    if let Some(idx) = current_idx {
        app.library_selected = idx;
    }

    // Toolbar de exibição (tema + escopo da pré-visualização).
    ui.horizontal_wrapped(|ui| {
        ui.label("Tema:");
        let current_theme = app.presentation.theme;
        egui::ComboBox::from_id_salt("library_theme")
            .selected_text(current_theme.label())
            .width(150.0)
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
        ui.separator();
        ui.label("Visualização:");
        ui.selectable_value(
            &mut app.library_preview_scope,
            LibraryPreviewScope::All,
            "Todos os slides",
        );
        ui.selectable_value(
            &mut app.library_preview_scope,
            LibraryPreviewScope::Current,
            "Slide atual",
        );
        ui.separator();
        if ui
            .button("Apresentação imediata")
            .on_hover_text(
                "Projeta o item selecionado agora, como emergência, sem alterar a apresentação ativa (ao sair, ela é restaurada)",
            )
            .clicked()
            && let Some(idx) = current_idx
        {
            app.start_immediate_presentation(idx);
        }
    });
    ui.separator();

    if app.library.items.is_empty() {
        ui.weak("Nenhum item. Use “Novo” para cadastrar.");
        return;
    }
    let Some(idx) = current_idx else {
        ui.weak("Nenhum item nesta categoria. Use “Novo”.");
        return;
    };

    // Cabeçalho do item selecionado.
    let (title, kind, source, blocks_len) = {
        let item = &app.library.items[idx];
        (
            item.title.trim().to_string(),
            item.kind.clone(),
            item.source.trim().to_string(),
            crate::library::split_content_blocks(&item.content).len(),
        )
    };
    ui.horizontal(|ui| {
        ui.heading(if title.is_empty() {
            "(sem título)"
        } else {
            &title
        });
        ui.weak(format!("· {} · {blocks_len} bloco(s)", kind.label()));
    });
    if !source.is_empty() {
        ui.weak(format!("Fonte: {source}"));
    }
    ui.add_space(6.0);

    // Grade de previews dos blocos (cada bloco vira um slide).
    let preview_slides = {
        let item = &app.library.items[idx];
        build_item_preview_slides(item)
    };
    let total = preview_slides.len();
    if total == 0 {
        ui.weak("Sem conteúdo para pré-visualizar.");
        return;
    }

    let scope_current = app.library_preview_scope == LibraryPreviewScope::Current;
    let indices: Vec<usize> = if scope_current {
        vec![app.library_selected_block.unwrap_or(0).min(total - 1)]
    } else {
        (0..total).collect()
    };

    // Células grandes em duas colunas, como no Holyrics.
    let spacing = ui.spacing().item_spacing.x;
    let cell_w = ((ui.available_width() - spacing) / 2.0).clamp(240.0, 520.0);
    let cell_h = cell_w * 9.0 / 16.0;
    let mut loaded = 0usize;
    const PER_FRAME: usize = 8;
    egui::ScrollArea::vertical()
        .id_salt("library_preview_grid")
        .auto_shrink([false, false])
        .show(ui, |ui| {
            for row in indices.chunks(2) {
                ui.horizontal(|ui| {
                    for &i in row {
                        let Some(slide) = preview_slides.get(i) else {
                            continue;
                        };
                        // Só conta como carregada a imagem que ainda não está no cache:
                        // assim itens com até 40 imagens carregam todas aos poucos.
                        let is_image = !slide.image_path.trim().is_empty();
                        let cached = is_image
                            && render::slide_image_cached(ui.ctx(), &slide.image_path, 640);
                        if is_image && !cached && loaded >= PER_FRAME {
                            // Desenha um retângulo neutro e repinta no próximo frame.
                            ui.allocate_space(egui::vec2(cell_w, cell_h));
                            ui.ctx().request_repaint();
                            continue;
                        }
                        if !cached {
                            loaded += 1;
                        }
                        let (rect, response) = ui
                            .allocate_exact_size(egui::vec2(cell_w, cell_h), egui::Sense::click());
                        render::preview_in_rect_sized(
                            ui,
                            &app.presentation,
                            slide,
                            None,
                            i + 1,
                            total,
                            rect,
                            640,
                        );
                        if response.clicked() {
                            app.library_selected_block = Some(i);
                        }
                        if app.library_selected_block == Some(i) {
                            ui.painter().rect_stroke(
                                rect,
                                3.0,
                                egui::Stroke::new(2.0, ACCENT),
                                egui::StrokeKind::Outside,
                            );
                        }
                        ui.add_space(6.0);
                    }
                });
            }
        });
    ui.weak(format!(
        "{total} bloco(s)/slide(s) · clique num preview para destacar"
    ));
}

/// Constrói um slide de pré-visualização para cada bloco do item da biblioteca.
fn build_item_preview_slides(item: &crate::library::LibraryItem) -> Vec<Slide> {
    let blocks = crate::library::split_content_blocks(&item.content);
    let blocks = if blocks.is_empty() {
        vec![String::new()]
    } else {
        blocks
    };
    let title = if item.title.trim().is_empty() {
        item.kind.label().to_string()
    } else {
        item.title.trim().to_string()
    };
    let total = blocks.len();
    blocks
        .into_iter()
        .enumerate()
        .map(|(i, block)| {
            let mut slide = Slide::new_normal(i as u64 + 1);
            slide.title = if i == 0 { title.clone() } else { String::new() };
            if let Some(relative) = crate::library::image_block_path(&block) {
                slide.image_path = crate::library::resolve_library_image_path(relative)
                    .to_string_lossy()
                    .to_string();
            } else {
                slide.body = block;
            }
            slide.section = item.suggested_section.clone();
            let _ = total;
            slide
        })
        .collect()
}

/// Painel de ajuste de blocos antes de inserir o item na Montagem.
/// Devolve `true` se o usuário pediu para inserir os blocos ajustados.
fn insert_blocks_panel(app: &mut CatholicLyricsApp, ui: &mut egui::Ui, idx: usize) -> bool {
    let Some(item) = app.library.items.get(idx) else {
        return false;
    };
    let item_id = item.id;
    if app.insert_plan.as_ref().map(|p| p.item_id) != Some(item_id) {
        app.insert_plan = Some(crate::library::InsertBlockPlan::for_item(item));
    }
    let Some(plan) = app.insert_plan.as_mut() else {
        return false;
    };

    let mut insert = false;
    egui::Frame::new()
        .fill(egui::Color32::from_rgb(0x16, 0x18, 0x1F))
        .corner_radius(6.0)
        .inner_margin(8.0)
        .show(ui, |ui| {
            ui.horizontal(|ui| {
                ui.label(RichText::new("Blocos para inserir").strong());
                ui.weak("(não altera o texto cadastrado)");
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if ui.small_button("Restaurar").clicked() {
                        *plan = crate::library::InsertBlockPlan::for_item(&app.library.items[idx]);
                    }
                    if ui.small_button("Fechar").clicked() {
                        app.insert_blocks_open = false;
                    }
                });
            });
            ui.add_space(4.0);
            let count = plan.blocks.len();
            for i in 0..count {
                let hidden = plan.blocks[i].hidden;
                let preview = match crate::library::image_block_path(&plan.blocks[i].text) {
                    Some(relative) => {
                        let file_name = relative
                            .rsplit(['/', '\\'])
                            .next()
                            .unwrap_or(relative)
                            .trim();
                        format!("Imagem · {file_name}")
                    }
                    None => {
                        let line = plan.blocks[i].text.lines().next().unwrap_or("").trim();
                        if line.len() > 72 {
                            format!("{}…", &line[..72])
                        } else {
                            line.to_string()
                        }
                    }
                };
                ui.horizontal(|ui| {
                    ui.weak(format!("{:>2}", i + 1));
                    let label = if hidden {
                        format!("(oculto) {preview}")
                    } else {
                        preview
                    };
                    let text = RichText::new(label);
                    ui.label(if hidden { text.weak() } else { text });
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if ui
                            .small_button(if hidden { "Exibir" } else { "Ocultar" })
                            .clicked()
                        {
                            plan.toggle_hidden(i);
                        }
                        if crate::icons::icon_button(
                            ui,
                            crate::icons::Icon::Copy,
                            false,
                            "Duplicar bloco",
                        )
                        .clicked()
                        {
                            plan.duplicate(i);
                        }
                        if crate::icons::icon_button(
                            ui,
                            crate::icons::Icon::ArrowDown,
                            false,
                            "Descer bloco",
                        )
                        .clicked()
                        {
                            plan.move_down(i);
                        }
                        if crate::icons::icon_button(
                            ui,
                            crate::icons::Icon::ArrowUp,
                            false,
                            "Subir bloco",
                        )
                        .clicked()
                        {
                            plan.move_up(i);
                        }
                    });
                });
                ui.separator();
            }

            // Prévia do primeiro bloco visível no tema do roteiro (P1-5).
            let item = &app.library.items[idx];
            let uses = crate::usage::count_for_item(&app.usage_events, &item.title);
            let groups: Vec<&'static str> = crate::library::LibraryGroup::ALL
                .into_iter()
                .filter(|g| *g != crate::library::LibraryGroup::All && g.matches(item))
                .map(|g| g.label())
                .collect();
            ui.horizontal_wrapped(|ui| {
                ui.strong(item.title.trim());
                ui.weak(format!("· {uses} uso(s)"));
                for group in groups {
                    ui.label(RichText::new(format!("[{group}]")).weak());
                }
            });
            if let Some(first) = plan.visible_blocks().into_iter().next() {
                let mut preview_slide = crate::model::Slide::new_normal(0);
                preview_slide.title = item.title.clone();
                if let Some(relative) = crate::library::image_block_path(&first) {
                    preview_slide.image_path = crate::library::resolve_library_image_path(relative)
                        .to_string_lossy()
                        .to_string();
                } else {
                    preview_slide.body = first;
                }
                preview_slide.section = item.suggested_section.clone();
                let preview_presentation = crate::model::Presentation {
                    theme: app.presentation.theme,
                    ..crate::model::Presentation::default()
                };
                let preview_label = if preview_slide.image_path.is_empty() {
                    "Prévia do bloco 1 · Tema Missal"
                } else {
                    "Prévia do bloco 1 · Imagem da biblioteca"
                };
                ui.label(RichText::new(preview_label).weak());
                let rect = ui.allocate_space(egui::vec2(304.0, 171.0)).1;
                render::preview_in_rect_sized(
                    ui,
                    &preview_presentation,
                    &preview_slide,
                    None,
                    1,
                    1,
                    rect,
                    640,
                );
            }

            ui.horizontal(|ui| {
                let visible = plan.visible_blocks().len();
                ui.weak(format!("{visible} de {count} bloco(s) serão inseridos"));
                if ui.small_button("Inserir blocos ajustados").clicked() {
                    insert = true;
                }
            });
        });
    insert
}

fn slide_list_body(app: &mut CatholicLyricsApp, ui: &mut egui::Ui) {
    let issues = app.presentation.validate();

    {
        ui.add_space(6.0);
        ui.heading(format!(
            "Playlist da apresentação ({})",
            app.presentation.slides.len()
        ));
        ui.weak("Slides que serão projetados, na ordem.");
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

        let mut clicked_slide: Option<(usize, bool, bool)> = None;
        let mut save_as_requested = false;
        let mut previous_section: Option<String> = None;
        let groups = crate::model::group_slides(&app.presentation.slides);
        let total_slides = app.presentation.slides.len();

        let mut row_rects: Vec<(usize, egui::Rect)> = Vec::new();
        let mut loaded_this_frame: usize = 0;
        const NEW_THUMBS_PER_FRAME: usize = 6;
        const THUMB_MAX_W: u32 = 384;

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
                        // Grupo da música: cabeçalho recolhível e arrastável (move o grupo inteiro).
                        let group_start = *group.indices.first().unwrap_or(&0);
                        let group_end = *group.indices.last().unwrap_or(&group_start);
                        let header_id = ui.make_persistent_id(("song_group", group_start));
                        let mut collapsing =
                            egui::collapsing_header::CollapsingState::load_with_default_open(
                                ui.ctx(),
                                header_id,
                                true,
                            );
                        let mut toggle_by_label = false;
                        let header_row = ui.horizontal(|ui| {
                            let toggle_response = collapsing.show_toggle_button(
                                ui,
                                egui::collapsing_header::paint_default_icon,
                            );
                            let label_h = toggle_response.rect.height().max(18.0);
                            let label_w = ui.available_width().max(60.0);
                            let (rect, response) = ui.allocate_exact_size(
                                egui::vec2(label_w, label_h),
                                egui::Sense::click_and_drag(),
                            );
                            response.dnd_set_drag_payload(SlideDragPayload {
                                start: group_start,
                                end: group_end,
                            });
                            if response.clicked() {
                                toggle_by_label = true;
                            }
                            if response.hovered() || response.dragged() {
                                ui.painter().rect_filled(
                                    rect,
                                    3.0,
                                    Color32::from_rgba_unmultiplied(255, 255, 255, 14),
                                );
                            }
                            crate::icons::paint(
                                ui.painter(),
                                egui::Rect::from_center_size(
                                    pos2(rect.left() + 11.0, rect.center().y),
                                    egui::vec2(14.0, 14.0),
                                ),
                                crate::icons::Icon::GripVertical,
                                ui.visuals().weak_text_color(),
                                false,
                            );
                            ui.painter().text(
                                pos2(rect.left() + 22.0, rect.center().y),
                                egui::Align2::LEFT_CENTER,
                                format!("{}  ({} slides)", song_title, group.indices.len()),
                                egui::FontId::proportional(14.0),
                                ui.visuals().text_color(),
                            );
                            row_rects.push((group_start, rect));
                        });
                        if toggle_by_label {
                            collapsing.toggle(ui);
                        }
                        collapsing.show_body_indented(&header_row.response, ui, |ui| {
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
                                    (group_start, group_end),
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
                                (index, index),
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
                kind: app.library_kind.clone(),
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
                let layer = egui::LayerId::new(
                    egui::Order::Tooltip,
                    ui.scope_id().with("slide_drag_ghost"),
                );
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
                    if payload.end > payload.start {
                        format!("{} slides", payload.end - payload.start + 1)
                    } else {
                        format!("{:02}", payload.start + 1)
                    },
                    egui::FontId::proportional(if payload.end > payload.start {
                        16.0
                    } else {
                        20.0
                    }),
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
            let payload = payload.clone();
            if app.move_slide_block_to(payload.start, payload.end, target) {
                ui.ctx().request_repaint();
            }
        }
    }
}

/// Carga do arrastar-e-soltar da lista de slides (faixa de slides de origem).
#[derive(Clone, Copy, Debug)]
struct SlideDragPayload {
    /// Primeiro slide do bloco arrastado (inclusive).
    start: usize,
    /// Último slide do bloco arrastado (inclusive).
    end: usize,
}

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
    drag_range: (usize, usize),
    row_rects: &mut Vec<(usize, egui::Rect)>,
) -> Option<SlideRowClick> {
    let slide = presentation.slides.get(index)?;
    let total = presentation.slides.len();

    let row_width = ui.available_width().max(120.0);
    let thumb_w = PREVIEW_SLIDE_SIZE;
    let thumb_h = PREVIEW_SLIDE_SIZE;
    let row_h = thumb_h.max(40.0);

    let (row_rect, response) =
        ui.allocate_exact_size(egui::vec2(row_width, row_h), egui::Sense::click_and_drag());
    response.dnd_set_drag_payload(SlideDragPayload {
        start: drag_range.0,
        end: drag_range.1,
    });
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

/// Janela de confirmação da letra baixada pelo link: mostra título, artista,
/// prévia e eventual duplicidade; só aplica após o clique em Aplicar.
fn lyrics_import_window(app: &mut CatholicLyricsApp, ctx: &egui::Context) {
    let Some(pending) = app.pending_lyrics.as_ref() else {
        return;
    };
    let fetched = pending.fetched.clone();
    let duplicate = pending.duplicate.clone();
    let blocks = crate::library::split_content_blocks(&fetched.lyrics);
    let mut open = true;
    let mut apply = false;
    let mut cancel = false;

    egui::Window::new("Importar letra pelo link")
        .open(&mut open)
        .collapsible(false)
        .resizable(false)
        .anchor(egui::Align2::CENTER_CENTER, [0.0, 0.0])
        .show(ctx, |ui| {
            if let Some(warning) = &duplicate {
                ui.colored_label(WARNING_COLOR, warning);
                ui.add_space(6.0);
            }
            ui.horizontal_wrapped(|ui| {
                ui.label(RichText::new("Título:").strong());
                ui.label(if fetched.title.is_empty() {
                    "(sem título)"
                } else {
                    &fetched.title
                });
            });
            if !fetched.artist.trim().is_empty() {
                ui.horizontal_wrapped(|ui| {
                    ui.label(RichText::new("Artista:").strong());
                    ui.label(&fetched.artist);
                });
            }
            ui.small(format!("Fonte: {}", fetched.source_url));
            ui.small(format!(
                "{} bloco(s) serão aplicados ao item selecionado.",
                blocks.len()
            ));
            ui.add_space(6.0);
            egui::ScrollArea::vertical()
                .id_salt("lyrics_import_preview")
                .max_height(220.0)
                .auto_shrink([false, false])
                .show(ui, |ui| {
                    for block in blocks.iter().take(12) {
                        ui.label(RichText::new(block.lines().next().unwrap_or("")).strong());
                        for line in block.lines().skip(1) {
                            ui.label(line);
                        }
                        ui.add_space(6.0);
                    }
                    if blocks.len() > 12 {
                        ui.weak(format!("… e mais {} bloco(s)", blocks.len() - 12));
                    }
                });
            ui.add_space(10.0);
            ui.horizontal(|ui| {
                let label = if duplicate.is_some() {
                    "Aplicar mesmo assim"
                } else {
                    "Aplicar"
                };
                if ui.button(label).clicked() {
                    apply = true;
                }
                if ui.button("Cancelar").clicked() {
                    cancel = true;
                }
            });
        });

    if apply {
        app.apply_pending_lyrics();
    } else if cancel || !open {
        app.cancel_pending_lyrics();
    }
}

fn library_export_window(app: &mut CatholicLyricsApp, ctx: &egui::Context) {
    let Some(mut draft) = app.library_export.clone() else {
        return;
    };
    let mut open = true;
    let mut save_now = false;
    let mut cancel = false;
    let image_count = draft
        .indices
        .iter()
        .filter(|index| {
            app.presentation
                .slides
                .get(**index)
                .is_some_and(|slide| !slide.image_path.trim().is_empty())
        })
        .count();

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
                for kind in app.library_kinds.clone() {
                    ui.selectable_value(&mut draft.kind, kind.clone(), kind.label());
                }
            });
            let dest = crate::library::library_item_path(
                &crate::library::default_library_base_dir(),
                &draft.kind,
                &draft.title,
            );
            ui.add_space(6.0);
            ui.small(format!("Destino: {}", dest.display()));
            ui.small(format!("{} slide(s) selecionado(s).", draft.indices.len()));
            if image_count > crate::library::MAX_LIBRARY_ITEM_IMAGES {
                ui.colored_label(
                    ERROR_COLOR,
                    format!(
                        "{image_count} imagens selecionadas — o máximo por item é {}.",
                        crate::library::MAX_LIBRARY_ITEM_IMAGES
                    ),
                );
            } else if image_count > 0 {
                ui.small(format!(
                    "{image_count} imagem(ns) de até {} serão copiadas para uma nova pasta em biblioteca/imagens/.",
                    crate::library::MAX_LIBRARY_ITEM_IMAGES
                ));
            }
            ui.add_space(10.0);
            let can_save = image_count <= crate::library::MAX_LIBRARY_ITEM_IMAGES;
            ui.horizontal(|ui| {
                if ui
                    .add_enabled(can_save, egui::Button::new("Salvar"))
                    .clicked()
                {
                    save_now = true;
                }
                if ui.button("Cancelar").clicked() {
                    cancel = true;
                }
            });
        });

    if save_now {
        match app.save_selected_slides_as_library_item(
            &draft.indices,
            draft.kind.clone(),
            &draft.title,
        ) {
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

#[cfg(test)]
mod tests {
    use super::{montagem_side_widths, montagem_stacked_heights};

    #[test]
    fn montagem_side_widths_keep_center_usable() {
        for width in [760.0, 900.0, 1100.0, 1366.0, 1920.0, 2560.0] {
            let (left, right) = montagem_side_widths(width);
            assert!(
                left >= 160.0 && right >= 340.0,
                "width {width}: {left}/{right}"
            );
            assert!(
                left + right <= width - 220.0 + 0.01,
                "width {width}: laterais {left}+{right} espremem o centro"
            );
        }
        assert_eq!(montagem_side_widths(1920.0), (260.0, 620.0));
    }

    #[test]
    fn montagem_stacked_heights_keep_preview_usable() {
        for height in [320.0, 420.0, 540.0, 768.0] {
            let (top, bottom) = montagem_stacked_heights(height);
            let preview = height - top - bottom;
            let min_preview = if height <= 360.0 { 50.0 } else { 100.0 };
            assert!(
                preview >= min_preview,
                "height {height}: painéis {top}+{bottom} espremem a prévia"
            );
            assert!(top >= 140.0 && bottom >= 120.0);
        }
    }
}
