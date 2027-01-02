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
        Ok(Command::Waiting {
            espera,
            path,
            isolated,
        }) => launch(
            None,
            PresenterLaunch {
                isolated,
                waiting_espera: Some(espera),
                avisos_path: path,
                ..Default::default()
            },
        ),
        Ok(Command::Edit { path }) => launch(path, PresenterLaunch::default()),
        Ok(Command::Present {
            path,
            isolated,
            priority,
            origem,
            slide,
        }) => launch(
            path,
            PresenterLaunch {
                start_presenting: true,
                isolated,
                priority,
                origem,
                slide,
                waiting_espera: None,
                avisos_path: None,
            },
        ),
        Err(message) => {
            eprintln!("Erro: {message}\n");
            print!("{HELP}");
            ExitCode::from(2)
        }
    }
}

/// Opções de abertura do apresentador em processo separado/isolado.
#[derive(Default)]
struct PresenterLaunch {
    start_presenting: bool,
    /// Ao sair do apresentador (Esc), fecha o processo.
    isolated: bool,
    /// Mantém o palco sempre no topo (apresentação imediata).
    priority: bool,
    /// Arquivo original da apresentação (mantido apenas no histórico).
    origem: Option<PathBuf>,
    /// Slide inicial (0 = primeiro).
    slide: usize,
    /// `Some(true)` = apresentação de espera; `Some(false)` = avisos;
    /// `None` = fluxo normal (editor/apresentador).
    waiting_espera: Option<bool>,
    /// Arquivo `avisos.json` para o palco de espera/avisos (snapshot ou persistido).
    avisos_path: Option<PathBuf>,
}

/// Abre a janela principal do Catholic Lyrics.
fn launch(path: Option<PathBuf>, presenter: PresenterLaunch) -> ExitCode {
    let _webview_runtime = egui_webview::Runtime::new();
    let start_presenting = presenter.start_presenting;

    // Primeira instalação: os arquivos de apoio são criados agora. Só nesse
    // caso o exemplo de boas-vindas é exibido e a biblioteca é carregada
    // automaticamente; nas próximas aberturas inicia sempre com um novo.
    let app_data_dir = catholic_lyrics::library::default_app_data_dir();
    let first_run = match catholic_lyrics::library::initialize_support_files_at(&app_data_dir) {
        Ok(first_run) => first_run,
        Err(error) => {
            rfd::MessageDialog::new()
                .set_level(rfd::MessageLevel::Error)
                .set_title("Não foi possível preparar Catholic Lyrics")
                .set_description(error)
                .show();
            return ExitCode::from(1);
        }
    };

    let waiting_espera = presenter.waiting_espera;
    let (presentation, file_path) = match path {
        _ if waiting_espera.is_some() => (Presentation::new_empty(), None),
        Some(path) => match storage::load_presentation(&path) {
            Ok(presentation) => {
                // Snapshot temporário criado pelo editor para abrir o
                // apresentador em outro processo: apaga o arquivo após ler e
                // usa o arquivo de origem (--origem), se houver, no histórico.
                let is_snapshot = CatholicLyricsApp::is_presenter_snapshot(&path);
                if is_snapshot {
                    let _ = std::fs::remove_file(&path);
                }
                let file_path = match presenter.origem {
                    Some(origem) => Some(origem),
                    None if is_snapshot => None,
                    None => Some(path),
                };
                (presentation, file_path)
            }
            Err(err) => {
                eprintln!("Erro: {err}");
                return ExitCode::from(2);
            }
        },
        None => {
            if first_run {
                (Presentation::demo(), None)
            } else {
                (Presentation::new_empty(), None)
            }
        }
    };

    if start_presenting && presentation.slides.is_empty() {
        eprintln!("Erro: a apresentação não possui slides.");
        return ExitCode::from(2);
    }

    // Ao abrir já apresentando, a tela do apresentador abre maximizada
    // (como no PowerPoint); no editor, mantém o tamanho padrão.
    let app_icon = image::load_from_memory(include_bytes!("../assets/brand/app-icon.png"))
        .expect("O ícone de Catholic Lyrics precisa ser um PNG válido")
        .into_rgba8();
    let viewport = egui::ViewportBuilder::default()
        .with_title(match waiting_espera {
            Some(true) => "Catholic Lyrics · Imagem e relógio",
            Some(false) => "Catholic Lyrics · Avisos",
            None if start_presenting => "Catholic Lyrics · Apresentador",
            None => "Catholic Lyrics",
        })
        .with_icon(egui::IconData {
            width: app_icon.width(),
            height: app_icon.height(),
            rgba: app_icon.into_raw(),
        })
        .with_inner_size([1160.0, 660.0])
        // Mínimo pequeno: abaixo de ~760px de largura a Montagem/Biblioteca
        // empilham os painéis em vez de cortar conteúdo.
        .with_min_inner_size([640.0, 480.0]);
    #[cfg(windows)]
    let viewport = viewport.with_transparent(true);
    // Inicia maximizado para preencher a tela (independente do monitor).
    let viewport = viewport.with_maximized(true);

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
            egui_extras::install_image_loaders(&cc.egui_ctx);
            let mut app = CatholicLyricsApp::new(
                cc,
                presentation,
                file_path,
                start_presenting,
                presenter.isolated,
                presenter.priority,
                presenter.slide,
            );
            if let Some(espera) = presenter.waiting_espera {
                app.enter_avisos_stage(
                    espera,
                    presenter.isolated,
                    presenter.avisos_path.as_deref(),
                );
            }
            Ok(Box::new(app) as Box<dyn eframe::App>)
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
