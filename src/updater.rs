//! Atualização automática do executável via GitHub Releases.
//!
//! Consulta a última release de `rogerioksa/Catholic-Lyrics`, compara a
//! versão (`vX.Y.Z`) com a versão embutida e, havendo uma mais nova, baixa o
//! instalador (`Catholic-Lyrics-Setup-*.exe`; preferência) ou o executável
//! avulso e aplica a atualização reiniciando o aplicativo.

use std::io::Read;
use std::path::{Path, PathBuf};
use std::time::Duration;

/// Repositório das releases.
pub const REPO: &str = "rogerioksa/Catholic-Lyrics";
/// Endpoint da última release (API pública do GitHub).
pub const LATEST_RELEASE_API: &str =
    "https://api.github.com/repos/rogerioksa/Catholic-Lyrics/releases/latest";
const USER_AGENT: &str = concat!("Catholic-Lyrics/", env!("CARGO_PKG_VERSION"));

/// Informações da versão mais nova encontrada no GitHub.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct UpdateInfo {
    /// Versão sem o prefixo `v` (ex.: `1.0.3`).
    pub version: String,
    /// URL do instalador da release, se houver.
    pub installer_url: Option<String>,
    /// URL do executável avulso da release, se houver.
    pub exe_url: Option<String>,
    /// Página da release no GitHub.
    pub page_url: String,
}

impl UpdateInfo {
    /// URL preferida para baixar: instalador primeiro, depois o executável.
    /// O segundo valor indica se é o instalador (`true`) ou o executável (`false`).
    pub fn download_source(&self) -> Option<(&str, bool)> {
        if let Some(url) = &self.installer_url {
            Some((url.as_str(), true))
        } else {
            self.exe_url.as_deref().map(|url| (url, false))
        }
    }
}

/// Converte `v1.2.3` (ou `1.2.3`) em `(1, 2, 3)`, ignorando sufixos como `-rc1`.
pub fn parse_version(version: &str) -> (u64, u64, u64) {
    let numeric: Vec<u64> = version
        .trim()
        .trim_start_matches('v')
        .split('-')
        .next()
        .unwrap_or("")
        .split('.')
        .map(|part| {
            let digits: String = part.chars().take_while(|c| c.is_ascii_digit()).collect();
            digits.parse().unwrap_or(0)
        })
        .collect();
    (
        numeric.first().copied().unwrap_or(0),
        numeric.get(1).copied().unwrap_or(0),
        numeric.get(2).copied().unwrap_or(0),
    )
}

/// `true` se `latest` é semanticamente maior que `current`.
pub fn is_newer(current: &str, latest: &str) -> bool {
    parse_version(latest) > parse_version(current)
}

fn agent() -> ureq::Agent {
    ureq::AgentBuilder::new()
        .timeout_connect(Duration::from_secs(10))
        .timeout_read(Duration::from_secs(60))
        .build()
}

fn http_error(context: &str, err: ureq::Error) -> String {
    match err {
        ureq::Error::Status(code, _) => format!("{context}: o GitHub respondeu erro {code}."),
        other => format!("{context}: {other}"),
    }
}

/// Interpreta a resposta da API da última release; devolve `Some` só quando
/// a versão da release é mais nova que `current`.
pub fn parse_release_json(json: &str, current: &str) -> Result<Option<UpdateInfo>, String> {
    let value: serde_json::Value =
        serde_json::from_str(json).map_err(|err| format!("Resposta inválida do GitHub: {err}"))?;
    let tag = value
        .get("tag_name")
        .and_then(|tag| tag.as_str())
        .ok_or_else(|| "A resposta do GitHub não trouxe a versão da release.".to_string())?;
    if !is_newer(current, tag) {
        return Ok(None);
    }
    let version = tag.trim_start_matches('v').to_string();
    let mut installer_url = None;
    let mut exe_url = None;
    if let Some(assets) = value.get("assets").and_then(|assets| assets.as_array()) {
        for asset in assets {
            let Some(name) = asset.get("name").and_then(|name| name.as_str()) else {
                continue;
            };
            let Some(url) = asset
                .get("browser_download_url")
                .and_then(|url| url.as_str())
            else {
                continue;
            };
            if name.starts_with("Catholic-Lyrics-Setup") && name.ends_with(".exe") {
                installer_url = Some(url.to_string());
            } else if name == "catholic-lyrics.exe" {
                exe_url = Some(url.to_string());
            }
        }
    }
    let page_url = value
        .get("html_url")
        .and_then(|url| url.as_str())
        .map(str::to_string)
        .unwrap_or_else(|| format!("https://github.com/{REPO}/releases/tag/{tag}"));
    Ok(Some(UpdateInfo {
        version,
        installer_url,
        exe_url,
        page_url,
    }))
}

/// Consulta a última release no GitHub; `Ok(None)` = já está na versão mais nova.
pub fn check_latest() -> Result<Option<UpdateInfo>, String> {
    let response = agent()
        .get(LATEST_RELEASE_API)
        .set("User-Agent", USER_AGENT)
        .set("Accept", "application/vnd.github+json")
        .call()
        .map_err(|err| http_error("Não foi possível verificar atualizações", err))?;
    let mut body = String::new();
    response
        .into_reader()
        .take(1024 * 1024)
        .read_to_string(&mut body)
        .map_err(|err| format!("Falha ao ler a resposta do GitHub: {err}"))?;
    parse_release_json(&body, env!("CARGO_PKG_VERSION"))
}

/// Baixa o instalador (preferência) ou o executável da atualização para a
/// pasta temporária. Devolve `(caminho, é instalador)`.
pub fn download_update(info: &UpdateInfo) -> Result<(PathBuf, bool), String> {
    let (url, is_installer) = info
        .download_source()
        .ok_or_else(|| "A release não traz instalador nem executável para baixar.".to_string())?;
    let file_name = if is_installer {
        format!("Catholic-Lyrics-Setup-{}.exe", info.version)
    } else {
        "catholic-lyrics-update.exe".to_string()
    };
    let dest = std::env::temp_dir().join(file_name);
    let response = agent()
        .get(url)
        .set("User-Agent", USER_AGENT)
        .call()
        .map_err(|err| http_error("Não foi possível baixar a atualização", err))?;
    let mut bytes = Vec::new();
    response
        .into_reader()
        .take(256 * 1024 * 1024)
        .read_to_end(&mut bytes)
        .map_err(|err| format!("Falha ao baixar a atualização: {err}"))?;
    std::fs::write(&dest, &bytes).map_err(|err| format!("Falha ao salvar a atualização: {err}"))?;
    Ok((dest, is_installer))
}

/// Agenda a aplicação da atualização e sai do aplicativo: um script
/// temporário espera o processo encerrar, roda o instalador (ou troca o
/// executável) e reabre o Catholic Lyrics.
#[cfg(windows)]
pub fn launch_update_and_exit(path: &Path, is_installer: bool) -> Result<(), String> {
    let current_exe = std::env::current_exe()
        .map_err(|err| format!("Não foi possível localizar o executável atual: {err}"))?;
    let script =
        std::env::temp_dir().join(format!("catholic-lyrics-update-{}.bat", std::process::id()));
    let body = if is_installer {
        format!(
            "@echo off\r\ntimeout /t 2 /nobreak >nul\r\nstart \"\" /WAIT \"{}\" /SILENT /SUPPRESSMSGBOXES /NORESTART\r\ndel \"%~f0\"\r\n",
            path.display()
        )
    } else {
        format!(
            "@echo off\r\ntimeout /t 2 /nobreak >nul\r\nmove /y \"{}\" \"{}\"\r\nstart \"\" \"{}\"\r\ndel \"%~f0\"\r\n",
            path.display(),
            current_exe.display(),
            current_exe.display()
        )
    };
    std::fs::write(&script, body)
        .map_err(|err| format!("Não foi possível preparar a atualização: {err}"))?;
    let mut cmd = std::process::Command::new("cmd");
    cmd.args(["/C", &script.display().to_string()]);
    {
        use std::os::windows::process::CommandExt;
        const DETACHED_PROCESS: u32 = 0x0000_0008;
        const CREATE_NEW_PROCESS_GROUP: u32 = 0x0000_0200;
        cmd.creation_flags(DETACHED_PROCESS | CREATE_NEW_PROCESS_GROUP);
    }
    cmd.spawn()
        .map_err(|err| format!("Não foi possível iniciar a atualização: {err}"))?;
    std::process::exit(0);
}

#[cfg(not(windows))]
pub fn launch_update_and_exit(path: &Path, _is_installer: bool) -> Result<(), String> {
    Err(format!(
        "Atualização baixada em {}. Instale manualmente a nova versão.",
        path.display()
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn version_comparison_handles_v_prefix_and_missing_parts() {
        assert!(is_newer("1.0.2", "v1.0.3"));
        assert!(is_newer("1.0.2", "1.1.0"));
        assert!(is_newer("1.0.2", "v2"));
        assert!(!is_newer("1.0.2", "v1.0.2"));
        assert!(!is_newer("1.0.2", "v1.0.1"));
        assert!(!is_newer("2.0.0", "v1.9.9"));
        assert_eq!(parse_version("v1.2"), (1, 2, 0));
        assert_eq!(parse_version("1.2.3-rc1"), (1, 2, 3));
    }

    #[test]
    fn parse_release_picks_installer_asset_and_newer_version() {
        let json = r#"{
            "tag_name": "v1.0.3",
            "html_url": "https://github.com/rogerioksa/Catholic-Lyrics/releases/tag/v1.0.3",
            "assets": [
                {"name": "catholic-lyrics.exe", "browser_download_url": "https://x/catholic-lyrics.exe"},
                {"name": "Catholic-Lyrics-Setup-1.0.3.exe", "browser_download_url": "https://x/Catholic-Lyrics-Setup-1.0.3.exe"}
            ]
        }"#;
        let info = parse_release_json(json, "1.0.2")
            .unwrap()
            .expect("1.0.3 é mais nova que 1.0.2");
        assert_eq!(info.version, "1.0.3");
        assert_eq!(
            info.download_source(),
            Some(("https://x/Catholic-Lyrics-Setup-1.0.3.exe", true))
        );

        let same = parse_release_json(json, "1.0.3").unwrap();
        assert!(same.is_none());
    }
}
