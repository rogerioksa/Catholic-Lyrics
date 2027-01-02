use egui::{Color32, RichText, StrokeKind, pos2};
use std::path::Path;

use crate::app::{CatholicLyricsApp, EditorTab, LibraryPreviewScope};
use crate::library::LibraryKind;
use crate::model::{
    NO_SECTION_LABEL, SECTION_OPTIONS, Severity, Slide, SlideKind, StructurePreset, ValidationIssue,
};
use crate::render;
use crate::theme::ThemeId;

use super::{ACCENT, ACCENT_DARK, ERROR_COLOR, SUCCESS_COLOR, WARNING_COLOR};

pub(super) fn tab_principal(app: &mut CatholicLyricsApp, ui: &mut egui::Ui) {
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

            ui.add_space(18.0);
            ui.group(|ui| {
                ui.label(RichText::new("Como usar").strong());
                ui.label("1. Cadastre músicas, orações e preces na aba Bibliotecas.");
                ui.label("2. Na aba Montagens, busque um item da biblioteca e clique para inserir os slides.");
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



fn stat_card(ui: &mut egui::Ui, label: &str, value: &str) {
    egui::Frame::NONE
        .fill(ui.visuals().widgets.noninteractive.weak_bg_fill)
        .stroke(egui::Stroke::new(
            1.0,
            ui.visuals().widgets.noninteractive.bg_stroke.color,
        ))
        .corner_radius(egui::CornerRadius::same(8))
        .inner_margin(egui::Margin::symmetric(16, 12))
        .show(ui, |ui| {
            ui.set_min_width(120.0);
            ui.label(RichText::new(label.to_uppercase()).size(11.0).weak());
            ui.add_space(2.0);
            ui.label(RichText::new(value).size(24.0).strong().color(ACCENT));
        });
}

/// Aba Biblioteca: campos + letra à esquerda, toolbar de tema e grade de previews à direita.
/// Em telas estreitas, o painel de edição vai para o topo (42% da altura)
/// e a pré-visualização ocupa o restante abaixo.

pub(super) fn tab_sobre(app: &mut CatholicLyricsApp, ui: &mut egui::Ui) {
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
                    "storage.rs — salvar/abrir JSON",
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

