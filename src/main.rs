//! Ponto de entrada da aplicação Catholic Lyrics.

// No Windows, não cria janela de console ao abrir a interface pelo Explorer.
// Se o programa for executado a partir de um terminal, o console do terminal é
// reaproveitado (veja `attach_parent_console`).
#![cfg_attr(windows, windows_subsystem = "windows")]

use std::path::PathBuf;
use std::process::ExitCode;

use catholic_lyrics::app::CatholicLyricsApp;
use catholic_lyrics::cli::{Command, HELP, parse};
use catholic_lyrics::import;
use catholic_lyrics::model::Presentation;
use catholic_lyrics::storage;

/// Anexa a saída do processo ao console do terminal que o iniciou, quando houver.
/// Sem isso, `catholic-lyrics --help` não mostraria nada em builds com `windows_subsystem`.
#[cfg(windows)]
fn attach_parent_console() {
    #[link(name = "kernel32")]
    unsafe extern "system" {
        #[link_name = "AttachConsole"]
        fn attach_console(process_id: u32) -> i32;
    }
    // ATTACH_PARENT_PROCESS = (DWORD)-1
    unsafe {
        attach_console(u32::MAX);
    }
}

#[cfg(not(windows))]
fn attach_parent_console() {}

fn main() -> ExitCode {
    attach_parent_console();
    let args: Vec<String> = std::env::args().skip(1).collect();

    match parse(&args) {
        Ok(Command::Help) => {
            print!("{HELP}");
            ExitCode::SUCCESS
        }
        Ok(Command::Version) => {
            println!("catholic-lyrics {}", env!("CARGO_PKG_VERSION"));
            ExitCode::SUCCESS
        }
        Ok(Command::Example { path }) => {
            match storage::save_presentation(&path, &Presentation::demo()) {
                Ok(()) => {
                    println!("Modelo demonstrativo salvo em {}", path.display());
                    ExitCode::SUCCESS
                }
                Err(err) => {
                    eprintln!("Erro: {err}");
                    ExitCode::from(2)
                }
            }
        }
        Ok(Command::ExportHtml { input, output }) => match storage::load_presentation(&input) {
            Ok(presentation) => {
                let output = output.unwrap_or_else(|| input.with_extension("html"));
                match storage::write_html(&output, &presentation) {
                    Ok(()) => {
                        println!("HTML gerado em {}", output.display());
                        ExitCode::SUCCESS
                    }
                    Err(err) => {
                        eprintln!("Erro: {err}");
                        ExitCode::from(2)
                    }
                }
            }
            Err(err) => {
                eprintln!("Erro: {err}");
                ExitCode::from(2)
            }
        },
        Ok(Command::Import {
            input,
            output,
            structure,
            as_images,
        }) => {
            let output = output.unwrap_or_else(|| input.with_extension("json"));
            let result = if as_images {
                let images_dir = output
                    .parent()
                    .unwrap_or_else(|| std::path::Path::new("."))
                    .join(
                        output
                            .file_stem()
                            .and_then(|n| n.to_str())
                            .unwrap_or("catholic-lyrics")
                            .to_string()
                            + "_slides",
                    );
                import::import_file_as_images(&input, structure, &images_dir)
            } else {
                import::import_file_with_structure(&input, structure)
            };
            match result {
                Ok(imported) => match storage::save_presentation(&output, &imported.presentation) {
                    Ok(()) => {
                        println!("Importado: {}", imported.report.summary());
                        println!("Estrutura: {}", structure.label());
                        println!("Seções: {}", imported.report.sections_summary());
                        if !imported.report.skipped_positions.is_empty() {
                            let list: Vec<String> = imported
                                .report
                                .skipped_positions
                                .iter()
                                .map(|position| position.to_string())
                                .collect();
                            println!(
                                "Slides sem texto ignorados (posições no arquivo original): {}",
                                list.join(", ")
                            );
                        }
                        println!("Salvo em {}", output.display());
                        for warning in &imported.report.warnings {
                            println!("Aviso: {warning}");
                        }
                        ExitCode::SUCCESS
                    }
                    Err(err) => {
                        eprintln!("Erro: {err}");
                        ExitCode::from(2)
                    }
                },
                Err(err) => {
                    eprintln!("Erro: {err}");
                    ExitCode::from(2)
                }
            }
        }
        Ok(Command::Structure {
            input,
            structure,
            output,
        }) => match storage::load_presentation(&input) {
            Ok(mut presentation) => {
                let report = presentation.apply_structure(structure);
                let target = output.unwrap_or(input);
                match storage::save_presentation(&target, &presentation) {
                    Ok(()) => {
                        println!("Estrutura aplicada: {}", structure.label());
                        println!("Seções: {}", report.summary());
                        println!("Salvo em {}", target.display());
                        ExitCode::SUCCESS
                    }
                    Err(err) => {
                        eprintln!("Erro: {err}");
                        ExitCode::from(2)
                    }
                }
            }
            Err(err) => {
                eprintln!("Erro: {err}");
                ExitCode::from(2)
            }
        },
        Ok(Command::Edit { path }) => launch(path, false),
        Ok(Command::Present { path }) => launch(path, true),
        Err(message) => {
            eprintln!("Erro: {message}\n");
            print!("{HELP}");
            ExitCode::from(2)
        }
    }
}

/// Abre a janela principal do Catholic Lyrics.
fn launch(path: Option<PathBuf>, start_presenting: bool) -> ExitCode {
    let _webview_runtime = egui_webview::Runtime::new();
    let (presentation, file_path) = match path {
        Some(path) => match storage::load_presentation(&path) {
            Ok(presentation) => (presentation, Some(path)),
            Err(err) => {
                eprintln!("Erro: {err}");
                return ExitCode::from(2);
            }
        },
        None => (Presentation::demo(), None),
    };

    if start_presenting && presentation.slides.is_empty() {
        eprintln!("Erro: a apresentação não possui slides.");
        return ExitCode::from(2);
    }

    let app_data_dir = catholic_lyrics::library::default_app_data_dir();
    if let Err(error) = catholic_lyrics::library::initialize_support_files_at(&app_data_dir) {
        rfd::MessageDialog::new()
            .set_level(rfd::MessageLevel::Error)
            .set_title("Não foi possível preparar Catholic Lyrics")
            .set_description(error)
            .show();
        return ExitCode::from(1);
    }

    // Ao abrir já apresentando, a tela do apresentador abre maximizada
    // (como no PowerPoint); no editor, mantém o tamanho padrão.
    let app_icon = image::load_from_memory(include_bytes!("../assets/brand/app-icon.png"))
        .expect("O ícone de Catholic Lyrics precisa ser um PNG válido")
        .into_rgba8();
    let viewport = egui::ViewportBuilder::default()
        .with_title("Catholic Lyrics")
        .with_icon(egui::IconData {
            width: app_icon.width(),
            height: app_icon.height(),
            rgba: app_icon.into_raw(),
        })
        .with_inner_size([1160.0, 660.0])
        .with_min_inner_size([900.0, 560.0]);
    #[cfg(windows)]
    let viewport = viewport.with_transparent(true);
    let viewport = if start_presenting {
        viewport.with_maximized(true)
    } else {
        viewport
    };

    let mut options = eframe::NativeOptions {
        viewport,
        centered: true,
        renderer: eframe::Renderer::Wgpu,
        ..Default::default()
    };
    #[cfg(windows)]
    egui_webview::platform::win32::apply_wgpu_configuration(&mut options.wgpu_options);

    let result = eframe::run_native(
        "Catholic Lyrics",
        options,
        Box::new(move |cc| {
            Ok(Box::new(CatholicLyricsApp::new(
                cc,
                presentation,
                file_path,
                start_presenting,
            )) as Box<dyn eframe::App>)
        }),
    );

    match result {
        Ok(()) => ExitCode::SUCCESS,
        Err(err) => {
            eprintln!("Erro ao abrir a janela: {err}");
            ExitCode::from(1)
        }
    }
}
