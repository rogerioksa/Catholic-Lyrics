//! Persistência: leitura/gravação de arquivos JSON, diálogos de arquivo e
//! exportação de uma apresentação como página HTML autossuficiente.

use std::path::{Path, PathBuf};

use crate::model::{Presentation, SCHEMA_VERSION, SlideKind};
use crate::theme::hex;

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

/// Escolhe onde salvar o HTML exportado.
pub fn save_html_dialog(default_name: &str) -> Option<PathBuf> {
    rfd::FileDialog::new()
        .add_filter("Página HTML", &["html", "htm"])
        .set_title("Exportar apresentação como HTML")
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

/// Escapa caracteres especiais para inserção segura em HTML.
pub fn html_escape(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for ch in text.chars() {
        match ch {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            '\'' => out.push_str("&#39;"),
            _ => out.push(ch),
        }
    }
    out
}

const HTML_TEMPLATE: &str = r#"<!DOCTYPE html>
<html lang="pt-BR">
<head>
<meta charset="utf-8">
<meta name="viewport" content="width=device-width, initial-scale=1">
<title>__TITLE__</title>
<link rel="icon" type="image/svg+xml" href="__FAVICON__">
<style>
  :root {
    --bg: __BG__;
    --title: __TITLE_COLOR__;
    --body: __BODY_COLOR__;
    --accent: __ACCENT__;
    --muted: __MUTED__;
  }
  * { box-sizing: border-box; }
  html, body { margin: 0; height: 100%; background: #000; overflow: hidden; font-family: "Segoe UI", system-ui, -apple-system, sans-serif; }
  body.blackout .slide { visibility: hidden; }
  body.blackout { background: #000; }
  .slide {
    display: none;
    position: absolute;
    inset: 0;
    padding: 6vh 7vw 8vh 8vw;
    background: var(--bg);
    color: var(--body);
    border-left: 1.1vw solid var(--accent);
    flex-direction: column;
    overflow: hidden;
  }
  .slide.active { display: flex; }
  .slide h1 {
    color: var(--title);
    font-size: clamp(26px, 5vw, 96px);
    line-height: 1.08;
    font-weight: 700;
    margin: 0 0 1.5vh 0;
    padding-bottom: 2vh;
    border-bottom: 0.5vh solid var(--accent);
    width: fit-content;
    max-width: 100%;
  }
  .slide p {
    font-size: clamp(16px, 2.5vw, 46px);
    line-height: 1.35;
    margin: 0 0 1.1vh 0;
  }
  .option {
    font-size: clamp(16px, 2.5vw, 46px);
    line-height: 1.3;
    margin: 1.2vh 0;
    padding: 1.6vh 2vw;
    border: 0.35vh solid transparent;
    border-radius: 14px;
    cursor: pointer;
  }
  .option:hover { border-color: var(--accent); }
  .option.selected {
    border-color: var(--accent);
    background: color-mix(in srgb, var(--accent) 22%, transparent);
    color: var(--title);
  }
  .footer {
    margin-top: auto;
    text-align: right;
    font-size: clamp(10px, 1.1vw, 18px);
    color: var(--muted);
  }
  #hint {
    position: fixed;
    left: 12px;
    bottom: 10px;
    color: #ffffff55;
    font: 12px/1.4 monospace;
    pointer-events: none;
  }
</style>
</head>
<body>
<main id="stage">
__SLIDES__</main>
<div id="hint">← → navegar · F tela cheia · B tela preta · Esc sair da tela cheia</div>
<script>
(function () {
  var slides = Array.prototype.slice.call(document.querySelectorAll('.slide'));
  var index = 0;
  function show(n) {
    if (!slides.length) return;
    index = Math.max(0, Math.min(slides.length - 1, n));
    slides.forEach(function (slide, i) { slide.classList.toggle('active', i === index); });
  }
  document.addEventListener('keydown', function (event) {
    if (event.key === 'ArrowRight' || event.key === 'PageDown' || event.key === ' ') {
      event.preventDefault();
      show(index + 1);
    } else if (event.key === 'ArrowLeft' || event.key === 'PageUp') {
      event.preventDefault();
      show(index - 1);
    } else if (event.key === 'Home') {
      show(0);
    } else if (event.key === 'End') {
      show(slides.length - 1);
    } else if (event.key === 'b' || event.key === 'B') {
      document.body.classList.toggle('blackout');
    } else if (event.key === 'f' || event.key === 'F') {
      if (!document.fullscreenElement) {
        if (document.documentElement.requestFullscreen) document.documentElement.requestFullscreen();
      } else if (document.exitFullscreen) {
        document.exitFullscreen();
      }
    }
  });
  document.querySelectorAll('[data-select]').forEach(function (el) {
    el.addEventListener('click', function () {
      var slide = el.closest('.slide');
      slide.querySelectorAll('.option').forEach(function (other) { other.classList.remove('selected'); });
      el.classList.add('selected');
    });
  });
  show(0);
})();
</script>
</body>
</html>
"#;

/// Gera uma página HTML autossuficiente com a apresentação (navegação por setas).
pub fn export_html(presentation: &Presentation) -> String {
    let palette = presentation.theme.palette();
    let raw_title = presentation.title.trim();
    let title = if raw_title.is_empty() {
        "Apresentação"
    } else {
        raw_title
    };
    let total = presentation.slides.len().max(1);

    let mut slides_html = String::new();
    if presentation.slides.is_empty() {
        slides_html
            .push_str("<section class=\"slide active\">\n  <h1>Nenhum slide</h1>\n</section>\n");
    }
    for (index, slide) in presentation.slides.iter().enumerate() {
        let active = if index == 0 { " active" } else { "" };
        slides_html.push_str(&format!(
            "<section class=\"slide{active}\" data-index=\"{index}\">\n"
        ));
        let slide_title = slide.title.trim();
        if !slide_title.is_empty() {
            slides_html.push_str(&format!("  <h1>{}</h1>\n", html_escape(slide_title)));
        }
        match slide.kind {
            SlideKind::Normal => {
                for line in slide.body.lines() {
                    let line = line.trim();
                    if !line.is_empty() {
                        slides_html.push_str(&format!("  <p>{}</p>\n", html_escape(line)));
                    }
                }
            }
            SlideKind::Choice => {
                for option in slide.options.iter() {
                    let option = option.trim();
                    if !option.is_empty() {
                        slides_html.push_str(&format!(
                            "  <div class=\"option\" data-select>{}</div>\n",
                            html_escape(option)
                        ));
                    }
                }
            }
        }
        slides_html.push_str(&format!(
            "  <div class=\"footer\">{}/{}</div>\n</section>\n",
            index + 1,
            total
        ));
    }

    HTML_TEMPLATE
        .replace("__TITLE__", &html_escape(title))
        .replace(
            "__FAVICON__",
            &svg_data_uri(include_str!("../assets/brand/favicon.svg")),
        )
        .replace("__BG__", &hex(palette.bg))
        .replace("__TITLE_COLOR__", &hex(palette.title))
        .replace("__BODY_COLOR__", &hex(palette.body))
        .replace("__ACCENT__", &hex(palette.accent))
        .replace("__MUTED__", &hex(palette.muted))
        .replace("__SLIDES__", &slides_html)
}

fn svg_data_uri(svg: &str) -> String {
    let mut uri = String::from("data:image/svg+xml,");
    for byte in svg.bytes() {
        if byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'_' | b'.' | b'~') {
            uri.push(char::from(byte));
        } else {
            uri.push_str(&format!("%{byte:02X}"));
        }
    }
    uri
}

/// Grava a exportação HTML em disco.
pub fn write_html(path: &Path, presentation: &Presentation) -> Result<(), String> {
    let html = export_html(presentation);
    std::fs::write(path, html)
        .map_err(|err| format!("Não foi possível salvar “{}”: {err}", path.display()))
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
    fn html_contains_slides_and_theme_colors() {
        let html = export_html(&Presentation::demo());
        assert!(html.starts_with("<!DOCTYPE html>"));
        assert!(html.contains("Bem-vindo ao Catholic Lyrics"));
        assert!(html.contains("Qual é o seu estilo de apresentação?"));
        assert!(html.contains("--bg: #0f172a;"));
        assert!(html.contains("--accent: #f59e0b;"));
        assert!(html.contains("data-select"));
        assert!(html.contains("6/6"));
        assert!(html.contains("show(0);"));
        assert!(html.contains("rel=\"icon\" type=\"image/svg+xml\""));
        assert!(html.contains("data:image/svg+xml,%3Csvg"));
        assert!(!html.contains("__FAVICON__"));
    }

    #[test]
    fn html_escapes_user_content() {
        let mut p = Presentation::new_empty();
        p.title = "<script>alert('x')</script>".into();
        p.slides[0].title = "5 < 10 & 10 > 5".into();
        p.slides[0].body = "\"aspas\" e 'simples'".into();
        let html = export_html(&p);
        assert!(!html.contains("<script>alert('x')</script>"));
        assert!(html.contains("&lt;script&gt;alert(&#39;x&#39;)&lt;/script&gt;"));
        assert!(html.contains("5 &lt; 10 &amp; 10 &gt; 5"));
        assert!(html.contains("&quot;aspas&quot; e &#39;simples&#39;"));
    }

    #[test]
    fn html_handles_empty_presentation() {
        let p = Presentation::default();
        let html = export_html(&p);
        assert!(html.contains("Nenhum slide"));
        assert!(html.contains("<title>Apresentação</title>"));
    }

    #[test]
    fn write_html_creates_file() {
        let path = temp_file("export");
        write_html(&path, &Presentation::demo()).unwrap();
        let content = std::fs::read_to_string(&path).unwrap();
        assert!(content.contains("<!DOCTYPE html>"));
        let _ = std::fs::remove_file(&path);
    }

    #[test]
    fn html_escape_covers_special_chars() {
        assert_eq!(
            html_escape("<a href=\"x\">&'</a>"),
            "&lt;a href=&quot;x&quot;&gt;&amp;&#39;&lt;/a&gt;"
        );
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
