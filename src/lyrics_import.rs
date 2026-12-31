//! Importação de letras a partir de um link (Letras, Vagalume e CifraClub).
//!
//! O usuário cola a URL no campo Fonte/artista do item e pede a busca. A
//! requisição roda em thread separada (sem travar a interface). Letras e
//! CifraClub ficam atrás de proteção anti-bot (403) em alguns IPs; nesses
//! casos o erro é mostrado e a colagem manual de texto continua disponível.

use std::io::Read;
use std::time::Duration;

const USER_AGENT: &str = "Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/124.0 Safari/537.36";

/// Letra baixada de um site, pronta para confirmar e aplicar no item.
#[derive(Clone, Debug, PartialEq)]
pub struct FetchedLyrics {
    pub title: String,
    pub artist: String,
    /// Texto da letra, com blocos separados por linha em branco.
    pub lyrics: String,
    /// URL original informada pelo usuário (antes de qualquer reescrita de host).
    pub source_url: String,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LyricsSite {
    Letras,
    Vagalume,
    CifraClub,
}

/// Identifica o site pelo domínio da URL.
pub fn detect_site(url: &str) -> Option<LyricsSite> {
    let url = url.trim().to_lowercase();
    if url.contains("letras.mus.br") || url.contains("letras.com.br") {
        Some(LyricsSite::Letras)
    } else if url.contains("vagalume.com.br") {
        Some(LyricsSite::Vagalume)
    } else if url.contains("cifraclub.com") {
        Some(LyricsSite::CifraClub)
    } else {
        None
    }
}

impl LyricsSite {
    pub fn label(self) -> &'static str {
        match self {
            LyricsSite::Letras => "Letras",
            LyricsSite::Vagalume => "Vagalume",
            LyricsSite::CifraClub => "CifraClub",
        }
    }
}

/// Reescreve o host do Letras para o domínio que responde a clientes simples:
/// `letras.mus.br` retorna 403 (anti-bot), mas o mesmo caminho em
/// `letras.com.br` funciona. Idempotente para `www.` e subdomínio `m.`.
fn rewrite_fetch_url(url: &str) -> String {
    url.replace("www.letras.mus.br", "www.letras.com.br")
        .replace("m.letras.mus.br", "www.letras.com.br")
        .replace("letras.mus.br", "www.letras.com.br")
}

/// Baixa e interpreta a letra da URL (bloqueante — chamar fora da thread de UI).
pub fn fetch_lyrics(url: &str) -> Result<FetchedLyrics, String> {
    fetch_lyrics_with_source(url, url)
}

/// Igual a [`fetch_lyrics`], mas preserva `source_url` (original do usuário)
/// no resultado — usado quando a URL buscada foi resolvida pelo WebView
/// (redirect de ID numérico para slug) ou reescrita de host.
pub fn fetch_lyrics_with_source(
    fetch_url: &str,
    source_url: &str,
) -> Result<FetchedLyrics, String> {
    let fetch_url = fetch_url.trim();
    let site =
        detect_site(fetch_url).or_else(|| detect_site(source_url)).ok_or_else(|| {
            "Link não reconhecido. Use uma URL de letras.mus.br, vagalume.com.br ou cifraclub.com.br."
                .to_string()
        })?;
    let fetch_url = rewrite_fetch_url(fetch_url);

    let agent = ureq::AgentBuilder::new()
        .timeout_connect(Duration::from_secs(10))
        .timeout_read(Duration::from_secs(20))
        .build();
    let response = agent
        .get(&fetch_url)
        .set("User-Agent", USER_AGENT)
        .set("Accept-Language", "pt-BR,pt;q=0.9")
        .call()
        .map_err(|err| match err {
            ureq::Error::Status(403, _) => format!(
                "O site {} recusou o acesso automático (403, proteção anti-bot). Cole a letra manualmente no campo de conteúdo.",
                site.label()
            ),
            ureq::Error::Status(code, _) => {
                format!("O site {} respondeu erro {code}.", site.label())
            }
            other => format!("Não foi possível baixar a letra: {other}"),
        })?;

    let mut bytes = Vec::new();
    response
        .into_reader()
        .take(4 * 1024 * 1024)
        .read_to_end(&mut bytes)
        .map_err(|err| format!("Falha ao ler a página: {err}"))?;
    let html = decode_html_bytes(&bytes);
    parse_lyrics_html(&html, source_url)
}

/// Interpreta o HTML de um site de letras. Função pura (testável offline).
pub fn parse_lyrics_html(html: &str, url: &str) -> Result<FetchedLyrics, String> {
    let site = detect_site(url).ok_or_else(|| "Site não reconhecido para esta URL.".to_string())?;
    let parsed = match site {
        LyricsSite::Letras => parse_letras(html),
        LyricsSite::Vagalume => parse_vagalume(html),
        LyricsSite::CifraClub => parse_cifraclub(html),
    }
    .or_else(|| parse_json_ld(html));

    let (title, artist, lyrics) = parsed.ok_or_else(|| {
        format!(
            "Não encontrei a letra na página do {}. Confira o link ou cole a letra manualmente.",
            site.label()
        )
    })?;
    let lyrics = clean_lyrics_text(&lyrics);
    if title.trim().is_empty() && lyrics.trim().is_empty() {
        return Err(format!(
            "Não encontrei a letra na página do {}.",
            site.label()
        ));
    }
    if crate::library::split_content_blocks(&lyrics).is_empty() {
        return Err(format!(
            "Página do {} não trouxe letra utilizável.",
            site.label()
        ));
    }
    Ok(FetchedLyrics {
        title: title.trim().to_string(),
        artist: artist.trim().to_string(),
        lyrics,
        source_url: url.trim().to_string(),
    })
}

fn parse_letras(html: &str) -> Option<(String, String, String)> {
    // A página de música do Letras embute os dados em um componente Vue:
    // <print-component :lyrics="`...`" :song="`...`" :artist="`...`">
    let lyrics = extract_backtick_attr(html, ":lyrics=")?;
    let title = extract_backtick_attr(html, ":song=").unwrap_or_default();
    let artist = extract_backtick_attr(html, ":artist=").unwrap_or_default();
    Some((decode_entities(&title), decode_entities(&artist), lyrics))
}

fn extract_backtick_attr(html: &str, marker: &str) -> Option<String> {
    let start = html.find(marker)? + marker.len();
    let rest = &html[start..];
    let rest = rest.strip_prefix('"').unwrap_or(rest);
    let rest = rest.strip_prefix('`').unwrap_or(rest);
    let end = rest.find("`\"")?;
    Some(rest[..end].to_string())
}

fn parse_vagalume(html: &str) -> Option<(String, String, String)> {
    let inner = extract_container_inner(html, &["id=lyrics", "id=\"lyrics\""])?;
    let lyrics = strip_tags_preserving_lines(&inner);
    // Título/artista ficam dentro de #lyricContent (o primeiro h1 da página
    // é o nome do artista no cabeçalho); og:title serve de reserva.
    let scoped = match html.find("lyricContent") {
        Some(pos) => &html[pos..],
        None => html,
    };
    let mut title = extract_tag_text(scoped, "h1").unwrap_or_default();
    let artist = extract_tag_text(scoped, "h2").unwrap_or_default();
    if title.is_empty()
        && let Some(og) = meta_content(html, "og:title")
    {
        title = og.split(" - ").next().unwrap_or("").trim().to_string();
    }
    Some((title, artist, lyrics))
}

fn parse_cifraclub(html: &str) -> Option<(String, String, String)> {
    let inner = extract_container_inner(
        html,
        &[
            "id=\"letra\"",
            "id=letra",
            "class=\"letra-box\"",
            "id=\"lyrics\"",
        ],
    )?;
    let lyrics = strip_tags_preserving_lines(&inner);
    let mut title = extract_tag_text(html, "h1").unwrap_or_default();
    if title.is_empty() {
        title = meta_content(html, "og:title").unwrap_or_default();
    }
    // og:title do CifraClub costuma vir como "TÍTULO (LETRA) - ARTISTA".
    let mut artist = meta_content(html, "music:musician").unwrap_or_default();
    if let Some((before, after)) = title.split_once(" - ") {
        if artist.is_empty() {
            artist = after.trim().to_string();
        }
        title = before.trim().to_string();
    }
    for suffix in [" (letra)", " (LETRA)", " (Letra)"] {
        if let Some(stripped) = title.strip_suffix(suffix) {
            title = stripped.trim().to_string();
        }
    }
    Some((title, artist, lyrics))
}

/// Procura dados estruturados (JSON-LD MusicRecording) em qualquer site.
fn parse_json_ld(html: &str) -> Option<(String, String, String)> {
    let mut rest = html;
    while let Some(start) = rest.find("application/ld+json") {
        rest = &rest[start..];
        let open = rest.find('>')?;
        rest = &rest[open + 1..];
        let close = rest.find("</script>")?;
        let json_text = &rest[..close];
        rest = &rest[close..];
        if let Ok(value) = serde_json::from_str::<serde_json::Value>(json_text)
            && let Some(found) = find_music_recording(&value)
        {
            return Some(found);
        }
    }
    None
}

fn find_music_recording(value: &serde_json::Value) -> Option<(String, String, String)> {
    match value {
        serde_json::Value::Object(map) => {
            let lyrics = map.get("lyrics")?.as_str()?;
            let title = map
                .get("name")
                .and_then(|v| v.as_str())
                .unwrap_or_default()
                .to_string();
            let artist = match map.get("byArtist") {
                Some(serde_json::Value::String(s)) => s.clone(),
                Some(serde_json::Value::Object(a)) => a
                    .get("name")
                    .and_then(|v| v.as_str())
                    .unwrap_or_default()
                    .to_string(),
                Some(serde_json::Value::Array(a)) => a
                    .first()
                    .and_then(|v| v.get("name"))
                    .and_then(|v| v.as_str())
                    .unwrap_or_default()
                    .to_string(),
                _ => String::new(),
            };
            Some((title, artist, lyrics.to_string()))
        }
        serde_json::Value::Array(items) => items.iter().find_map(find_music_recording),
        _ => None,
    }
}

/// Extrai o HTML interno do primeiro contêiner pelos marcadores (id/class).
fn extract_container_inner(html: &str, marker_ids: &[&str]) -> Option<String> {
    for marker in marker_ids {
        let Some(pos) = html.find(marker) else {
            continue;
        };
        let Some(open_end) = html[pos..].find('>') else {
            continue;
        };
        let start = pos + open_end + 1;
        let Some(close) = html[start..].find("</div>") else {
            continue;
        };
        return Some(html[start..start + close].to_string());
    }
    None
}

fn extract_tag_text(html: &str, tag: &str) -> Option<String> {
    let open = format!("<{tag}");
    let start = html.find(&open)? + open.len();
    let gt = html[start..].find('>')? + start + 1;
    let close = format!("</{tag}>");
    let end = html[gt..].find(&close)? + gt;
    Some(decode_entities(&strip_tags_preserving_lines(
        &html[gt..end],
    )))
}

fn meta_content(html: &str, property: &str) -> Option<String> {
    // Procura name=/property=... content="..." nas duas ordens.
    for needle in [
        format!("property=\"{property}\" content=\""),
        format!("property='{property}' content='"),
        format!("name=\"{property}\" content=\""),
    ] {
        if let Some(pos) = html.find(&needle) {
            let rest = &html[pos + needle.len()..];
            if let Some(end) = rest.find('"').or_else(|| rest.find('\'')) {
                return Some(decode_entities(&rest[..end]));
            }
        }
    }
    None
}

/// Remove tags mantendo quebras: <br> e fim de <p> viram nova linha; fim de
/// parágrafo (<\/p>) vira linha em branco (novo bloco).
fn strip_tags_preserving_lines(html: &str) -> String {
    let mut out = String::with_capacity(html.len());
    let mut chars = html.chars().peekable();
    while let Some(ch) = chars.next() {
        if ch == '<' {
            let mut tag = String::new();
            for next in chars.by_ref() {
                if next == '>' {
                    break;
                }
                tag.push(next);
            }
            let tag = tag.trim().to_lowercase();
            if tag.starts_with("br") {
                out.push('\n');
            } else if tag == "/p" {
                out.push_str("\n\n");
            } else if tag.starts_with('p') || tag.starts_with("/div") {
                out.push('\n');
            }
        } else {
            out.push(ch);
        }
    }
    out
}

/// Limpa o texto da letra: entidades, espaços finais, no máximo uma linha
/// em branco entre blocos.
fn clean_lyrics_text(text: &str) -> String {
    let decoded = decode_entities(text);
    let normalized = decoded.replace("\r\n", "\n").replace('\r', "\n");
    let mut lines: Vec<&str> = Vec::new();
    let mut blank_run = 0usize;
    for line in normalized.lines() {
        let trimmed = line.trim_end();
        if trimmed.trim().is_empty() {
            blank_run += 1;
            if blank_run <= 1 && !lines.is_empty() {
                lines.push("");
            }
        } else {
            blank_run = 0;
            lines.push(trimmed);
        }
    }
    while lines.last().is_some_and(|l| l.is_empty()) {
        lines.pop();
    }
    lines.join("\n").trim().to_string()
}

pub fn decode_entities(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut rest = text;
    while let Some(pos) = rest.find('&') {
        out.push_str(&rest[..pos]);
        rest = &rest[pos..];
        let Some(semi) = rest.find(';') else {
            out.push_str(rest);
            return out;
        };
        let entity = &rest[1..semi];
        let decoded: Option<String> = match entity {
            "amp" => Some("&".to_string()),
            "lt" => Some("<".to_string()),
            "gt" => Some(">".to_string()),
            "quot" => Some("\"".to_string()),
            "apos" => Some("'".to_string()),
            "nbsp" => Some(" ".to_string()),
            _ if entity.starts_with("#x") || entity.starts_with("#X") => {
                u32::from_str_radix(&entity[2..], 16)
                    .ok()
                    .and_then(char::from_u32)
                    .map(|c| c.to_string())
            }
            _ if entity.starts_with('#') => entity[1..]
                .parse::<u32>()
                .ok()
                .and_then(char::from_u32)
                .map(|c| c.to_string()),
            _ => None,
        };
        match decoded {
            Some(text) => {
                out.push_str(&text);
                rest = &rest[semi + 1..];
            }
            None => {
                out.push('&');
                rest = &rest[1..];
            }
        }
    }
    out.push_str(rest);
    out
}

/// Decodifica os bytes da página: UTF-8 quando válido; senão Windows-1252
/// (muitos sites de letra servem acentos em Latin-1 apesar do meta charset).
fn decode_html_bytes(bytes: &[u8]) -> String {
    if let Ok(text) = std::str::from_utf8(bytes) {
        return text.to_string();
    }
    bytes.iter().map(|&b| decode_cp1252_byte(b)).collect()
}

fn decode_cp1252_byte(b: u8) -> char {
    match b {
        0x80 => '\u{20AC}',
        0x82 => '\u{201A}',
        0x83 => '\u{0192}',
        0x84 => '\u{201E}',
        0x85 => '\u{2026}',
        0x86 => '\u{2020}',
        0x87 => '\u{2021}',
        0x88 => '\u{02C6}',
        0x89 => '\u{2030}',
        0x8A => '\u{0160}',
        0x8B => '\u{2039}',
        0x8C => '\u{0152}',
        0x8E => '\u{017D}',
        0x91 => '\u{2018}',
        0x92 => '\u{2019}',
        0x93 => '\u{201C}',
        0x94 => '\u{201D}',
        0x95 => '\u{2022}',
        0x96 => '\u{2013}',
        0x97 => '\u{2014}',
        0x98 => '\u{02DC}',
        0x99 => '\u{2122}',
        0x9A => '\u{0161}',
        0x9B => '\u{203A}',
        0x9C => '\u{0153}',
        0x9E => '\u{017E}',
        0x9F => '\u{0178}',
        _ => b as char,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn detect_sites_by_domain() {
        assert_eq!(
            detect_site("https://www.letras.mus.br/catolicas/1169040/"),
            Some(LyricsSite::Letras)
        );
        assert_eq!(
            detect_site("https://www.letras.com.br/catolicas/gloria/"),
            Some(LyricsSite::Letras)
        );
        assert_eq!(
            detect_site("https://www.vagalume.com.br/eliane-ribeiro/ao-teu-encontro.html"),
            Some(LyricsSite::Vagalume)
        );
        assert_eq!(
            detect_site("https://www.cifraclub.com.br/catolicas/a-barca/letra/"),
            Some(LyricsSite::CifraClub)
        );
        assert_eq!(detect_site("https://exemplo.com/letra"), None);
    }

    #[test]
    fn parse_vagalume_fixture() {
        let html = r#"<html><head><title>Ao Teu Encontro - Eliane Ribeiro - VAGALUME</title></head><body>
            <div class=col1-2 id=lyricContent><h1>Ao Teu Encontro</h1><h2><a href=/eliane-ribeiro/>Eliane Ribeiro</a></h2><br>
            <div id=lyrics data-plugin=googleTranslate>O meu coração tem sede de amar<br>Venho ao teu encontro.<br><br>Meu Deus, eu creio e adoro</div>
            </div></body></html>"#;
        let fetched = parse_lyrics_html(
            html,
            "https://www.vagalume.com.br/eliane-ribeiro/ao-teu-encontro.html",
        )
        .unwrap();
        assert_eq!(fetched.title, "Ao Teu Encontro");
        assert_eq!(fetched.artist, "Eliane Ribeiro");
        assert_eq!(
            fetched.lyrics,
            "O meu coração tem sede de amar\nVenho ao teu encontro.\n\nMeu Deus, eu creio e adoro"
        );
    }

    #[test]
    fn parse_letras_fixture() {
        let html = "<html><body><print-component\n        :lyrics=\"`Glória a Deus nas alturas\nE paz na terra aos homens\n\nSenhor Deus, Rei dos céus`\"\n        :song=\"`Gloria a Deus Nas Alturas`\"\n        :artist=\"`Católicas`\"\n      ></print-component></body></html>";
        let fetched = parse_lyrics_html(
            html,
            "https://www.letras.mus.br/catolicas/gloria-a-deus-nas-alturas/",
        )
        .unwrap();
        assert_eq!(fetched.title, "Gloria a Deus Nas Alturas");
        assert_eq!(fetched.artist, "Católicas");
        assert!(fetched.lyrics.contains("E paz na terra aos homens"));
        assert_eq!(
            crate::library::split_content_blocks(&fetched.lyrics).len(),
            2
        );
        assert_eq!(
            fetched.source_url,
            "https://www.letras.mus.br/catolicas/gloria-a-deus-nas-alturas/"
        );
    }

    #[test]
    fn parse_cifraclub_fixture() {
        let html = r#"<html><head><meta property="og:title" content="A Barba (letra) - Artista X"></head><body>
            <h1>A Barca</h1><div id="letra"><p>Tu te abeiraste da praia<br>Não buscaste nem sábios</p><p>Somente queres que eu te siga</p></div>
            </body></html>"#;
        let fetched = parse_lyrics_html(
            html,
            "https://www.cifraclub.com.br/catolicas/a-barca/letra/",
        )
        .unwrap();
        assert_eq!(fetched.title, "A Barca");
        assert!(fetched.lyrics.contains("Tu te abeiraste da praia"));
        assert_eq!(
            crate::library::split_content_blocks(&fetched.lyrics).len(),
            2
        );
    }

    #[test]
    fn parse_json_ld_fallback_and_entities() {
        let html = r#"<script type="application/ld+json">{"@type":"MusicRecording","name":"T &amp; T","byArtist":{"name":"Banda"},"lyrics":"Linha &quot;um&quot;\n\nLinha dois"}</script>"#;
        let fetched = parse_lyrics_html(html, "https://www.vagalume.com.br/banda/t.html").unwrap();
        assert_eq!(fetched.title, "T &amp; T");
        assert_eq!(fetched.lyrics, "Linha \"um\"\n\nLinha dois");
    }

    #[test]
    fn decode_entities_and_cp1252() {
        assert_eq!(decode_entities("S&atilde;o &amp; &#233;"), "S&atilde;o & é");
        assert_eq!(decode_html_bytes(&[0x43, 0xE3, 0x6F]), "Cão");
        assert_eq!(decode_html_bytes("Glória".as_bytes()), "Glória");
    }

    #[test]
    fn parse_rejects_page_without_lyrics() {
        let err = parse_lyrics_html(
            "<html><body>Access Denied</body></html>",
            "https://www.cifraclub.com.br/x/letra/",
        )
        .unwrap_err();
        assert!(err.contains("Não encontrei"), "{err}");
    }
}
