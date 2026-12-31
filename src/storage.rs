//! Persistência: leitura/gravação de arquivos JSON e diálogos de arquivo.

use std::path::{Path, PathBuf};

use crate::model::{Presentation, SCHEMA_VERSION};

/// Lê uma apresentação de um arquivo JSON.
pub fn load_presentation(path: &Path) -> Result<Presentation, String> {
    let text = std::fs::read_to_string(path)
        .map_err(|err| format!("Não foi possível abrir “{}”: {err}", path.display()))?;
    let mut presentation: Presentation = serde_json::from_str(&text).map_err(|err| {
        format!(
            "Arquivo “{}” não é uma apresentação válida: {err}",
            path.display()
        )
    })?;
    if presentation.schema == 0 {
        presentation.schema = SCHEMA_VERSION;
    }
    Ok(presentation)
}

/// Grava a apresentação como JSON formatado.
pub fn save_presentation(path: &Path, presentation: &Presentation) -> Result<(), String> {
    let mut normalized = presentation.clone();
    normalized.schema = SCHEMA_VERSION;
    let json = serde_json::to_string_pretty(&normalized)
        .map_err(|err| format!("Não foi possível serializar a apresentação: {err}"))?;
    if let Some(parent) = path.parent()
        && !parent.as_os_str().is_empty()
    {
        std::fs::create_dir_all(parent)
            .map_err(|err| format!("Não foi possível criar “{}”: {err}", parent.display()))?;
    }
    std::fs::write(path, json)
        .map_err(|err| format!("Não foi possível salvar “{}”: {err}", path.display()))
}

/// Escolhe um arquivo para abrir: apresentação JSON ou PowerPoint
/// (`.pptx`/`.ppt`, que é importado com os slides em imagem).
pub fn open_dialog() -> Option<PathBuf> {
    rfd::FileDialog::new()
        .add_filter("Apresentação (JSON, PPTX, PPT)", &["json", "pptx", "ppt"])
        .add_filter("Apresentação (JSON)", &["json"])
        .add_filter("PowerPoint (.pptx, .ppt)", &["pptx", "ppt"])
        .set_title("Abrir apresentação")
        .pick_file()
}

/// Escolhe um arquivo do PowerPoint (`.pptx` ou `.ppt`) para importar.
pub fn open_pptx_dialog() -> Option<PathBuf> {
    rfd::FileDialog::new()
        .add_filter("PowerPoint (.pptx, .ppt)", &["pptx", "ppt"])
        .set_title("Importar apresentação do PowerPoint")
        .pick_file()
}

/// Escolhe onde salvar o JSON.
pub fn save_json_dialog(default_name: &str) -> Option<PathBuf> {
    rfd::FileDialog::new()
        .add_filter("Apresentação (JSON)", &["json"])
        .set_title("Salvar apresentação")
        .set_file_name(default_name)
        .save_file()
}

/// Escolhe um arquivo JSON de biblioteca para abrir.
pub fn open_library_dialog() -> Option<PathBuf> {
    rfd::FileDialog::new()
        .add_filter("Biblioteca (JSON)", &["json"])
        .set_title("Abrir biblioteca")
        .pick_file()
}

/// Escolhe onde salvar a biblioteca JSON.
pub fn save_library_dialog(default_name: &str) -> Option<PathBuf> {
    rfd::FileDialog::new()
        .add_filter("Biblioteca (JSON)", &["json"])
        .set_title("Salvar biblioteca")
        .set_file_name(default_name)
        .save_file()
}

/// Escolhe onde salvar um backup ZIP.
pub fn save_backup_dialog(default_name: &str) -> Option<PathBuf> {
    rfd::FileDialog::new()
        .add_filter("Backup (ZIP)", &["zip"])
        .set_title("Salvar backup")
        .set_file_name(default_name)
        .save_file()
}

/// Escolhe m?ltiplos arquivos do PowerPoint para importa??o em lote.
/// Converte um texto qualquer em um nome de arquivo seguro.
pub fn slugify(text: &str) -> String {
    let mut out = String::new();
    let mut last_dash = false;
    for ch in text.chars() {
        if ch.is_alphanumeric() {
            for lower in ch.to_lowercase() {
                out.push(lower);
            }
            last_dash = false;
        } else if !last_dash && !out.is_empty() {
            out.push('-');
            last_dash = true;
        }
    }
    let out = out.trim_matches('-').to_string();
    if out.is_empty() {
        "apresentacao".to_string()
    } else {
        out
    }
}

/// Cria um arquivo ZIP de backup a partir de diretórios/arquivos de origem.
/// Retorna a quantidade de arquivos incluídos.
pub fn write_backup_zip(path: &Path, roots: &[(String, PathBuf)]) -> Result<usize, String> {
    let file = std::fs::File::create(path)
        .map_err(|err| format!("Não foi possível criar \"{}\": {err}", path.display()))?;
    let mut zip = zip::ZipWriter::new(file);
    let options = zip::write::SimpleFileOptions::default()
        .compression_method(zip::CompressionMethod::Deflated);
    let mut count = 0usize;

    fn add_file(
        zip: &mut zip::ZipWriter<std::fs::File>,
        options: zip::write::SimpleFileOptions,
        src: &Path,
        name: &str,
        count: &mut usize,
    ) -> Result<(), String> {
        let mut f = std::fs::File::open(src)
            .map_err(|err| format!("Não foi possível abrir \"{}\": {err}", src.display()))?;
        zip.start_file(name.replace('\\', "/"), options)
            .map_err(|err| format!("Não foi possível adicionar \"{name}\" ao backup: {err}"))?;
        std::io::copy(&mut f, zip)
            .map_err(|err| format!("Não foi possível ler \"{}\": {err}", src.display()))?;
        *count += 1;
        Ok(())
    }

    fn add_path(
        zip: &mut zip::ZipWriter<std::fs::File>,
        options: zip::write::SimpleFileOptions,
        base: &Path,
        src: &Path,
        prefix: &str,
        count: &mut usize,
    ) -> Result<(), String> {
        if src.is_dir() {
            for entry in std::fs::read_dir(src)
                .map_err(|err| format!("Não foi possível ler \"{}\": {err}", src.display()))?
            {
                let entry = entry.map_err(|err| {
                    format!(
                        "Não foi possível ler entrada em \"{}\": {err}",
                        src.display()
                    )
                })?;
                add_path(zip, options, base, &entry.path(), prefix, count)?;
            }
        } else if src.is_file() {
            let rel = src
                .strip_prefix(base)
                .unwrap_or(src)
                .to_string_lossy()
                .to_string();
            let name = if prefix.is_empty() {
                rel
            } else {
                format!("{prefix}/{rel}")
            };
            add_file(zip, options, src, &name, count)?;
        }
        Ok(())
    }

    for (prefix, root) in roots {
        if root.is_dir() {
            add_path(&mut zip, options, root, root, prefix, &mut count)?;
        } else if root.is_file() {
            let file_name = root
                .file_name()
                .and_then(|name| name.to_str())
                .unwrap_or("arquivo");
            let name = if prefix.is_empty() {
                file_name.to_string()
            } else {
                format!("{prefix}/{file_name}")
            };
            add_file(&mut zip, options, root, &name, &mut count)?;
        }
    }

    zip.finish()
        .map_err(|err| format!("Não foi possível finalizar o backup: {err}"))?;
    Ok(count)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp_file(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join("slides-tests");
        let _ = std::fs::create_dir_all(&dir);
        dir.join(format!("{}_{}.tmp", name, std::process::id()))
    }

    #[test]
    fn json_save_and_load_roundtrip() {
        let path = temp_file("roundtrip");
        let demo = Presentation::demo();
        save_presentation(&path, &demo).unwrap();
        let loaded = load_presentation(&path).unwrap();
        assert_eq!(demo, loaded);
        let _ = std::fs::remove_file(&path);
    }

    #[test]
    fn save_creates_parent_directories() {
        let dir = std::env::temp_dir()
            .join("slides-tests")
            .join(format!("subdir_{}", std::process::id()));
        let path = dir.join("nested").join("apresentacao.json");
        save_presentation(&path, &Presentation::demo()).unwrap();
        assert!(path.exists());
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn load_reports_invalid_json() {
        let path = temp_file("invalid");
        std::fs::write(&path, "{ isso não é json }").unwrap();
        let err = load_presentation(&path).unwrap_err();
        assert!(err.contains("não é uma apresentação válida"), "{err}");
        let _ = std::fs::remove_file(&path);
    }

    #[test]
    fn load_reports_missing_file() {
        let path = temp_file("missing-does-not-exist");
        let err = load_presentation(&path).unwrap_err();
        assert!(err.contains("Não foi possível abrir"), "{err}");
    }

    #[test]
    fn slugify_variants() {
        assert_eq!(slugify("Missa do Dia 11"), "missa-do-dia-11");
        assert_eq!(slugify("  São Paulo — 2026! "), "são-paulo-2026");
        assert_eq!(slugify("!!!"), "apresentacao");
        assert_eq!(slugify(""), "apresentacao");
        assert_eq!(slugify("Ação de Graças"), "ação-de-graças");
    }
}
