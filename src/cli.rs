//! Interpretação dos argumentos de linha de comando.

use std::path::PathBuf;

use crate::model::StructurePreset;

/// Texto de ajuda exibido com `--help`.
pub const HELP: &str = "\
Catholic Lyrics — criação e projeção de letras e apresentações

USO:
    catholic-lyrics [ARQUIVO.json]            Abre o editor (com a apresentação do arquivo, se informado)
    catholic-lyrics apresentar [ARQUIVO.json] [--isolado] [--prioridade] [--origem ARQUIVO.json] [--slide N]
                                               Abre direto no modo apresentador
                                               (--isolado fecha o processo ao sair; --prioridade mantém o palco no topo)
    catholic-lyrics importar ARQUIVO.pptx [SAIDA.json] [--estrutura padrao|alternativo|completo]
                                               Importa uma apresentação do PowerPoint (.pptx ou .ppt)
                                               e salva em JSON (padrão: mesmo nome, extensão .json)
    catholic-lyrics estrutura ARQUIVO.json [padrao|alternativo|completo] [SAIDA.json]
                                               Reclassifica os slides nas seções da estrutura escolhida
    catholic-lyrics espera [AVISOS.json] [--isolado]
                                               Abre a apresentação de espera (imagem + relógio) em processo separado
                                               (tela branca se não houver conteúdo; --isolado fecha o processo ao sair)
    catholic-lyrics avisos [AVISOS.json] [--isolado]
                                               Abre os avisos em processo separado (tela branca se a lista estiver vazia)
    catholic-lyrics exemplo [ARQUIVO.json]    Salva o modelo demonstrativo (padrão: exemplo.json) e sai
    catholic-lyrics --help | -h               Mostra esta ajuda
    catholic-lyrics --version | -V            Mostra a versão

SEÇÕES DA CELEBRAÇÃO (estruturas):
    padrao (padrão)   Ritos Iniciais · Liturgia Eucarística · Ritos Finais
    alternativo       Ritos Iniciais · Liturgia da Palavra · Ritos Finais
    completo          Ritos Iniciais · Liturgia da Palavra · Liturgia Eucarística · Ritos Finais
    A classificação usa palavras-chave do título e do texto de cada slide.

IMPORTAÇÃO DO POWERPOINT:
    .pptx é lido nativamente (texto de cada slide, tabelas e notas).
    .ppt (formato antigo) é convertido automaticamente via Microsoft PowerPoint (Windows)
    ou LibreOffice, quando instalados. Imagens e objetos incorporados não são importados.

ATALHOS:
    Editor:      Ctrl+N novo · Ctrl+O abrir · Ctrl+S salvar · Ctrl+Shift+S salvar como · F5 apresentar
    Apresentar: Seta direita/espaço próximo · Seta esquerda anterior · Home/End primeiro/último
                 B tela preta · F tela cheia · Esc sair

DOIS MONITORES:
    No Windows, pressione Windows + P e escolha “Estender” (não “Duplicar”).
    No modo apresentador, escolha “Monitor 2” para enviar a exibição ao projetor/TV.
";

/// Comando solicitado pela linha de comando.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Command {
    /// Mostra a ajuda.
    Help,
    /// Mostra a versão.
    Version,
    /// Abre o editor (opcionalmente com um arquivo).
    Edit { path: Option<PathBuf> },
    /// Abre o modo apresentador (opcionalmente com um arquivo).
    Present {
        path: Option<PathBuf>,
        /// Ao sair do apresentador (Esc), fecha o processo (apresentador isolado).
        isolated: bool,
        /// Mantém a janela do palco sempre no topo (apresentação imediata).
        priority: bool,
        /// Arquivo original da apresentação, usado apenas no histórico.
        origem: Option<PathBuf>,
        /// Slide inicial (0 = primeiro).
        slide: usize,
    },
    /// Abre avisos ou a apresentação de espera em processo separado.
    Waiting {
        /// `true` = apresentação de espera (imagem + relógio); `false` = avisos.
        espera: bool,
        /// Arquivo `avisos.json` (padrão: o da biblioteca; snapshots temporários são apagados após a leitura).
        path: Option<PathBuf>,
        /// Ao sair (Esc), fecha o processo.
        isolated: bool,
    },
    /// Gera um arquivo com o modelo demonstrativo.
    Example { path: PathBuf },
    /// Importa uma apresentação do PowerPoint (`.pptx`/`.ppt`) para JSON.
    Import {
        /// Arquivo `.pptx` ou `.ppt` de origem.
        input: PathBuf,
        /// Arquivo JSON de destino. Se omitido, usa o nome do `.pptx` com `.json`.
        output: Option<PathBuf>,
        /// Estrutura usada para classificar os slides por se??o.
        structure: StructurePreset,
        /// Exporta slides como imagens (fidelidade visual) em vez de extrair texto.
        as_images: bool,
    },
    /// Reclassifica um arquivo JSON nas seções de uma estrutura.
    Structure {
        input: PathBuf,
        structure: StructurePreset,
        output: Option<PathBuf>,
    },
}

/// Interpreta os argumentos (sem o nome do programa).
pub fn parse(args: &[String]) -> Result<Command, String> {
    let Some(first) = args.first() else {
        return Ok(Command::Edit { path: None });
    };

    match first.as_str() {
        "-h" | "--help" | "ajuda" => {
            ensure_no_extra(args, 1)?;
            Ok(Command::Help)
        }
        "-V" | "--version" | "versao" | "versão" => {
            ensure_no_extra(args, 1)?;
            Ok(Command::Version)
        }
        "apresentar" | "apresenta" => {
            let mut path: Option<PathBuf> = None;
            let mut isolated = false;
            let mut priority = false;
            let mut origem: Option<PathBuf> = None;
            let mut slide = 0usize;
            let mut index = 1;
            while index < args.len() {
                let arg = &args[index];
                match arg.as_str() {
                    "--isolado" | "--isolated" => isolated = true,
                    "--prioridade" | "--priority" => priority = true,
                    "--origem" => {
                        let value = args.get(index + 1).ok_or_else(|| {
                            "informe o arquivo de origem após --origem".to_string()
                        })?;
                        origem = Some(PathBuf::from(value));
                        index += 1;
                    }
                    "--slide" => {
                        let value = args.get(index + 1).ok_or_else(|| {
                            "informe o número do slide (0 = primeiro) após --slide".to_string()
                        })?;
                        slide = value.parse::<usize>().map_err(|_| {
                            format!("slide inválido: {value} (use um número inteiro)")
                        })?;
                        index += 1;
                    }
                    other if other.starts_with('-') => {
                        return Err(format!("opção desconhecida: {other}"));
                    }
                    other => {
                        if path.is_some() {
                            return Err(format!("argumento inesperado: {other}"));
                        }
                        path = Some(PathBuf::from(other));
                    }
                }
                index += 1;
            }
            Ok(Command::Present {
                path,
                isolated,
                priority,
                origem,
                slide,
            })
        }
        "espera" | "aguardo" | "avisos" => {
            let espera = first != "avisos";
            let mut path: Option<PathBuf> = None;
            let mut isolated = false;
            for arg in &args[1..] {
                match arg.as_str() {
                    "--isolado" | "--isolated" => isolated = true,
                    other if other.starts_with('-') => {
                        return Err(format!("opção desconhecida: {other}"));
                    }
                    other => {
                        if path.is_some() {
                            return Err(format!("argumento inesperado: {other}"));
                        }
                        path = Some(PathBuf::from(other));
                    }
                }
            }
            Ok(Command::Waiting {
                espera,
                path,
                isolated,
            })
        }
        "exemplo" | "modelo" => {
            ensure_no_extra(args, 2)?;
            Ok(Command::Example {
                path: args
                    .get(1)
                    .map(PathBuf::from)
                    .unwrap_or_else(|| PathBuf::from("exemplo.json")),
            })
        }
        "importar" | "import" => {
            let mut positionals: Vec<&String> = Vec::new();
            let mut structure = StructurePreset::default();
            let mut as_images = false;
            let mut index = 1;
            while index < args.len() {
                let arg = &args[index];
                if arg == "--estrutura" || arg == "-e" {
                    let value = args.get(index + 1).ok_or_else(|| {
                        "informe a estrutura após --estrutura (padrao, alternativo ou completo)"
                            .to_string()
                    })?;
                    structure = StructurePreset::parse(value).ok_or_else(|| {
                        format!("estrutura inv?lida: {value} (use padrao, alternativo ou completo)")
                    })?;
                    index += 2;
                } else if let Some(value) = arg.strip_prefix("--estrutura=") {
                    structure = StructurePreset::parse(value).ok_or_else(|| {
                        format!("estrutura inv?lida: {value} (use padrao, alternativo ou completo)")
                    })?;
                    index += 1;
                } else if arg == "--imagens" || arg == "--images" {
                    as_images = true;
                    index += 1;
                } else if arg.starts_with('-') {
                    return Err(format!("opção desconhecida: {arg}"));
                } else {
                    positionals.push(arg);
                    index += 1;
                }
            }
            if positionals.len() > 2 {
                return Err(format!("argumento inesperado: {}", positionals[2]));
            }
            let input = positionals.first().ok_or_else(|| {
                "informe o arquivo do PowerPoint: slides importar ARQUIVO.pptx [SAIDA.json] [--estrutura padrao|alternativo|completo] [--imagens]"
                    .to_string()
            })?;
            Ok(Command::Import {
                input: PathBuf::from(input.as_str()),
                output: positionals.get(1).map(|path| PathBuf::from(path.as_str())),
                structure,
                as_images,
            })
        }
        "estrutura" | "structure" => {
            ensure_no_extra(args, 4)?;
            let input = args.get(1).ok_or_else(|| {
                "informe o arquivo JSON: slides estrutura ARQUIVO.json [padrao|alternativo|completo] [SAIDA.json]"
                    .to_string()
            })?;
            let structure = match args.get(2) {
                Some(value) => StructurePreset::parse(value).ok_or_else(|| {
                    format!("estrutura inválida: {value} (use padrao, alternativo ou completo)")
                })?,
                None => StructurePreset::default(),
            };
            Ok(Command::Structure {
                input: PathBuf::from(input),
                structure,
                output: args.get(3).map(PathBuf::from),
            })
        }
        other if other.starts_with('-') => Err(format!("opção desconhecida: {other}")),
        other => {
            ensure_no_extra(args, 1)?;
            Ok(Command::Edit {
                path: Some(PathBuf::from(other)),
            })
        }
    }
}

fn ensure_no_extra(args: &[String], allowed: usize) -> Result<(), String> {
    match args.get(allowed) {
        Some(extra) => Err(format!("argumento inesperado: {extra}")),
        None => Ok(()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn args(list: &[&str]) -> Vec<String> {
        list.iter().map(|s| s.to_string()).collect()
    }

    #[test]
    fn no_args_opens_editor() {
        assert_eq!(parse(&[]), Ok(Command::Edit { path: None }));
    }

    #[test]
    fn file_arg_opens_editor_with_path() {
        assert_eq!(
            parse(&args(&["missa.json"])),
            Ok(Command::Edit {
                path: Some(PathBuf::from("missa.json"))
            })
        );
    }

    #[test]
    fn present_command() {
        assert_eq!(
            parse(&args(&["apresentar"])),
            Ok(Command::Present {
                path: None,
                isolated: false,
                priority: false,
                origem: None,
                slide: 0
            })
        );
        assert_eq!(
            parse(&args(&["apresentar", "missa.json"])),
            Ok(Command::Present {
                path: Some(PathBuf::from("missa.json")),
                isolated: false,
                priority: false,
                origem: None,
                slide: 0
            })
        );
        assert_eq!(
            parse(&args(&[
                "apresentar",
                "--isolado",
                "--prioridade",
                "--slide",
                "3",
                "--origem",
                "missa.json",
                "snapshot.json"
            ])),
            Ok(Command::Present {
                path: Some(PathBuf::from("snapshot.json")),
                isolated: true,
                priority: true,
                origem: Some(PathBuf::from("missa.json")),
                slide: 3
            })
        );
        assert!(parse(&args(&["apresentar", "--origem"])).is_err());
        assert!(parse(&args(&["apresentar", "--slide", "abc"])).is_err());
        assert!(parse(&args(&["apresentar", "--desconhecido"])).is_err());
        assert!(parse(&args(&["apresentar", "a.json", "b.json"])).is_err());
    }

    #[test]
    fn waiting_commands() {
        assert_eq!(
            parse(&args(&["espera"])),
            Ok(Command::Waiting {
                espera: true,
                path: None,
                isolated: false
            })
        );
        assert_eq!(
            parse(&args(&["avisos", "--isolado", "avisos.json"])),
            Ok(Command::Waiting {
                espera: false,
                path: Some(PathBuf::from("avisos.json")),
                isolated: true
            })
        );
        assert!(parse(&args(&["espera", "--desconhecido"])).is_err());
        assert!(parse(&args(&["avisos", "a.json", "b.json"])).is_err());
    }

    #[test]
    fn example_command() {
        assert_eq!(
            parse(&args(&["exemplo"])),
            Ok(Command::Example {
                path: PathBuf::from("exemplo.json")
            })
        );
        assert_eq!(
            parse(&args(&["exemplo", "modelo.json"])),
            Ok(Command::Example {
                path: PathBuf::from("modelo.json")
            })
        );
    }

    #[test]
    fn import_command() {
        assert_eq!(
            parse(&args(&["importar", "missa.pptx"])),
            Ok(Command::Import {
                input: PathBuf::from("missa.pptx"),
                output: None,
                structure: StructurePreset::Padrao,
                as_images: false,
            })
        );
        assert_eq!(
            parse(&args(&["importar", "missa.ppt", "saida.json"])),
            Ok(Command::Import {
                input: PathBuf::from("missa.ppt"),
                output: Some(PathBuf::from("saida.json")),
                structure: StructurePreset::Padrao,
                as_images: false,
            })
        );
        assert!(parse(&args(&["importar"])).is_err());
        assert!(parse(&args(&["importar", "a.pptx", "b.json", "c"])).is_err());
    }

    #[test]
    fn import_command_accepts_structure_option() {
        assert_eq!(
            parse(&args(&[
                "importar",
                "missa.pptx",
                "--estrutura",
                "alternativo"
            ])),
            Ok(Command::Import {
                input: PathBuf::from("missa.pptx"),
                output: None,
                structure: StructurePreset::Alternativo,
                as_images: false,
            })
        );
        assert_eq!(
            parse(&args(&[
                "importar",
                "missa.pptx",
                "saida.json",
                "--estrutura",
                "completo"
            ])),
            Ok(Command::Import {
                input: PathBuf::from("missa.pptx"),
                output: Some(PathBuf::from("saida.json")),
                structure: StructurePreset::Completo,
                as_images: false,
            })
        );
        assert_eq!(
            parse(&args(&["importar", "--estrutura=padrao", "missa.pptx"])),
            Ok(Command::Import {
                input: PathBuf::from("missa.pptx"),
                output: None,
                structure: StructurePreset::Padrao,
                as_images: false,
            })
        );
        assert!(parse(&args(&["importar", "missa.pptx", "--estrutura"])).is_err());
        assert!(
            parse(&args(&[
                "importar",
                "missa.pptx",
                "--estrutura",
                "invalida"
            ]))
            .is_err()
        );
        assert!(parse(&args(&["importar", "--outra", "missa.pptx"])).is_err());
    }

    #[test]
    fn structure_command() {
        assert_eq!(
            parse(&args(&["estrutura", "missa.json"])),
            Ok(Command::Structure {
                input: PathBuf::from("missa.json"),
                structure: StructurePreset::Padrao,
                output: None
            })
        );
        assert_eq!(
            parse(&args(&["estrutura", "missa.json", "alternativo"])),
            Ok(Command::Structure {
                input: PathBuf::from("missa.json"),
                structure: StructurePreset::Alternativo,
                output: None
            })
        );
        assert_eq!(
            parse(&args(&[
                "estrutura",
                "missa.json",
                "completo",
                "saida.json"
            ])),
            Ok(Command::Structure {
                input: PathBuf::from("missa.json"),
                structure: StructurePreset::Completo,
                output: Some(PathBuf::from("saida.json"))
            })
        );
        assert!(parse(&args(&["estrutura"])).is_err());
        assert!(parse(&args(&["estrutura", "missa.json", "xyz"])).is_err());
        assert!(parse(&args(&["estrutura", "a.json", "padrao", "b.json", "c"])).is_err());
    }

    #[test]
    fn help_and_version() {
        assert!(HELP.starts_with("Catholic Lyrics"));
        assert!(HELP.contains("catholic-lyrics"));
        assert_eq!(parse(&args(&["--help"])), Ok(Command::Help));
        assert_eq!(parse(&args(&["-h"])), Ok(Command::Help));
        assert_eq!(parse(&args(&["--version"])), Ok(Command::Version));
        assert_eq!(parse(&args(&["-V"])), Ok(Command::Version));
    }

    #[test]
    fn rejects_unknown_options_and_extra_args() {
        assert!(parse(&args(&["--desconhecido"])).is_err());
        assert!(parse(&args(&["a.json", "b.json"])).is_err());
        assert!(parse(&args(&["apresentar", "a.json", "b.json"])).is_err());
        assert!(parse(&args(&["exemplo", "a.json", "b.json"])).is_err());
        assert!(parse(&args(&["--help", "extra"])).is_err());
    }
}
