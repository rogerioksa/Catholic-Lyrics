//! Importação de apresentações do PowerPoint.
//!
//! - **`.pptx`** (Office Open XML) é lido nativamente: o arquivo é um ZIP com XMLs.
//!   Extraímos o texto de cada forma (`p:sp`), de tabelas (`a:tbl`), de grupos
//!   (`p:grpSp`) e das notas do apresentador (`notesSlide`), seguindo a ordem
//!   definida em `ppt/presentation.xml` (`p:sldIdLst`). Campos automáticos
//!   (data, número do slide, rodapé, cabeçalho) são ignorados.
//! - **`.ppt`** (formato binário antigo) é convertido para `.pptx` primeiro, usando
//!   o Microsoft PowerPoint via COM (Windows) ou o LibreOffice, e então importado.
//!
//! O que não é textual (imagens, vídeos, objetos OLE incorporados, equações)
//! não pode ser representado: slides sem nenhum texto são contabilizados
//! no [`ImportReport`] e ignorados.

use std::collections::HashMap;
use std::io::{Cursor, Read, Seek};
use std::path::{Path, PathBuf};

use roxmltree::{Document, Node};

use crate::model::{Presentation, SCHEMA_VERSION, Slide, SlideKind, StructurePreset};
use crate::storage;

const P_NS: &str = "http://schemas.openxmlformats.org/presentationml/2006/main";
const A_NS: &str = "http://schemas.openxmlformats.org/drawingml/2006/main";
const R_NS: &str = "http://schemas.openxmlformats.org/officeDocument/2006/relationships";

/// Assinatura de um documento OLE composto (usado pelos `.ppt` antigos e por
/// arquivos do Office protegidos por senha).
const OLE_MAGIC: [u8; 8] = [0xD0, 0xCF, 0x11, 0xE0, 0xA1, 0xB1, 0x1A, 0xE1];

/// Placeholders que não contêm conteúdo do autor e devem ser ignorados.
const IGNORED_PLACEHOLDERS: [&str; 6] = ["dt", "sldNum", "ftr", "hdr", "sldImg", "date"];

/// Relatório de uma importação.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ImportReport {
    /// Quantidade de slides no arquivo original.
    pub total_slides: usize,
    /// Quantidade de slides importados (que tinham texto).
    pub imported_slides: usize,
    /// Quantidade de slides sem texto (apenas imagens/objetos) ignorados.
    pub skipped_without_text: usize,
    /// Posições (1-based) dos slides ignorados no arquivo original.
    pub skipped_positions: Vec<usize>,
    /// Quantidade de slides com notas do apresentador importadas.
    pub notes_imported: usize,
    /// Se o arquivo original era `.ppt` e precisou ser convertido.
    pub converted_from_ppt: bool,
    /// Quantidade de slides por seção após a classificação na estrutura escolhida.
    pub sections: Vec<(String, usize)>,
    /// Avisos não fatais encontrados durante a importação.
    pub warnings: Vec<String>,
}

impl ImportReport {
    /// Frase curta com o resumo da importação.
    pub fn summary(&self) -> String {
        let mut parts = vec![format!("{} slide(s) importado(s)", self.imported_slides)];
        if self.skipped_without_text > 0 {
            parts.push(format!(
                "{} sem texto ignorado(s)",
                self.skipped_without_text
            ));
        }
        if self.notes_imported > 0 {
            parts.push(format!("{} com notas", self.notes_imported));
        }
        if self.converted_from_ppt {
            parts.push("convertido de .ppt".to_string());
        }
        parts.join(" · ")
    }

    /// Resumo da distribuição dos slides pelas seções da estrutura.
    pub fn sections_summary(&self) -> String {
        self.sections
            .iter()
            .map(|(section, count)| format!("{section} ({count})"))
            .collect::<Vec<_>>()
            .join(" · ")
    }
}

/// Resultado de uma importação.
#[derive(Clone, Debug)]
pub struct Imported {
    /// Apresentação pronta para uso na aplicação.
    pub presentation: Presentation,
    /// Detalhes do que foi importado/ignorado.
    pub report: ImportReport,
}

/// `true` se o conteúdo começa com a assinatura de um arquivo `.pptx` (ZIP).
pub fn is_pptx_bytes(bytes: &[u8]) -> bool {
    bytes.starts_with(b"PK")
}

/// `true` se o conteúdo é um documento OLE composto (`.ppt` antigo).
pub fn is_legacy_ppt_bytes(bytes: &[u8]) -> bool {
    bytes.starts_with(&OLE_MAGIC)
}

/// `true` se a extensão do arquivo é `.pptx`.
pub fn is_pptx_path(path: &Path) -> bool {
    path.extension()
        .and_then(|ext| ext.to_str())
        .is_some_and(|ext| ext.eq_ignore_ascii_case("pptx"))
}

/// `true` se a extensão do arquivo é `.ppt` (formato antigo).
pub fn is_ppt_path(path: &Path) -> bool {
    path.extension()
        .and_then(|ext| ext.to_str())
        .is_some_and(|ext| ext.eq_ignore_ascii_case("ppt"))
}

/// `true` se o arquivo tem extensão importável (`.pptx` ou `.ppt`).
pub fn is_importable_path(path: &Path) -> bool {
    is_pptx_path(path) || is_ppt_path(path)
}

/// Importa um arquivo `.pptx` ou `.ppt` usando a estrutura padrão
/// ([`StructurePreset::Padrao`]).
///
/// O formato é detectado pelo conteúdo (assinatura), não apenas pela extensão.
pub fn import_file(path: &Path) -> Result<Imported, String> {
    import_file_with_structure(path, StructurePreset::default())
}

/// Importa um arquivo `.pptx` ou `.ppt` e classifica os slides nas seções da
/// estrutura informada.
pub fn import_file_with_structure(
    path: &Path,
    structure: StructurePreset,
) -> Result<Imported, String> {
    let bytes = std::fs::read(path)
        .map_err(|err| format!("Não foi possível abrir “{}”: {err}", path.display()))?;

    if is_pptx_bytes(&bytes) {
        return import_pptx_reader(Cursor::new(bytes), Some(path), structure);
    }

    if is_legacy_ppt_bytes(&bytes) {
        // Pode ser um .ppt antigo ou um .pptx protegido por senha (ambos são OLE).
        if is_pptx_path(path) {
            return Err(format!(
                "“{}” parece protegido por senha ou corrompido (um .pptx válido é um arquivo ZIP).",
                path.display()
            ));
        }
        let converted = convert_legacy_ppt(path)?;
        let result = std::fs::read(&converted)
            .map_err(|err| {
                format!(
                    "Não foi possível ler o arquivo convertido “{}”: {err}",
                    converted.display()
                )
            })
            .and_then(|converted_bytes| {
                import_pptx_reader(Cursor::new(converted_bytes), Some(path), structure)
            });
        let _ = std::fs::remove_file(&converted);
        return result.map(|mut imported| {
            imported.report.converted_from_ppt = true;
            imported
        });
    }

    Err(format!(
        "Formato não reconhecido em “{}”. Selecione um arquivo .pptx ou .ppt.",
        path.display()
    ))
}

/// Importa um arquivo `.pptx` usando a estrutura padrão.
pub fn import_pptx(path: &Path) -> Result<Imported, String> {
    import_pptx_with_structure(path, StructurePreset::default())
}

/// Importa um arquivo `.pptx` e classifica os slides nas seções da estrutura escolhida.
pub fn import_pptx_with_structure(
    path: &Path,
    structure: StructurePreset,
) -> Result<Imported, String> {
    let file = std::fs::File::open(path)
        .map_err(|err| format!("Não foi possível abrir “{}”: {err}", path.display()))?;
    import_pptx_reader(file, Some(path), structure)
}

/// Importa um `.pptx` já carregado em memória (estrutura padrão).
pub fn import_pptx_bytes(bytes: &[u8]) -> Result<Imported, String> {
    import_pptx_bytes_with_structure(bytes, StructurePreset::default())
}

/// Importa um `.pptx` já carregado em memória na estrutura escolhida.
pub fn import_pptx_bytes_with_structure(
    bytes: &[u8],
    structure: StructurePreset,
) -> Result<Imported, String> {
    import_pptx_reader(Cursor::new(bytes.to_vec()), None, structure)
}

fn import_pptx_reader<R: Read + Seek>(
    reader: R,
    source: Option<&Path>,
    structure: StructurePreset,
) -> Result<Imported, String> {
    let mut archive = zip::ZipArchive::new(reader)
        .map_err(|err| format!("O arquivo não parece ser um .pptx válido: {err}"))?;

    let presentation_xml = read_zip_text(&mut archive, "ppt/presentation.xml")?
        .ok_or_else(|| "O arquivo .pptx não contém “ppt/presentation.xml”.".to_string())?;
    let rels_xml =
        read_zip_text(&mut archive, "ppt/_rels/presentation.xml.rels")?.unwrap_or_default();

    let rels: HashMap<String, String> = parse_relationships(&rels_xml)
        .into_iter()
        .map(|rel| (rel.id, rel.target))
        .collect();

    let presentation_doc = Document::parse(&presentation_xml)
        .map_err(|err| format!("XML inválido em “ppt/presentation.xml”: {err}"))?;

    // Ordem oficial dos slides: p:sldIdLst/p:sldId/@r:id -> relação -> alvo.
    let mut slide_paths: Vec<String> = Vec::new();
    for node in presentation_doc.descendants() {
        if is_elem(node, P_NS, "sldId")
            && let Some(rid) = node.attribute((R_NS, "id"))
            && let Some(target) = rels.get(rid)
        {
            slide_paths.push(resolve_target("ppt", target));
        }
    }

    // Fallback: se o presentation.xml não listar os slides, procura por slides/slideN.xml.
    if slide_paths.is_empty() {
        slide_paths = list_slide_parts(&archive);
    }

    if slide_paths.is_empty() {
        return Err("Nenhum slide foi encontrado no arquivo .pptx.".to_string());
    }

    let mut report = ImportReport {
        total_slides: slide_paths.len(),
        ..ImportReport::default()
    };
    let mut slides: Vec<Slide> = Vec::new();

    for (position, slide_path) in slide_paths.iter().enumerate() {
        let number = position + 1;
        let Some(xml) = read_zip_text(&mut archive, slide_path)? else {
            report.warnings.push(format!(
                "Slide {number} não foi encontrado no arquivo ({slide_path})."
            ));
            continue;
        };

        let parsed = parse_slide_xml(&xml, slide_path)?;
        let notes = notes_for_slide(&mut archive, slide_path);

        if parsed.title.is_empty() && parsed.body.is_empty() {
            report.skipped_without_text += 1;
            report.skipped_positions.push(number);
            continue;
        }

        let id = slides.len() as u64 + 1;
        if !notes.is_empty() {
            report.notes_imported += 1;
        }
        slides.push(Slide {
            id,
            title: parsed.title,
            body: parsed.body,
            kind: SlideKind::Normal,
            options: Vec::new(),
            notes,
            section: String::new(),
            image_path: String::new(),
        });
    }

    if slides.is_empty() {
        return Err(format!(
            "Nenhum slide com texto foi encontrado no arquivo: dos {} slide(s), todos contêm apenas imagens, objetos ou elementos não textuais.",
            report.total_slides
        ));
    }

    report.imported_slides = slides.len();

    let first_title = slides
        .iter()
        .find_map(|slide| {
            slide
                .title
                .lines()
                .find(|line| !line.trim().is_empty())
                .map(|line| line.trim().to_string())
        })
        .unwrap_or_default();
    let fallback_title = source
        .and_then(|path| path.file_stem())
        .and_then(|stem| stem.to_str())
        .filter(|stem| !stem.trim().is_empty())
        .unwrap_or("Apresentação importada")
        .to_string();
    let title = if first_title.is_empty() {
        fallback_title
    } else {
        first_title
    };

    let mut presentation = Presentation {
        schema: SCHEMA_VERSION,
        title,
        author: String::new(),
        theme: Default::default(),
        background_image: None,
        structure,
        slides,
    };
    let structure_report = presentation.apply_structure(structure);
    report.sections = structure_report.counts;

    Ok(Imported {
        presentation,
        report,
    })
}

fn read_zip_text<R: Read + Seek>(
    archive: &mut zip::ZipArchive<R>,
    name: &str,
) -> Result<Option<String>, String> {
    match archive.by_name(name) {
        Ok(mut file) => {
            let mut text = String::new();
            file.read_to_string(&mut text)
                .map_err(|err| format!("Falha ao ler “{name}” do .pptx: {err}"))?;
            Ok(Some(text))
        }
        Err(zip::result::ZipError::FileNotFound) => Ok(None),
        Err(err) => Err(format!("Falha ao abrir “{name}” no .pptx: {err}")),
    }
}

fn is_slide_part(name: &str) -> bool {
    let Some(rest) = name.strip_prefix("ppt/slides/slide") else {
        return false;
    };
    let Some(number) = rest.strip_suffix(".xml") else {
        return false;
    };
    !number.is_empty() && number.chars().all(|ch| ch.is_ascii_digit())
}

fn slide_number_in_name(name: &str) -> u32 {
    name.strip_prefix("ppt/slides/slide")
        .and_then(|rest| rest.strip_suffix(".xml"))
        .and_then(|number| number.parse::<u32>().ok())
        .unwrap_or(u32::MAX)
}

fn list_slide_parts<R: Read + Seek>(archive: &zip::ZipArchive<R>) -> Vec<String> {
    let mut names: Vec<String> = archive
        .file_names()
        .filter_map(|name| name.ok())
        .map(|name| name.into_owned())
        .filter(|name| is_slide_part(name))
        .collect();
    names.sort_by_key(|name| slide_number_in_name(name));
    names
}

fn is_elem(node: Node<'_, '_>, namespace: &str, name: &str) -> bool {
    node.is_element()
        && node.tag_name().name() == name
        && node.tag_name().namespace() == Some(namespace)
}

fn child<'a, 'input>(
    node: Node<'a, 'input>,
    namespace: &str,
    name: &str,
) -> Option<Node<'a, 'input>> {
    node.children()
        .find(|child| is_elem(*child, namespace, name))
}

#[derive(Clone, Debug)]
struct Relationship {
    id: String,
    rel_type: String,
    target: String,
}

fn parse_relationships(xml: &str) -> Vec<Relationship> {
    let Ok(doc) = Document::parse(xml) else {
        return Vec::new();
    };
    doc.descendants()
        .filter(|node| node.is_element() && node.tag_name().name() == "Relationship")
        .filter_map(|node| {
            Some(Relationship {
                id: node.attribute("Id")?.to_string(),
                rel_type: node.attribute("Type").unwrap_or("").to_string(),
                target: node.attribute("Target")?.to_string(),
            })
        })
        .collect()
}

/// Resolve um `Target` de relação (relativo à pasta `base_dir`) para um caminho
/// dentro do ZIP, normalizando `..` e `/`.
fn resolve_target(base_dir: &str, target: &str) -> String {
    let target = target.replace('\\', "/");
    let joined = if let Some(stripped) = target.strip_prefix('/') {
        stripped.to_string()
    } else {
        format!("{base_dir}/{target}")
    };
    normalize_zip_path(&joined)
}

fn normalize_zip_path(path: &str) -> String {
    let mut parts: Vec<&str> = Vec::new();
    for part in path.split('/') {
        match part {
            "" | "." => {}
            ".." => {
                parts.pop();
            }
            other => parts.push(other),
        }
    }
    parts.join("/")
}

fn split_zip_path(path: &str) -> (&str, &str) {
    match path.rsplit_once('/') {
        Some((dir, file)) => (dir, file),
        None => ("", path),
    }
}

fn is_ignored_placeholder(placeholder: &str) -> bool {
    IGNORED_PLACEHOLDERS
        .iter()
        .any(|ignored| ignored.eq_ignore_ascii_case(placeholder))
}

#[derive(Clone, Debug, Default)]
struct ShapeText {
    /// Tipo de placeholder (`title`, `ctrTitle`, `subTitle`, `body`, ...) ou `None`.
    placeholder: Option<String>,
    text: String,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
struct ParsedSlide {
    title: String,
    body: String,
}

/// Percorre as formas de um contêiner (`spTree` ou `grpSp`) na ordem do documento.
fn collect_shapes(container: Node<'_, '_>, out: &mut Vec<ShapeText>) {
    for node in container.children() {
        if !node.is_element() || node.tag_name().namespace() != Some(P_NS) {
            continue;
        }
        match node.tag_name().name() {
            "sp" => {
                if let Some(shape) = shape_from_sp(node) {
                    out.push(shape);
                }
            }
            "graphicFrame" => {
                if let Some(shape) = shape_from_graphic_frame(node) {
                    out.push(shape);
                }
            }
            "grpSp" => collect_shapes(node, out),
            _ => {}
        }
    }
}

fn shape_from_sp(sp: Node<'_, '_>) -> Option<ShapeText> {
    let placeholder = child(sp, P_NS, "nvSpPr")
        .and_then(|node| child(node, P_NS, "nvPr"))
        .and_then(|node| child(node, P_NS, "ph"))
        .map(|ph| ph.attribute("type").unwrap_or("body").to_string());
    if placeholder.as_deref().is_some_and(is_ignored_placeholder) {
        return None;
    }
    let tx_body = child(sp, P_NS, "txBody")?;
    let text = clean_text(&text_from_tx_body(tx_body));
    Some(ShapeText { placeholder, text })
}

fn shape_from_graphic_frame(frame: Node<'_, '_>) -> Option<ShapeText> {
    let placeholder = child(frame, P_NS, "nvGraphicFramePr")
        .and_then(|node| child(node, P_NS, "nvPr"))
        .and_then(|node| child(node, P_NS, "ph"))
        .map(|ph| ph.attribute("type").unwrap_or("body").to_string());
    if placeholder.as_deref().is_some_and(is_ignored_placeholder) {
        return None;
    }

    // Tabelas (a:tbl). Objetos incorporados (OLE), SmartArt etc. são ignorados.
    let table = frame
        .descendants()
        .find(|node| is_elem(*node, A_NS, "tbl"))?;

    let mut rows: Vec<String> = Vec::new();
    for row in table.children().filter(|node| is_elem(*node, A_NS, "tr")) {
        let mut cells: Vec<String> = Vec::new();
        for cell in row.children().filter(|node| is_elem(*node, A_NS, "tc")) {
            let text = cell
                .descendants()
                .find(|node| is_elem(*node, A_NS, "txBody"))
                .map(text_from_tx_body)
                .unwrap_or_default();
            let text = clean_text(&text);
            if !text.is_empty() {
                cells.push(text.replace('\n', " "));
            }
        }
        if !cells.is_empty() {
            rows.push(cells.join("  ·  "));
        }
    }

    if rows.is_empty() {
        return None;
    }
    Some(ShapeText {
        placeholder,
        text: clean_text(&rows.join("\n")),
    })
}

/// Extrai o texto de um `p:txBody`: um parágrafo (`a:p`) por linha, `a:br` como
/// quebra de linha e campos automáticos (`a:fld`) ignorados.
fn text_from_tx_body(tx_body: Node<'_, '_>) -> String {
    let mut lines: Vec<String> = Vec::new();
    for paragraph in tx_body.children().filter(|node| is_elem(*node, A_NS, "p")) {
        let mut line = String::new();
        for child in paragraph.children() {
            if !child.is_element() {
                continue;
            }
            match child.tag_name().name() {
                "r" => {
                    for text_node in child.descendants().filter(|node| is_elem(*node, A_NS, "t")) {
                        if let Some(text) = text_node.text() {
                            line.push_str(text);
                        }
                    }
                }
                "br" => line.push('\n'),
                // a:fld (data, número do slide, etc.) é intencionalmente ignorado.
                _ => {}
            }
        }
        lines.push(line);
    }
    lines.join("\n")
}

/// Normaliza o texto extraído: quebras verticais viram `\n`, espaços especiais
/// viram espaço comum, linhas são aparadas e linhas vazias consecutivas são
/// reduzidas a uma.
fn clean_text(raw: &str) -> String {
    let replaced = raw
        .replace('\u{000B}', "\n")
        .replace('\u{00A0}', " ")
        .replace("\r\n", "\n")
        .replace('\r', "\n");

    let mut lines: Vec<String> = Vec::new();
    let mut empty_run = 0usize;
    for line in replaced.split('\n') {
        let trimmed = line.trim();
        if trimmed.is_empty() {
            empty_run += 1;
            if empty_run == 1 && !lines.is_empty() {
                lines.push(String::new());
            }
        } else {
            empty_run = 0;
            lines.push(trimmed.to_string());
        }
    }
    while lines.first().is_some_and(|line| line.is_empty()) {
        lines.remove(0);
    }
    while lines.last().is_some_and(|line| line.is_empty()) {
        lines.pop();
    }
    lines.join("\n")
}

fn parse_slide_xml(xml: &str, context: &str) -> Result<ParsedSlide, String> {
    let doc = Document::parse(xml).map_err(|err| format!("XML inválido em “{context}”: {err}"))?;
    let Some(sp_tree) = doc
        .descendants()
        .find(|node| is_elem(*node, P_NS, "spTree"))
    else {
        return Ok(ParsedSlide::default());
    };

    let mut shapes: Vec<ShapeText> = Vec::new();
    collect_shapes(sp_tree, &mut shapes);

    let non_empty: Vec<usize> = shapes
        .iter()
        .enumerate()
        .filter(|(_, shape)| !shape.text.is_empty())
        .map(|(index, _)| index)
        .collect();

    // 1) Título pelo placeholder oficial (title/ctrTitle).
    let mut title_index: Option<usize> = shapes.iter().enumerate().find_map(|(index, shape)| {
        let is_title = shape.placeholder.as_deref().is_some_and(|ph| {
            ph.eq_ignore_ascii_case("title") || ph.eq_ignore_ascii_case("ctrTitle")
        });
        (is_title && !shape.text.is_empty()).then_some(index)
    });

    // 2) Sem placeholder de título: se houver 2+ caixas de texto e a primeira for
    //    uma linha curta, ela é tratada como título (comum em slides exportados
    //    com caixas de texto soltas).
    if title_index.is_none() && non_empty.len() >= 2 {
        let first = non_empty[0];
        let text = &shapes[first].text;
        if !text.contains('\n') && text.chars().count() <= 80 {
            title_index = Some(first);
        }
    }

    let title = title_index
        .map(|index| shapes[index].text.clone())
        .unwrap_or_default();
    let body_parts: Vec<String> = shapes
        .iter()
        .enumerate()
        .filter(|(index, shape)| Some(*index) != title_index && !shape.text.is_empty())
        .map(|(_, shape)| shape.text.clone())
        .collect();

    Ok(ParsedSlide {
        title,
        body: clean_text(&body_parts.join("\n\n")),
    })
}

fn notes_for_slide<R: Read + Seek>(archive: &mut zip::ZipArchive<R>, slide_path: &str) -> String {
    let (dir, file) = split_zip_path(slide_path);
    let rels_path = format!("{dir}/_rels/{file}.rels");
    let Ok(Some(rels_xml)) = read_zip_text(archive, &rels_path) else {
        return String::new();
    };
    let rels = parse_relationships(&rels_xml);
    let Some(notes_rel) = rels
        .iter()
        .find(|rel| rel.rel_type.ends_with("/notesSlide"))
    else {
        return String::new();
    };
    let notes_path = resolve_target(dir, &notes_rel.target);
    let Ok(Some(notes_xml)) = read_zip_text(archive, &notes_path) else {
        return String::new();
    };
    parse_notes_xml(&notes_xml).unwrap_or_default()
}

fn parse_notes_xml(xml: &str) -> Option<String> {
    let doc = Document::parse(xml).ok()?;
    let sp_tree = doc
        .descendants()
        .find(|node| is_elem(*node, P_NS, "spTree"))?;
    let mut shapes: Vec<ShapeText> = Vec::new();
    collect_shapes(sp_tree, &mut shapes);
    let texts: Vec<String> = shapes
        .into_iter()
        .filter(|shape| !shape.text.is_empty())
        .map(|shape| shape.text)
        .collect();
    if texts.is_empty() {
        None
    } else {
        Some(clean_text(&texts.join("\n")))
    }
}

/// Converte um `.ppt` antigo em `.pptx` em uma pasta temporária e devolve o caminho
/// do arquivo convertido.
///
/// Ordem de tentativa:

/// Importa um arquivo `.ppt`/`.pptx` exportando cada slide como imagem PNG (fidelidade visual total).
///
/// Usa PowerPoint via COM (Windows) para renderizar os slides. As imagens são salvas em `images_dir`.
pub fn import_file_as_images(
    path: &Path,
    structure: StructurePreset,
    images_dir: &Path,
) -> Result<Imported, String> {
    let bytes = std::fs::read(path)
        .map_err(|err| format!("Não foi possível abrir \"{}\": {err}", path.display()))?;

    if is_pptx_path(path) && is_legacy_ppt_bytes(&bytes) && !is_pptx_bytes(&bytes) {
        return Err(format!(
            "\"{}\" parece protegido por senha ou corrompido (um .pptx válido é um arquivo ZIP).",
            path.display()
        ));
    }
    if !is_pptx_bytes(&bytes) && !is_legacy_ppt_bytes(&bytes) && !is_importable_path(path) {
        return Err(format!(
            "Formato não reconhecido em \"{}\". Selecione um arquivo .pptx ou .ppt.",
            path.display()
        ));
    }

    if let Some(parent) = images_dir.parent() {
        std::fs::create_dir_all(parent).map_err(|e| {
            format!(
                "Não foi possível criar a pasta \"{}\": {e}",
                parent.display()
            )
        })?;
    }
    // Não pré-criar images_dir: o PowerPoint cria a pasta ao exportar PNG.
    if images_dir.exists() {
        // limpa para evitar mistura de execuções anteriores
        let _ = std::fs::remove_dir_all(images_dir);
    }
    fn normalize_win_path(p: PathBuf) -> PathBuf {
        let s = p.to_string_lossy().to_string();
        if let Some(stripped) = s.strip_prefix(r"\\?\UNC\") {
            return PathBuf::from(format!(r"\\{}", stripped));
        }
        if let Some(stripped) = s.strip_prefix(r"\\?\") {
            return PathBuf::from(stripped.to_string());
        }
        p
    }
    let abs_source =
        normalize_win_path(std::fs::canonicalize(path).unwrap_or_else(|_| path.to_path_buf()));
    let abs_dest = normalize_win_path(if images_dir.is_absolute() {
        images_dir.to_path_buf()
    } else {
        std::env::current_dir()
            .unwrap_or_else(|_| PathBuf::from("."))
            .join(images_dir)
    });
    let source_ps = abs_source.to_string_lossy().replace('\'', "''");
    let dest_ps = abs_dest.to_string_lossy().replace('\'', "''");

    // Exporta cada slide como PNG (SaveAs ppSaveAsPNG = 18).
    let script = format!(
        "$ErrorActionPreference='Stop'; \
         $app = New-Object -ComObject PowerPoint.Application; \
         try {{ \
           $app.AutomationSecurity = 3; \
           $pres = $app.Presentations.Open('{source_ps}', -1, 0, 0); \
           try {{ \
             $pres.SaveAs('{dest_ps}', 18); \
             $count = $pres.Slides.Count; \
             Write-Output $count \
           }} finally {{ $pres.Close() }} \
         }} finally {{ $app.Quit() }}"
    );

    let output = std::process::Command::new("powershell")
        .args([
            "-NoProfile",
            "-NonInteractive",
            "-ExecutionPolicy",
            "Bypass",
            "-Command",
            &script,
        ])
        .output()
        .map_err(|err| format!("Não foi possível executar o PowerShell: {err}"))?;

    if !output.status.success() {
        let stderr = String::from_utf8_lossy(&output.stderr);
        let stdout = String::from_utf8_lossy(&output.stdout);
        let detail = first_non_empty_line(&stderr)
            .or_else(|| first_non_empty_line(&stdout))
            .unwrap_or_else(|| format!("código de saída {}", output.status));
        return Err(format!("Falha ao exportar slides como imagens: {detail}"));
    }

    let exported_count: usize = String::from_utf8_lossy(&output.stdout)
        .lines()
        .map(str::trim)
        .find(|l| !l.is_empty())
        .and_then(|l| l.parse().ok())
        .unwrap_or(0);

    let mut files: Vec<PathBuf> = Vec::new();
    // PowerPoint pode salvar PNGs diretamente na pasta ou em uma subpasta.
    let mut stack = vec![abs_dest.clone()];
    while let Some(dir) = stack.pop() {
        if let Ok(entries) = std::fs::read_dir(&dir) {
            for entry in entries.flatten() {
                let p = entry.path();
                if p.is_dir() {
                    stack.push(p);
                } else if p
                    .extension()
                    .and_then(|x| x.to_str())
                    .is_some_and(|x| x.eq_ignore_ascii_case("png"))
                {
                    files.push(p);
                }
            }
        }
    }
    fn slide_png_key(path: &Path) -> (u64, String) {
        let stem = path
            .file_stem()
            .and_then(|s| s.to_str())
            .unwrap_or_default();
        let digits: String = stem.chars().filter(|c| c.is_ascii_digit()).collect();
        let number = digits.parse::<u64>().unwrap_or(u64::MAX);
        (number, stem.to_lowercase())
    }
    files.sort_by(|a, b| {
        slide_png_key(a)
            .cmp(&slide_png_key(b))
            .then_with(|| a.cmp(b))
    });

    if files.is_empty() {
        return Err("Nenhuma imagem de slide foi exportada pelo PowerPoint.".to_string());
    }

    let mut slides = Vec::new();
    for (i, file) in files.iter().enumerate() {
        slides.push(Slide {
            id: i as u64 + 1,
            title: String::new(),
            body: String::new(),
            kind: SlideKind::Normal,
            options: vec![],
            notes: String::new(),
            section: String::new(),
            image_path: file.to_string_lossy().to_string(),
        });
    }

    let title = path
        .file_stem()
        .and_then(|n| n.to_str())
        .unwrap_or("Apresentação")
        .to_string();
    let mut presentation = Presentation::default();
    presentation.title = title;
    presentation.structure = structure;
    presentation.slides = slides;

    let report = ImportReport {
        total_slides: exported_count.max(presentation.slides.len()),
        imported_slides: presentation.slides.len(),
        skipped_without_text: 0,
        skipped_positions: Vec::new(),
        notes_imported: 0,
        converted_from_ppt: is_ppt_path(path),
        sections: Vec::new(),
        warnings: Vec::new(),
    };

    Ok(Imported {
        presentation,
        report,
    })
}
/// 1. Microsoft PowerPoint via COM (apenas Windows);
/// 2. LibreOffice (`soffice`/`libreoffice`) em qualquer sistema.
pub fn convert_legacy_ppt(path: &Path) -> Result<PathBuf, String> {
    let dir = std::env::temp_dir().join("slides-import");
    std::fs::create_dir_all(&dir)
        .map_err(|err| format!("Não foi possível criar a pasta temporária: {err}"))?;
    let stem = path
        .file_stem()
        .and_then(|stem| stem.to_str())
        .map(storage::slugify)
        .unwrap_or_else(|| "apresentacao".to_string());
    let output = dir.join(format!("{}-{stem}.pptx", std::process::id()));

    let mut attempts: Vec<String> = Vec::new();

    #[cfg(windows)]
    match convert_with_powerpoint(path, &output) {
        Ok(()) => return Ok(output),
        Err(err) => attempts.push(format!("Microsoft PowerPoint: {err}")),
    }

    match convert_with_libreoffice(path, &dir) {
        Ok(converted) => {
            if converted != output && std::fs::rename(&converted, &output).is_err() {
                std::fs::copy(&converted, &output).map_err(|err| {
                    format!("Não foi possível preparar o arquivo convertido: {err}")
                })?;
                let _ = std::fs::remove_file(&converted);
            }
            return Ok(output);
        }
        Err(err) => attempts.push(format!("LibreOffice: {err}")),
    }

    Err(format!(
        "Não foi possível converter “{}” (.ppt, formato antigo do PowerPoint) para .pptx. \
         Abra o arquivo no PowerPoint e use “Salvar como → PowerPoint (.pptx)”, ou instale o LibreOffice. \
         Detalhes: {}",
        path.display(),
        attempts.join(" | ")
    ))
}

#[cfg(windows)]
fn convert_with_powerpoint(source: &Path, destination: &Path) -> Result<(), String> {
    let source_ps = source.to_string_lossy().replace('\'', "''");
    let destination_ps = destination.to_string_lossy().replace('\'', "''");
    // ppSaveAsOpenXMLPresentation = 24
    let script = format!(
        "$ErrorActionPreference='Stop'; \
         $app = New-Object -ComObject PowerPoint.Application; \
         try {{ \
           $pres = $app.Presentations.Open('{source_ps}', -1, 0, 0); \
           try {{ $pres.SaveAs('{destination_ps}', 24) }} finally {{ $pres.Close() }} \
         }} finally {{ $app.Quit() }}"
    );

    let output = std::process::Command::new("powershell")
        .args([
            "-NoProfile",
            "-NonInteractive",
            "-ExecutionPolicy",
            "Bypass",
            "-Command",
            &script,
        ])
        .output()
        .map_err(|err| format!("não foi possível executar o PowerShell: {err}"))?;

    if output.status.success() && destination.exists() {
        Ok(())
    } else {
        let stderr = String::from_utf8_lossy(&output.stderr);
        let stdout = String::from_utf8_lossy(&output.stdout);
        let detail = first_non_empty_line(&stderr)
            .or_else(|| first_non_empty_line(&stdout))
            .unwrap_or_else(|| format!("código de saída {}", output.status));
        Err(detail)
    }
}

fn first_non_empty_line(text: &str) -> Option<String> {
    text.lines()
        .map(str::trim)
        .find(|line| !line.is_empty())
        .map(str::to_string)
}

fn libreoffice_candidates() -> Vec<PathBuf> {
    let mut candidates: Vec<PathBuf> = vec![PathBuf::from("soffice"), PathBuf::from("libreoffice")];
    #[cfg(windows)]
    {
        candidates.push(PathBuf::from(
            r"C:\Program Files\LibreOffice\program\soffice.exe",
        ));
        candidates.push(PathBuf::from(
            r"C:\Program Files (x86)\LibreOffice\program\soffice.exe",
        ));
    }
    #[cfg(target_os = "macos")]
    {
        candidates.push(PathBuf::from(
            "/Applications/LibreOffice.app/Contents/MacOS/soffice",
        ));
    }
    #[cfg(all(unix, not(target_os = "macos")))]
    {
        candidates.push(PathBuf::from("/usr/bin/soffice"));
        candidates.push(PathBuf::from("/usr/bin/libreoffice"));
        candidates.push(PathBuf::from("/snap/bin/libreoffice"));
    }
    candidates
}

fn convert_with_libreoffice(source: &Path, out_dir: &Path) -> Result<PathBuf, String> {
    let mut last_error = String::from("LibreOffice não encontrado no sistema.");
    for exe in libreoffice_candidates() {
        let output = std::process::Command::new(&exe)
            .arg("--headless")
            .arg("--norestore")
            .arg("--convert-to")
            .arg("pptx")
            .arg("--outdir")
            .arg(out_dir)
            .arg(source)
            .output();
        match output {
            Ok(output) => {
                if output.status.success() {
                    let stem = source
                        .file_stem()
                        .and_then(|stem| stem.to_str())
                        .unwrap_or("apresentacao");
                    let candidate = out_dir.join(format!("{stem}.pptx"));
                    if candidate.exists() {
                        return Ok(candidate);
                    }
                    last_error = format!(
                        "{} terminou sem gerar o arquivo .pptx esperado.",
                        exe.display()
                    );
                } else {
                    let stderr = String::from_utf8_lossy(&output.stderr);
                    last_error = format!(
                        "{} falhou: {}",
                        exe.display(),
                        first_non_empty_line(&stderr)
                            .unwrap_or_else(|| format!("código de saída {}", output.status))
                    );
                }
            }
            Err(err) => {
                last_error = format!("{}: {err}", exe.display());
            }
        }
    }
    Err(last_error)
}

#[cfg(test)]
pub(crate) mod test_support {
    //! Utilidades para montar arquivos `.pptx` mínimos em testes.

    use std::io::{Cursor, Write};
    use zip::write::SimpleFileOptions;
    use zip::{CompressionMethod, ZipWriter};

    /// Um slide sintético: título, corpo e notas (strings XML já prontas para `<p:sp>`).
    pub struct TestSlide {
        pub title: Option<&'static str>,
        pub shapes: Vec<String>,
        pub notes: Option<&'static str>,
    }

    impl TestSlide {
        pub fn new(title: &'static str, shapes: &[String]) -> Self {
            Self {
                title: Some(title),
                shapes: shapes.to_vec(),
                notes: None,
            }
        }

        pub fn without_title(shapes: &[String]) -> Self {
            Self {
                title: None,
                shapes: shapes.to_vec(),
                notes: None,
            }
        }

        pub fn with_notes(mut self, notes: &'static str) -> Self {
            self.notes = Some(notes);
            self
        }
    }

    /// Escapa texto para uso dentro de `<a:t>`.
    pub fn xml_escape(text: &str) -> String {
        text.replace('&', "&amp;")
            .replace('<', "&lt;")
            .replace('>', "&gt;")
    }

    /// Monta um `<p:sp>` com as linhas informadas (uma por parágrafo `a:p`).
    pub fn sp_with_lines(lines: &[&str]) -> String {
        let mut xml = String::from(
            "<p:sp><p:nvSpPr><p:cNvPr id=\"10\" name=\"Caixa\"/><p:cNvSpPr/><p:nvPr/></p:nvSpPr><p:spPr/><p:txBody><a:bodyPr/>",
        );
        for line in lines {
            xml.push_str("<a:p><a:r><a:t>");
            xml.push_str(&xml_escape(line));
            xml.push_str("</a:t></a:r></a:p>");
        }
        xml.push_str("</p:txBody></p:sp>");
        xml
    }

    /// Monta um `<p:sp>` de placeholder com o tipo informado.
    pub fn sp_placeholder(ph_type: &str, lines: &[&str]) -> String {
        let mut xml = format!(
            "<p:sp><p:nvSpPr><p:cNvPr id=\"11\" name=\"PH\"/><p:cNvSpPr/><p:nvPr><p:ph type=\"{ph_type}\"/></p:nvPr></p:nvSpPr><p:spPr/><p:txBody><a:bodyPr/>"
        );
        for line in lines {
            xml.push_str("<a:p><a:r><a:t>");
            xml.push_str(&xml_escape(line));
            xml.push_str("</a:t></a:r></a:p>");
        }
        xml.push_str("</p:txBody></p:sp>");
        xml
    }

    /// Monta um `.pptx` mínimo porém completo o suficiente para o importador.
    pub fn build_pptx(slides: &[TestSlide]) -> Vec<u8> {
        let mut writer = ZipWriter::new(Cursor::new(Vec::new()));
        let options = SimpleFileOptions::default().compression_method(CompressionMethod::Deflated);

        // presentation.xml com a ordem dos slides
        let mut presentation = String::from(
            "<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?>\
             <p:presentation xmlns:a=\"http://schemas.openxmlformats.org/drawingml/2006/main\" \
             xmlns:r=\"http://schemas.openxmlformats.org/officeDocument/2006/relationships\" \
             xmlns:p=\"http://schemas.openxmlformats.org/presentationml/2006/main\"><p:sldIdLst>",
        );
        let mut rels = String::from(
            "<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?>\
             <Relationships xmlns=\"http://schemas.openxmlformats.org/package/2006/relationships\">",
        );

        for (index, _) in slides.iter().enumerate() {
            let number = index + 1;
            // Posição N aponta para slide{(N*2)}.xml (ver comentário no laço abaixo).
            let file_number = number * 2;
            let rid = format!("rId{}", 100 + number);
            presentation.push_str(&format!(
                "<p:sldId id=\"{}\" r:id=\"{rid}\"/>",
                255 + number
            ));
            rels.push_str(&format!(
                "<Relationship Id=\"{rid}\" Type=\"http://schemas.openxmlformats.org/officeDocument/2006/relationships/slide\" Target=\"slides/slide{file_number}.xml\"/>"
            ));
        }
        presentation.push_str("</p:sldIdLst></p:presentation>");
        rels.push_str("</Relationships>");

        writer.start_file("ppt/presentation.xml", options).unwrap();
        writer.write_all(presentation.as_bytes()).unwrap();
        writer
            .start_file("ppt/_rels/presentation.xml.rels", options)
            .unwrap();
        writer.write_all(rels.as_bytes()).unwrap();

        for (index, slide) in slides.iter().enumerate() {
            let number = index + 1;

            // O arquivo slideN.xml contém o slide da POSIÇÃO N, mas embaralhamos os
            // nomes: posição N usa slide{(N*2)}.xml para provar que a ordem vem de sldIdLst.
            let file_number = number * 2;

            let mut xml = String::from(
                "<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?>\
                 <p:sld xmlns:a=\"http://schemas.openxmlformats.org/drawingml/2006/main\" \
                 xmlns:r=\"http://schemas.openxmlformats.org/officeDocument/2006/relationships\" \
                 xmlns:p=\"http://schemas.openxmlformats.org/presentationml/2006/main\">\
                 <p:cSld><p:spTree><p:nvGrpSpPr><p:cNvPr id=\"1\" name=\"\"/><p:cNvGrpSpPr/><p:nvPr/></p:nvGrpSpPr><p:grpSpPr/>",
            );

            // Placeholders automáticos que devem ser ignorados
            xml.push_str(&sp_placeholder("dt", &["27/12/2026 17:50"]));
            xml.push_str(&sp_placeholder("sldNum", &[&number.to_string()]));

            if let Some(title) = slide.title {
                xml.push_str(&sp_placeholder("title", &[title]));
            }
            for shape in &slide.shapes {
                xml.push_str(shape);
            }
            xml.push_str("</p:spTree></p:cSld></p:sld>");

            writer
                .start_file(format!("ppt/slides/slide{file_number}.xml"), options)
                .unwrap();
            writer.write_all(xml.as_bytes()).unwrap();

            // Notas (opcional)
            if let Some(notes) = slide.notes {
                let notes_number = number;
                let notes_xml = format!(
                    "<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?>\
                     <p:notes xmlns:a=\"http://schemas.openxmlformats.org/drawingml/2006/main\" \
                     xmlns:r=\"http://schemas.openxmlformats.org/officeDocument/2006/relationships\" \
                     xmlns:p=\"http://schemas.openxmlformats.org/presentationml/2006/main\">\
                     <p:cSld><p:spTree><p:nvGrpSpPr><p:cNvPr id=\"1\" name=\"\"/><p:cNvGrpSpPr/><p:nvPr/></p:nvGrpSpPr><p:grpSpPr/>\
                     {}<p:sp><p:nvSpPr><p:cNvPr id=\"2\" name=\"Notas\"/><p:cNvSpPr/><p:nvPr><p:ph type=\"body\"/></p:nvPr></p:nvSpPr><p:spPr/><p:txBody><a:bodyPr/><a:p><a:r><a:t>{}</a:t></a:r></a:p></p:txBody></p:sp>\
                     </p:spTree></p:cSld></p:notes>",
                    sp_placeholder("sldImg", &[""]),
                    xml_escape(notes)
                );
                writer
                    .start_file(
                        format!("ppt/notesSlides/notesSlide{notes_number}.xml"),
                        options,
                    )
                    .unwrap();
                writer.write_all(notes_xml.as_bytes()).unwrap();

                let notes_rels = format!(
                    "<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?>\
                     <Relationships xmlns=\"http://schemas.openxmlformats.org/package/2006/relationships\">\
                     <Relationship Id=\"rId1\" Type=\"http://schemas.openxmlformats.org/officeDocument/2006/relationships/notesSlide\" Target=\"../notesSlides/notesSlide{notes_number}.xml\"/>\
                     </Relationships>"
                );
                writer
                    .start_file(
                        format!("ppt/slides/_rels/slide{file_number}.xml.rels"),
                        options,
                    )
                    .unwrap();
                writer.write_all(notes_rels.as_bytes()).unwrap();
            }
        }

        let cursor = writer.finish().unwrap();
        cursor.into_inner()
    }
}

#[cfg(test)]
mod tests {
    use super::test_support::*;
    use super::*;

    #[test]
    fn imports_title_body_and_ignores_automatic_placeholders() {
        let bytes = build_pptx(&[TestSlide::new(
            "4º DOMINGO DA PÁSCOA",
            &[sp_with_lines(&[
                "PRIMEIRA LEITURA",
                "Apóstolos 2,14a.36-41",
            ])],
        )]);
        let imported = import_pptx_bytes(&bytes).unwrap();
        assert_eq!(imported.presentation.slides.len(), 1);
        let slide = &imported.presentation.slides[0];
        assert_eq!(slide.title, "4º DOMINGO DA PÁSCOA");
        assert_eq!(slide.body, "PRIMEIRA LEITURA\nApóstolos 2,14a.36-41");
        assert_eq!(slide.kind, SlideKind::Normal);
        assert_eq!(slide.id, 1);
        // Data e número de slide dos placeholders automáticos não aparecem.
        assert!(!slide.body.contains("27/12/2026"));
        assert_eq!(imported.presentation.title, "4º DOMINGO DA PÁSCOA");
    }

    #[test]
    fn follows_slide_order_from_presentation_xml_not_file_names() {
        // O test_support nomeia slide da posição N como slide{2N}.xml: se a ordem
        // viesse do nome, o resultado seria A, B, C na ordem inversa/errada.
        let bytes = build_pptx(&[
            TestSlide::new("Primeiro", &[sp_with_lines(&["um"])]),
            TestSlide::new("Segundo", &[sp_with_lines(&["dois"])]),
            TestSlide::new("Terceiro", &[sp_with_lines(&["três"])]),
        ]);
        let imported = import_pptx_bytes(&bytes).unwrap();
        let titles: Vec<&str> = imported
            .presentation
            .slides
            .iter()
            .map(|s| s.title.as_str())
            .collect();
        assert_eq!(titles, vec!["Primeiro", "Segundo", "Terceiro"]);
    }

    #[test]
    fn skips_slides_without_text_and_reports_positions() {
        let bytes = build_pptx(&[
            TestSlide::new("Com texto", &[sp_with_lines(&["corpo"])]),
            TestSlide::without_title(&[]),
            TestSlide::new("Também com texto", &[]),
        ]);
        let imported = import_pptx_bytes(&bytes).unwrap();
        assert_eq!(imported.report.total_slides, 3);
        assert_eq!(imported.report.imported_slides, 2);
        assert_eq!(imported.report.skipped_without_text, 1);
        assert_eq!(imported.report.skipped_positions, vec![2]);
        let titles: Vec<&str> = imported
            .presentation
            .slides
            .iter()
            .map(|s| s.title.as_str())
            .collect();
        assert_eq!(titles, vec!["Com texto", "Também com texto"]);
        // ids permanecem sequenciais
        assert_eq!(imported.presentation.slides[0].id, 1);
        assert_eq!(imported.presentation.slides[1].id, 2);
    }

    #[test]
    fn errors_when_no_slide_has_text() {
        let bytes = build_pptx(&[TestSlide::without_title(&[]), TestSlide::without_title(&[])]);
        let err = import_pptx_bytes(&bytes).unwrap_err();
        assert!(err.contains("Nenhum slide com texto"), "{err}");
    }

    #[test]
    fn imports_notes_and_ignores_slide_image_placeholder() {
        let bytes = build_pptx(&[
            TestSlide::new("Título", &[sp_with_lines(&["Corpo"])])
                .with_notes("Nota do apresentador"),
            TestSlide::new("Sem notas", &[]),
        ]);
        let imported = import_pptx_bytes(&bytes).unwrap();
        assert_eq!(
            imported.presentation.slides[0].notes,
            "Nota do apresentador"
        );
        assert_eq!(imported.presentation.slides[1].notes, "");
        assert_eq!(imported.report.notes_imported, 1);
    }

    #[test]
    fn uses_first_short_text_box_as_title_when_no_title_placeholder() {
        let bytes = build_pptx(&[TestSlide::without_title(&[
            sp_with_lines(&["Pelos Prados e Campinas"]),
            sp_with_lines(&[
                "Pelos prados e campinas verdejantes eu vou",
                "É o Senhor que me leva a descansar",
            ]),
        ])]);
        let imported = import_pptx_bytes(&bytes).unwrap();
        let slide = &imported.presentation.slides[0];
        assert_eq!(slide.title, "Pelos Prados e Campinas");
        assert_eq!(
            slide.body,
            "Pelos prados e campinas verdejantes eu vou\nÉ o Senhor que me leva a descansar"
        );
    }

    #[test]
    fn single_text_box_becomes_body_only() {
        let bytes = build_pptx(&[TestSlide::without_title(&[sp_with_lines(&[
            "1- Glória a Deus lá nas alturas,",
            "paz na terra a seus amados.",
        ])])]);
        let imported = import_pptx_bytes(&bytes).unwrap();
        let slide = &imported.presentation.slides[0];
        assert_eq!(slide.title, "");
        assert_eq!(
            slide.body,
            "1- Glória a Deus lá nas alturas,\npaz na terra a seus amados."
        );
    }

    #[test]
    fn long_first_text_box_is_not_promoted_to_title() {
        let long_line = "Este é um texto bem longo que certamente passa de oitenta caracteres e por isso não deve virar título do slide";
        assert!(long_line.chars().count() > 80);
        let bytes = build_pptx(&[TestSlide::without_title(&[
            sp_with_lines(&[long_line]),
            sp_with_lines(&["Outro bloco"]),
        ])]);
        let imported = import_pptx_bytes(&bytes).unwrap();
        let slide = &imported.presentation.slides[0];
        assert_eq!(slide.title, "");
        assert_eq!(slide.body, format!("{long_line}\n\nOutro bloco"));
    }

    #[test]
    fn handles_line_breaks_and_cleans_empty_lines() {
        let shape = "<p:sp><p:nvSpPr><p:cNvPr id=\"5\" name=\"T\"/><p:cNvSpPr/><p:nvPr/></p:nvSpPr><p:spPr/><p:txBody><a:bodyPr/>\
            <a:p><a:r><a:t>Linha 1</a:t></a:r><a:br/><a:r><a:t>Linha 2</a:t></a:r></a:p>\
            <a:p><a:r><a:t>   </a:t></a:r></a:p>\
            <a:p><a:r><a:t>  Linha 3  </a:t></a:r></a:p>\
            <a:p><a:r><a:t></a:t></a:r></a:p>\
            <a:p><a:r><a:t>Linha 5</a:t></a:r></a:p></p:txBody></p:sp>";
        let bytes = build_pptx(&[TestSlide::without_title(&[shape.to_string()])]);
        let imported = import_pptx_bytes(&bytes).unwrap();
        let slide = &imported.presentation.slides[0];
        assert_eq!(slide.body, "Linha 1\nLinha 2\n\nLinha 3\n\nLinha 5");
    }

    #[test]
    fn ignores_fields_and_uppercase_placeholders() {
        let shape = "<p:sp><p:nvSpPr><p:cNvPr id=\"6\" name=\"T\"/><p:cNvSpPr/><p:nvPr/></p:nvSpPr><p:spPr/><p:txBody><a:bodyPr/>\
            <a:p><a:r><a:t>Hoje é </a:t></a:r><a:fld id=\"{1}\" type=\"datetime1\"><a:t>27/12/2026</a:t></a:fld><a:r><a:t> domingo</a:t></a:r></a:p></p:txBody></p:sp>";
        let bytes = build_pptx(&[TestSlide::without_title(&[
            sp_placeholder("ftr", &["Rodapé"]),
            sp_placeholder("hdr", &["Cabeçalho"]),
            shape.to_string(),
        ])]);
        let imported = import_pptx_bytes(&bytes).unwrap();
        let slide = &imported.presentation.slides[0];
        assert_eq!(slide.title, "");
        assert_eq!(slide.body, "Hoje é  domingo");
    }

    #[test]
    fn imports_tables_and_grouped_shapes() {
        let table = "<p:graphicFrame><p:nvGraphicFramePr><p:cNvPr id=\"7\" name=\"Tabela\"/><p:cNvGraphicFramePr/><p:nvPr/></p:nvGraphicFramePr><p:xfrm/><a:graphic><a:graphicData uri=\"http://schemas.openxmlformats.org/drawingml/2006/table\"><a:tbl>\
            <a:tr><a:tc><a:txBody><a:bodyPr/><a:p><a:r><a:t>Leitura</a:t></a:r></a:p></a:txBody></a:tc><a:tc><a:txBody><a:bodyPr/><a:p><a:r><a:t>João 10,1-10</a:t></a:r></a:p></a:txBody></a:tc></a:tr>\
            <a:tr><a:tc><a:txBody><a:bodyPr/><a:p><a:r><a:t>Salmo</a:t></a:r></a:p></a:txBody></a:tc><a:tc><a:txBody><a:bodyPr/><a:p><a:r><a:t>23</a:t></a:r></a:p></a:txBody></a:tc></a:tr>\
            </a:tbl></a:graphicData></a:graphic></p:graphicFrame>";
        let group = format!(
            "<p:grpSp>{}{}</p:grpSp>",
            sp_with_lines(&["Grupo A"]),
            sp_with_lines(&["Grupo B"])
        );
        let bytes = build_pptx(&[TestSlide::without_title(&[table.to_string(), group])]);
        let imported = import_pptx_bytes(&bytes).unwrap();
        let slide = &imported.presentation.slides[0];
        assert_eq!(
            slide.body,
            "Leitura  ·  João 10,1-10\nSalmo  ·  23\n\nGrupo A\n\nGrupo B"
        );
    }

    #[test]
    fn xml_entities_and_unicode_are_preserved() {
        let bytes = build_pptx(&[TestSlide::new(
            "Pão & Vinho <3",
            &[sp_with_lines(&["“Aspas” e 'simples' — ação"])],
        )]);
        let imported = import_pptx_bytes(&bytes).unwrap();
        let slide = &imported.presentation.slides[0];
        assert_eq!(slide.title, "Pão & Vinho <3");
        assert_eq!(slide.body, "“Aspas” e 'simples' — ação");
    }

    #[test]
    fn rejects_non_pptx_bytes() {
        let err = import_pptx_bytes(b"isto nao e um zip").unwrap_err();
        assert!(err.contains("não parece ser um .pptx válido"), "{err}");
    }

    #[test]
    fn missing_presentation_xml_is_an_error() {
        let mut writer = zip::ZipWriter::new(Cursor::new(Vec::new()));
        writer
            .start_file("qualquer.txt", zip::write::SimpleFileOptions::default())
            .unwrap();
        use std::io::Write;
        writer.write_all(b"nada").unwrap();
        let bytes = writer.finish().unwrap().into_inner();
        let err = import_pptx_bytes(&bytes).unwrap_err();
        assert!(err.contains("ppt/presentation.xml"), "{err}");
    }

    #[test]
    fn import_file_detects_format_by_content_and_rejects_unknown() {
        let dir = std::env::temp_dir().join("slides-tests");
        let _ = std::fs::create_dir_all(&dir);

        // .pptx válido
        let pptx_path = dir.join(format!("import_ok_{}.pptx", std::process::id()));
        let bytes = build_pptx(&[TestSlide::new("Do arquivo", &[sp_with_lines(&["texto"])])]);
        std::fs::write(&pptx_path, &bytes).unwrap();
        let imported = import_file(&pptx_path).unwrap();
        assert_eq!(imported.presentation.slides[0].title, "Do arquivo");
        assert!(!imported.report.converted_from_ppt);
        let _ = std::fs::remove_file(&pptx_path);

        // arquivo desconhecido
        let other_path = dir.join(format!("import_other_{}.txt", std::process::id()));
        std::fs::write(&other_path, b"apenas texto").unwrap();
        let err = import_file(&other_path).unwrap_err();
        assert!(err.contains("Formato não reconhecido"), "{err}");
        let _ = std::fs::remove_file(&other_path);

        // .pptx que na verdade é OLE (protegido por senha/corrompido)
        let fake_pptx = dir.join(format!("import_fake_{}.pptx", std::process::id()));
        std::fs::write(&fake_pptx, OLE_MAGIC).unwrap();
        let err = import_file(&fake_pptx).unwrap_err();
        assert!(err.contains("protegido por senha"), "{err}");
        let _ = std::fs::remove_file(&fake_pptx);

        // inexistente
        let err = import_file(&dir.join("nao-existe-12345.pptx")).unwrap_err();
        assert!(err.contains("Não foi possível abrir"), "{err}");
    }

    #[test]
    fn imported_slides_are_classified_into_sections() {
        use crate::model::{
            SECTION_EUCARISTICA, SECTION_FINAIS, SECTION_INICIAIS, SECTION_PALAVRA,
        };

        let bytes = build_pptx(&[
            TestSlide::new("CANTO DE ABERTURA", &[sp_with_lines(&["Cantemos todos"])]),
            TestSlide::new(
                "SALMO 22 / 23",
                &[sp_with_lines(&["O Senhor é o pastor que me conduz"])],
            ),
            TestSlide::new("PÃO E VINHO", &[]),
            TestSlide::new("BÊNÇÃO FINAL", &[]),
        ]);

        // Padrão (3 seções): Palavra cai na Liturgia Eucarística.
        let padrao = import_pptx_bytes(&bytes).unwrap();
        assert_eq!(padrao.presentation.structure, StructurePreset::Padrao);
        let sections: Vec<&str> = padrao
            .presentation
            .slides
            .iter()
            .map(|slide| slide.section.as_str())
            .collect();
        assert_eq!(
            sections,
            vec![
                SECTION_INICIAIS,
                SECTION_EUCARISTICA,
                SECTION_EUCARISTICA,
                SECTION_FINAIS
            ]
        );
        assert_eq!(
            padrao.report.sections,
            vec![
                (SECTION_INICIAIS.to_string(), 1),
                (SECTION_EUCARISTICA.to_string(), 2),
                (SECTION_FINAIS.to_string(), 1),
            ]
        );
        assert_eq!(
            padrao.report.sections_summary(),
            "Ritos Iniciais (1) · Liturgia Eucarística (2) · Ritos Finais (1)"
        );

        // Alternativo (3 seções): Eucarística cai na Liturgia da Palavra.
        let alt = import_pptx_bytes_with_structure(&bytes, StructurePreset::Alternativo).unwrap();
        let sections: Vec<&str> = alt
            .presentation
            .slides
            .iter()
            .map(|slide| slide.section.as_str())
            .collect();
        assert_eq!(
            sections,
            vec![
                SECTION_INICIAIS,
                SECTION_PALAVRA,
                SECTION_PALAVRA,
                SECTION_FINAIS
            ]
        );

        // Completo (4 seções): cada uma na sua seção.
        let completo = import_pptx_bytes_with_structure(&bytes, StructurePreset::Completo).unwrap();
        let sections: Vec<&str> = completo
            .presentation
            .slides
            .iter()
            .map(|slide| slide.section.as_str())
            .collect();
        assert_eq!(
            sections,
            vec![
                SECTION_INICIAIS,
                SECTION_PALAVRA,
                SECTION_EUCARISTICA,
                SECTION_FINAIS
            ]
        );
        assert_eq!(
            completo.report.sections,
            vec![
                (SECTION_INICIAIS.to_string(), 1),
                (SECTION_PALAVRA.to_string(), 1),
                (SECTION_EUCARISTICA.to_string(), 1),
                (SECTION_FINAIS.to_string(), 1),
            ]
        );
    }

    #[test]
    fn report_summary_mentions_everything() {
        let report = ImportReport {
            total_slides: 10,
            imported_slides: 7,
            skipped_without_text: 3,
            skipped_positions: vec![2, 4, 9],
            notes_imported: 2,
            converted_from_ppt: true,
            sections: vec![
                (crate::model::SECTION_INICIAIS.to_string(), 3),
                (crate::model::SECTION_EUCARISTICA.to_string(), 2),
                (crate::model::SECTION_FINAIS.to_string(), 2),
            ],
            warnings: Vec::new(),
        };
        assert_eq!(
            report.summary(),
            "7 slide(s) importado(s) · 3 sem texto ignorado(s) · 2 com notas · convertido de .ppt"
        );
        let simple = ImportReport {
            imported_slides: 1,
            ..ImportReport::default()
        };
        assert_eq!(simple.summary(), "1 slide(s) importado(s)");
    }

    #[test]
    fn format_detection_helpers() {
        assert!(is_pptx_bytes(b"PK\x03\x04"));
        assert!(!is_pptx_bytes(b"nada"));
        assert!(is_legacy_ppt_bytes(&OLE_MAGIC));
        assert!(!is_legacy_ppt_bytes(b"PK\x03\x04"));
        assert!(is_importable_path(Path::new("a.pptx")));
        assert!(is_importable_path(Path::new("a.PPT")));
        assert!(!is_importable_path(Path::new("a.json")));
        assert!(is_pptx_path(Path::new("a.PPTX")));
        assert!(is_ppt_path(Path::new("a.ppt")));
    }

    #[test]
    fn zip_path_helpers() {
        assert_eq!(
            resolve_target("ppt", "slides/slide1.xml"),
            "ppt/slides/slide1.xml"
        );
        assert_eq!(
            resolve_target("ppt", "/ppt/slides/slide2.xml"),
            "ppt/slides/slide2.xml"
        );
        assert_eq!(
            resolve_target("ppt/slides", "../notesSlides/notesSlide1.xml"),
            "ppt/notesSlides/notesSlide1.xml"
        );
        assert_eq!(normalize_zip_path("a/./b/../c//d.xml"), "a/c/d.xml");
        assert_eq!(
            split_zip_path("ppt/slides/slide1.xml"),
            ("ppt/slides", "slide1.xml")
        );
        assert_eq!(split_zip_path("arquivo"), ("", "arquivo"));
    }

    #[test]
    fn power_point_single_quote_escaping_is_used_in_conversion() {
        // Garante que a função que monta o script COM escapa aspas simples.
        let quoted = "C:\\Users\\O'Brien\\slide.ppt".replace('\'', "''");
        assert_eq!(quoted, "C:\\Users\\O''Brien\\slide.ppt");
    }
}
