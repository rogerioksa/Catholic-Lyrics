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

/// Escolhe um backup ZIP para restaurar.
pub fn open_backup_dialog() -> Option<PathBuf> {
    rfd::FileDialog::new()
        .add_filter("Backup (ZIP)", &["zip"])
        .set_title("Restaurar backup")
        .pick_file()
}

/// `true` quando o arquivo faz parte dos dados do usuário (e não de binários
/// ou artefatos de compilação que possam estar ao lado do executável).
pub fn is_backup_data_file(name: &str) -> bool {
    let normalized = name.replace('\\', "/");
    if normalized
        .split('/')
        .any(|part| part.starts_with('.') || part == "..")
    {
        return false;
    }
    let ext = Path::new(&normalized)
        .extension()
        .and_then(|value| value.to_str())
        .unwrap_or("")
        .to_ascii_lowercase();
    matches!(
        ext.as_str(),
        "json" | "png" | "jpg" | "jpeg" | "webp" | "gif" | "bmp" | "txt" | "md" | "pptx" | "ppt"
    )
}

/// Resumo de um backup ZIP, usado na confirmação antes de restaurar.
#[derive(Clone, Debug, Default)]
pub struct BackupSummary {
    pub data_files: usize,
    pub skipped_files: usize,
    pub has_presentation: bool,
}

/// Inspeciona um backup ZIP sem gravar nada, validando os caminhos.
pub fn inspect_backup_zip(path: &Path) -> Result<BackupSummary, String> {
    let file = std::fs::File::open(path)
        .map_err(|err| format!("Não foi possível abrir \"{}\": {err}", path.display()))?;
    let mut archive = zip::ZipArchive::new(file).map_err(|err| {
        format!(
            "Arquivo \"{}\" não é um backup ZIP válido: {err}",
            path.display()
        )
    })?;
    let mut summary = BackupSummary::default();
    for index in 0..archive.len() {
        let entry = archive
            .by_index(index)
            .map_err(|err| format!("Não foi possível ler o backup: {err}"))?;
        if entry.is_dir() {
            continue;
        }
        let entry_name = entry
            .name()
            .map_err(|err| format!("Não foi possível ler o backup: {err}"))?;
        let name = normalize_backup_entry(&entry_name);
        let Some(relative) = backup_relative_path(&name) else {
            continue;
        };
        if !is_backup_data_file(&relative) {
            summary.skipped_files += 1;
            continue;
        }
        summary.data_files += 1;
        if name.starts_with("apresentacao-atual/") {
            summary.has_presentation = true;
        }
    }
    Ok(summary)
}

/// Resultado da restauração de um backup.
#[derive(Clone, Debug, Default)]
pub struct RestoreReport {
    pub files_restored: usize,
    pub presentation_file: Option<PathBuf>,
}

/// Normaliza o nome de uma entrada de ZIP (barras e prefixo `./`).
fn normalize_backup_entry(name: &str) -> String {
    name.replace('\\', "/").trim_start_matches("./").to_string()
}

/// Devolve o caminho relativo dentro da pasta de dados, ou `None` se a entrada
/// for insegura (absoluta, traversão) ou estiver fora dos prefixos conhecidos.
fn backup_relative_path(name: &str) -> Option<String> {
    if name.starts_with('/') || name.contains(':') {
        return None;
    }
    let stripped = if let Some(rest) = name.strip_prefix("CatholicLyrics/") {
        rest
    } else if let Some(rest) = name.strip_prefix("apresentacao-atual/") {
        rest
    } else if name.contains('/') {
        return None;
    } else {
        name
    };
    if stripped.is_empty()
        || stripped
            .split('/')
            .any(|part| part == ".." || part.is_empty())
    {
        return None;
    }
    Some(stripped.to_string())
}

/// Restaura os arquivos de dados de um backup ZIP para `target_dir`.
/// Ignora binários/artefatos e caminhos inseguros; sobrescreve arquivos de dados existentes.
pub fn restore_backup_zip(path: &Path, target_dir: &Path) -> Result<RestoreReport, String> {
    std::fs::create_dir_all(target_dir)
        .map_err(|err| format!("Não foi possível criar \"{}\": {err}", target_dir.display()))?;
    let target_canon = strip_verbatim_prefix(std::fs::canonicalize(target_dir).map_err(|err| {
        format!(
            "Não foi possível acessar \"{}\": {err}",
            target_dir.display()
        )
    })?);

    let file = std::fs::File::open(path)
        .map_err(|err| format!("Não foi possível abrir \"{}\": {err}", path.display()))?;
    let mut archive = zip::ZipArchive::new(file).map_err(|err| {
        format!(
            "Arquivo \"{}\" não é um backup ZIP válido: {err}",
            path.display()
        )
    })?;

    let mut report = RestoreReport::default();
    for index in 0..archive.len() {
        let mut entry = archive
            .by_index(index)
            .map_err(|err| format!("Não foi possível ler o backup: {err}"))?;
        if entry.is_dir() {
            continue;
        }
        let entry_name = entry
            .name()
            .map_err(|err| format!("Não foi possível ler o backup: {err}"))?;
        let name = normalize_backup_entry(&entry_name);
        let Some(relative) = backup_relative_path(&name) else {
            continue;
        };
        if !is_backup_data_file(&relative) {
            continue;
        }
        let is_presentation = name.starts_with("apresentacao-atual/");
        let dest = safe_join(&target_canon, &relative)?;
        if let Some(parent) = dest.parent() {
            std::fs::create_dir_all(parent)
                .map_err(|err| format!("Não foi possível criar \"{}\": {err}", parent.display()))?;
        }
        let mut out = std::fs::File::create(&dest)
            .map_err(|err| format!("Não foi possível restaurar \"{}\": {err}", dest.display()))?;
        std::io::copy(&mut entry, &mut out)
            .map_err(|err| format!("Não foi possível restaurar \"{}\": {err}", dest.display()))?;
        report.files_restored += 1;
        if is_presentation && relative.ends_with(".json") {
            report.presentation_file = Some(dest);
        }
    }
    Ok(report)
}

/// Remove o prefixo `\\?\` do caminho canônico no Windows.
fn strip_verbatim_prefix(path: PathBuf) -> PathBuf {
    let text = path.to_string_lossy();
    if let Some(rest) = text.strip_prefix(r"\\?\UNC\") {
        PathBuf::from(format!(r"\\{rest}"))
    } else if let Some(rest) = text.strip_prefix(r"\\?\") {
        PathBuf::from(rest)
    } else {
        path
    }
}

/// Junta um caminho relativo a `base`, garantindo que o resultado continue dentro de `base`.
fn safe_join(base: &Path, relative: &str) -> Result<PathBuf, String> {
    let mut dest = base.to_path_buf();
    for part in relative.split('/') {
        if part.is_empty() || part == "." || part == ".." || part.contains(':') {
            return Err(format!("Caminho inválido no backup: \"{relative}\""));
        }
        dest.push(part);
    }
    Ok(dest)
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
            if is_backup_data_file(&name) {
                add_file(zip, options, src, &name, count)?;
            }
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
            if is_backup_data_file(&name) {
                add_file(&mut zip, options, root, &name, &mut count)?;
            }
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
    fn backup_and_restore_roundtrip_skips_binaries_and_restores_data() {
        let base = std::env::temp_dir().join(format!(
            "slides-backup-rt-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        let src = base.join("origem");
        let target = base.join("restaurado");
        std::fs::create_dir_all(src.join("biblioteca")).unwrap();
        std::fs::write(src.join("biblioteca").join("avisos.json"), b"{}").unwrap();
        std::fs::write(src.join("historico.json"), b"[]").unwrap();
        std::fs::write(src.join("catholic-lyrics.exe"), b"binario").unwrap();
        let presentation = base.join("apresentacao-fora").join("missa.json");
        save_presentation(&presentation, &Presentation::demo()).unwrap();

        let zip_path = base.join("backup.zip");
        let roots = vec![
            ("CatholicLyrics".to_string(), src.clone()),
            ("apresentacao-atual".to_string(), presentation.clone()),
        ];
        let written = write_backup_zip(&zip_path, &roots).unwrap();
        assert_eq!(written, 3, "binário deve ser ignorado no backup");

        let summary = inspect_backup_zip(&zip_path).unwrap();
        assert_eq!(summary.data_files, 3);
        assert!(summary.has_presentation);
        assert_eq!(summary.skipped_files, 0);

        let report = restore_backup_zip(&zip_path, &target).unwrap();
        assert_eq!(report.files_restored, 3);
        assert!(target.join("biblioteca").join("avisos.json").exists());
        assert!(target.join("historico.json").exists());
        assert!(!target.join("catholic-lyrics.exe").exists());
        assert_eq!(report.presentation_file, Some(target.join("missa.json")));
        assert_eq!(
            load_presentation(report.presentation_file.as_ref().unwrap()).unwrap(),
            Presentation::demo()
        );
        let _ = std::fs::remove_dir_all(&base);
    }

    #[test]
    fn restore_rejects_traversal_paths() {
        use zip::write::SimpleFileOptions;
        let base = std::env::temp_dir().join(format!(
            "slides-backup-unsafe-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        std::fs::create_dir_all(&base).unwrap();
        let zip_path = base.join("unsafe.zip");
        let file = std::fs::File::create(&zip_path).unwrap();
        let mut zip = zip::ZipWriter::new(file);
        zip.start_file("CatholicLyrics/../fora.json", SimpleFileOptions::default())
            .unwrap();
        std::io::copy(&mut b"{}".as_slice(), &mut zip).unwrap();
        zip.start_file(
            "CatholicLyrics/biblioteca/ok.json",
            SimpleFileOptions::default(),
        )
        .unwrap();
        std::io::copy(&mut b"{}".as_slice(), &mut zip).unwrap();
        zip.finish().unwrap();

        let target = base.join("restaurado");
        let report = restore_backup_zip(&zip_path, &target).unwrap();
        assert_eq!(report.files_restored, 1);
        assert!(target.join("biblioteca").join("ok.json").exists());
        assert!(!base.join("fora.json").exists());
        let _ = std::fs::remove_dir_all(&base);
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
