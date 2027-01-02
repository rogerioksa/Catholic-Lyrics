use egui::{Color32, RichText};

use crate::app::CatholicLyricsApp;
use crate::model::StructurePreset;
use crate::theme::ThemeId;

use super::{ACCENT, ACCENT_DARK, ERROR_COLOR, WARNING_COLOR, issue_color};

pub fn pending_stage_action_modal(app: &mut CatholicLyricsApp, ctx: &egui::Context) {
    let Some(requested) = app.pending_stage_action else {
        return;
    };
    let current = app
        .active_stage_label()
        .unwrap_or("Uma exibição")
        .to_string();
    let requested_label = requested.label().to_string();
    let mut confirm = false;
    let mut cancel = false;

    egui::Window::new("Trocar exibição?")
        .collapsible(false)
        .resizable(false)
        .anchor(egui::Align2::CENTER_CENTER, [0.0, 0.0])
        .show(ctx, |ui| {
            ui.label(format!("A exibição \"{current}\" está ativa."));
            ui.label(format!("Deseja encerrar e iniciar \"{requested_label}\"?"));
            ui.add_space(8.0);
            ui.horizontal(|ui| {
                if ui
                    .button(RichText::new("Trocar exibição").strong())
                    .clicked()
                {
                    confirm = true;
                }
                if ui.button("Cancelar").clicked() {
                    cancel = true;
                }
            });
        });

    if confirm {
        app.resolve_stage_action(true);
    } else if cancel {
        app.resolve_stage_action(false);
    }
}

/// Modal de confirmação antes de sobrescrever os dados com um backup ZIP.
pub fn pending_backup_restore_modal(app: &mut CatholicLyricsApp, ctx: &egui::Context) {
    let Some(path) = app.pending_backup_restore.clone() else {
        return;
    };
    let summary = crate::storage::inspect_backup_zip(&path).ok();
    let mut confirm = false;
    let mut cancel = false;

    egui::Window::new("Restaurar backup?")
        .collapsible(false)
        .resizable(false)
        .anchor(egui::Align2::CENTER_CENTER, [0.0, 0.0])
        .show(ctx, |ui| {
            ui.label(format!("Backup: {}", path.display()));
            if let Some(summary) = &summary {
                ui.label(format!(
                    "{} arquivo(s) de dados serão restaurados.",
                    summary.data_files
                ));
            }
            ui.add_space(4.0);
            ui.colored_label(
                WARNING_COLOR,
                "Os dados atuais serão sobrescritos. Esta ação não pode ser desfeita.",
            );
            ui.add_space(8.0);
            ui.horizontal(|ui| {
                if ui.button(RichText::new("Restaurar").strong()).clicked() {
                    confirm = true;
                }
                if ui.button("Cancelar").clicked() {
                    cancel = true;
                }
            });
        });

    if confirm {
        app.resolve_backup_restore(true);
    } else if cancel {
        app.resolve_backup_restore(false);
    }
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
        app.present_now();
    } else if let Some(target) = go_to {
        app.pending_issues = None;
        if let Some(index) = target {
            app.selected_slide = index.min(app.presentation.slides.len().saturating_sub(1));
            app.preview_option = None;
        }
    }
}

pub(super) fn help_window(app: &mut CatholicLyricsApp, ctx: &egui::Context) {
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
            ui.label("No modo apresentador, escolha \"Exibição\" (Monitor 1/2/3 ou Janela flutuante) na barra superior do controle.");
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
