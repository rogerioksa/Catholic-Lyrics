//! Modelo de dados: apresentações, slides, validação e o modelo de exemplo.
//!
//! Tudo aqui é independente de interface gráfica, para que as regras possam ser
//! testadas isoladamente.

use serde::{Deserialize, Serialize};

use crate::theme::ThemeId;

/// Versão do formato de arquivo gravado pela aplicação.
pub const SCHEMA_VERSION: u32 = 1;

fn default_schema() -> u32 {
    SCHEMA_VERSION
}

/// Nome canônico da seção dos Ritos Iniciais.
pub const SECTION_INICIAIS: &str = "Ritos Iniciais";
/// Nome canônico da seção da Liturgia da Palavra.
pub const SECTION_PALAVRA: &str = "Liturgia da Palavra";
/// Nome canônico da seção da Liturgia Eucarística.
pub const SECTION_EUCARISTICA: &str = "Liturgia Eucarística";
/// Nome canônico da seção dos Ritos Finais.
pub const SECTION_FINAIS: &str = "Ritos Finais";
/// Rótulo usado quando um slide ainda não pertence a nenhuma seção.
pub const NO_SECTION_LABEL: &str = "Sem seção";

/// As quatro partes canônicas de uma missa, na ordem da celebração.
pub const CANONICAL_SECTIONS: [&str; 4] = [
    SECTION_INICIAIS,
    SECTION_PALAVRA,
    SECTION_EUCARISTICA,
    SECTION_FINAIS,
];

/// Momentos/seções oferecidos nos seletores da interface (seção sugerida do
/// item da biblioteca e seção/rito de cada slide), na ordem da celebração.
///
/// Inclui as quatro partes canônicas e os momentos mais usados: Canto de
/// Entrada, Ato Penitencial, Hino de Louvor, Salmo, Aclamação do Evangelho,
/// Profissão de Fé, Oração da Comunidade, Ofertório, Oração Eucarística,
/// Adoração e Avisos.
pub const SECTION_OPTIONS: [&str; 15] = [
    SECTION_INICIAIS,
    "Canto de Entrada",
    "Ato Penitencial",
    "Hino de Louvor",
    SECTION_PALAVRA,
    "Salmo",
    "Aclamação do Evangelho",
    "Profissão de Fé",
    "Oração da Comunidade",
    SECTION_EUCARISTICA,
    "Ofertório",
    "Oração Eucarística",
    "Adoração",
    SECTION_FINAIS,
    "Avisos",
];

/// Estruturas de seções disponíveis para organizar a celebração.
///
/// - **Padrão**: Ritos Iniciais · Liturgia Eucarística · Ritos Finais
/// - **Alternativo**: Ritos Iniciais · Liturgia da Palavra · Ritos Finais
/// - **Completo**: Ritos Iniciais · Liturgia da Palavra · Liturgia Eucarística · Ritos Finais
#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq, Default)]
#[serde(rename_all = "snake_case")]
pub enum StructurePreset {
    /// Estrutura desejável padrão (3 seções).
    #[default]
    Padrao,
    /// Estrutura alternativa (3 seções).
    Alternativo,
    /// Estrutura completa da missa (4 seções).
    Completo,
}

impl StructurePreset {
    /// Todas as estruturas disponíveis, na ordem exibida na interface.
    pub const ALL: [StructurePreset; 3] = [
        StructurePreset::Padrao,
        StructurePreset::Alternativo,
        StructurePreset::Completo,
    ];

    /// Seções que compõem a estrutura, na ordem.
    pub fn sections(self) -> &'static [&'static str] {
        match self {
            StructurePreset::Padrao => &[SECTION_INICIAIS, SECTION_EUCARISTICA, SECTION_FINAIS],
            StructurePreset::Alternativo => &[SECTION_INICIAIS, SECTION_PALAVRA, SECTION_FINAIS],
            StructurePreset::Completo => &[
                SECTION_INICIAIS,
                SECTION_PALAVRA,
                SECTION_EUCARISTICA,
                SECTION_FINAIS,
            ],
        }
    }

    /// Nome curto exibido em botões e seletores.
    pub fn short_label(self) -> &'static str {
        match self {
            StructurePreset::Padrao => "Padrão",
            StructurePreset::Alternativo => "Alternativo",
            StructurePreset::Completo => "Completo",
        }
    }

    /// Descrição completa (seções em ordem).
    pub fn label(self) -> &'static str {
        match self {
            StructurePreset::Padrao => {
                "Padrão: Ritos Iniciais · Liturgia Eucarística · Ritos Finais"
            }
            StructurePreset::Alternativo => {
                "Alternativo: Ritos Iniciais · Liturgia da Palavra · Ritos Finais"
            }
            StructurePreset::Completo => {
                "Completo: Ritos Iniciais · Liturgia da Palavra · Liturgia Eucarística · Ritos Finais"
            }
        }
    }

    /// Interpreta um nome vindo da linha de comando.
    pub fn parse(text: &str) -> Option<Self> {
        match normalize_text(text).as_str() {
            "padrao" | "default" | "p" => Some(StructurePreset::Padrao),
            "alternativo" | "alternativa" | "alt" | "a" => Some(StructurePreset::Alternativo),
            "completo" | "completa" | "full" | "c" => Some(StructurePreset::Completo),
            _ => None,
        }
    }
}

/// Tipo de um slide.
#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq, Default)]
#[serde(rename_all = "snake_case")]
pub enum SlideKind {
    /// Slide comum: título + texto.
    #[default]
    Normal,
    /// Slide de seleção: o operador escolhe uma das alternativas durante a apresentação.
    Choice,
}

impl SlideKind {
    /// Nome exibido na interface.
    pub fn label(self) -> &'static str {
        match self {
            SlideKind::Normal => "Slide normal",
            SlideKind::Choice => "Seleção de alternativas",
        }
    }
}

/// Um slide/“bloco” da apresentação.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Default)]
pub struct Slide {
    /// Identificador local (não precisa ser único entre arquivos).
    #[serde(default)]
    pub id: u64,
    /// Título exibido no topo do slide.
    #[serde(default)]
    pub title: String,
    /// Texto principal (um parágrafo por linha). Ignorado em slides de seleção.
    #[serde(default)]
    pub body: String,
    /// Tipo do slide.
    #[serde(default)]
    pub kind: SlideKind,
    /// Alternativas exibidas em slides do tipo [`SlideKind::Choice`].
    #[serde(default)]
    pub options: Vec<String>,
    /// Notas do apresentador (nunca aparecem para o público).
    #[serde(default)]
    pub notes: String,
    /// Seção/rito da celebração à qual o slide pertence (ex.: "Ritos Iniciais").
    /// Vazio = "Sem seção".
    #[serde(default)]
    pub section: String,
    /// Caminho de imagem do slide (quando importado como imagem). Se preenchido,
    /// o slide ? exibido como imagem em tela cheia.
    #[serde(default)]
    pub image_path: String,
}

impl Slide {
    /// Cria um slide comum vazio.
    pub fn new_normal(id: u64) -> Self {
        Self {
            id,
            kind: SlideKind::Normal,
            ..Self::default()
        }
    }

    /// Cria um slide de seleção com três alternativas vazias.
    pub fn new_choice(id: u64) -> Self {
        Self {
            id,
            title: String::new(),
            body: String::new(),
            kind: SlideKind::Choice,
            options: vec![String::new(), String::new(), String::new()],
            notes: String::new(),
            section: String::new(),
            image_path: String::new(),
        }
    }

    /// `true` quando o slide não tem nenhum conteúdo visível.
    pub fn is_blank(&self) -> bool {
        match self.kind {
            SlideKind::Normal => {
                self.title.trim().is_empty()
                    && self.body.trim().is_empty()
                    && self.image_path.trim().is_empty()
            }
            SlideKind::Choice => {
                self.title.trim().is_empty()
                    && self.options.iter().all(|option| option.trim().is_empty())
            }
        }
    }

    /// Título para listas: usa o título do slide ou "Slide N".
    pub fn display_title(&self, number: usize) -> String {
        let title = self.title.trim();
        if title.is_empty() {
            format!("Slide {number}")
        } else {
            title.to_string()
        }
    }
}

/// Uma apresentação completa, gravada em um arquivo JSON.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct Presentation {
    /// Versão do esquema do arquivo.
    #[serde(default = "default_schema")]
    pub schema: u32,
    /// Título da apresentação.
    #[serde(default)]
    pub title: String,
    /// Autor/paróquia/organização (opcional).
    #[serde(default)]
    pub author: String,
    /// Tema visual aplicado a todos os slides.
    #[serde(default)]
    pub theme: ThemeId,
    /// Imagem de fundo exibida atrás de todos os slides (caminho do arquivo).
    #[serde(default)]
    pub background_image: Option<String>,
    /// Estrutura de seções usada pela apresentação.
    #[serde(default)]
    pub structure: StructurePreset,
    /// Lista ordenada de slides.
    #[serde(default)]
    pub slides: Vec<Slide>,
}

impl Default for Presentation {
    fn default() -> Self {
        Self {
            schema: SCHEMA_VERSION,
            title: String::new(),
            author: String::new(),
            theme: ThemeId::default(),
            background_image: None,
            structure: StructurePreset::default(),
            slides: Vec::new(),
        }
    }
}

impl Presentation {
    /// Uma apresentação vazia com um único slide em branco.
    pub fn new_empty() -> Self {
        Self {
            slides: vec![Slide::new_normal(1)],
            ..Self::default()
        }
    }

    /// Próximo identificador de slide disponível.
    pub fn next_slide_id(&self) -> u64 {
        self.slides.iter().map(|slide| slide.id).max().unwrap_or(0) + 1
    }

    /// Insere um slide na posição indicada e devolve o índice efetivo.
    pub fn insert_slide(&mut self, index: usize, slide: Slide) -> usize {
        let index = index.min(self.slides.len());
        self.slides.insert(index, slide);
        index
    }

    /// Duplica o slide no índice informado, inserindo a cópia logo depois.
    /// Devolve o índice da cópia.
    pub fn duplicate_slide(&mut self, index: usize) -> Option<usize> {
        let original = self.slides.get(index)?.clone();
        let mut copy = original;
        copy.id = self.next_slide_id();
        let insert_at = (index + 1).min(self.slides.len());
        self.slides.insert(insert_at, copy);
        Some(insert_at)
    }

    /// Remove o slide no índice informado.
    pub fn remove_slide(&mut self, index: usize) -> Option<Slide> {
        if index < self.slides.len() {
            Some(self.slides.remove(index))
        } else {
            None
        }
    }

    /// Move o slide `delta` posições (negativo = para cima) e devolve o novo índice.
    pub fn move_slide(&mut self, index: usize, delta: i32) -> Option<usize> {
        let len = self.slides.len();
        if index >= len {
            return None;
        }
        let target = index as i64 + delta as i64;
        if target < 0 || target >= len as i64 {
            return Some(index);
        }
        let target = target as usize;
        self.slides.swap(index, target);
        Some(target)
    }

    /// Modelo demonstrativo usado no primeiro uso e em `--exemplo`.
    pub fn demo() -> Self {
        Self {
            schema: SCHEMA_VERSION,
            title: "Bem-vindo ao Catholic Lyrics".to_string(),
            author: "Catholic Lyrics".to_string(),
            theme: ThemeId::default(),
            background_image: None,
            structure: StructurePreset::default(),
            slides: vec![
                Slide {
                    id: 1,
                    title: "Bem-vindo ao Catholic Lyrics".to_string(),
                    body: "Um jeito simples e seguro de criar\ne apresentar slides em dois monitores."
                        .to_string(),
                    kind: SlideKind::Normal,
                    options: Vec::new(),
                    notes: "Use as setas do teclado para avançar e voltar. Pressione F5 no editor para começar a apresentar."
                        .to_string(),
                    section: String::new(),
                    image_path: String::new(),
                },
                Slide {
                    id: 2,
                    title: "O que você vai encontrar".to_string(),
                    body: "Editor visual com pré-visualização\nModo apresentador em dois monitores\nSlides de seleção de alternativas\nSalvamento em JSON e exportação em HTML"
                        .to_string(),
                    kind: SlideKind::Normal,
                    options: Vec::new(),
                    notes: "Na edição ao vivo, nada aparece para o público até você clicar em “Atualizar slide ativo”."
                        .to_string(),
                    section: String::new(),
                    image_path: String::new(),
                },
                Slide {
                    id: 3,
                    title: "Modo apresentador".to_string(),
                    body: "O público vê apenas o slide ativo.\nVocê controla, navega e corrige tudo pela janela de controle."
                        .to_string(),
                    kind: SlideKind::Normal,
                    options: Vec::new(),
                    notes: "O erro proposital aparece destacado em vermelho só para o apresentador."
                        .to_string(),
                    section: String::new(),
                    image_path: String::new(),
                },
                Slide {
                    id: 4,
                    title: "Qual é o seu estilo de apresentação?".to_string(),
                    body: String::new(),
                    kind: SlideKind::Choice,
                    options: vec![
                        "Clássico: títulos e texto corrido".to_string(),
                        "Dinâmico: perguntas e alternativas".to_string(),
                        "Híbrido: um pouco de cada coisa".to_string(),
                    ],
                    notes: "Escolha uma alternativa na janela de controle: só ela aparece para o público."
                        .to_string(),
                    section: String::new(),
                    image_path: String::new(),
                },
                Slide {
                    id: 5,
                    title: "Atalhos importantes".to_string(),
                    body: "Seta direita ou espaço: próximo slide\nSeta esquerda: slide anterior\nB: tela preta\nF: tela cheia da exibição\nEsc: sair da apresentação"
                        .to_string(),
                    kind: SlideKind::Normal,
                    options: Vec::new(),
                    notes: "Salve com Ctrl+S e abra com Ctrl+O."
                        .to_string(),
                    section: String::new(),
                    image_path: String::new(),
                },
                Slide {
                    id: 6,
                    title: "Obrigado!".to_string(),
                    body: "Edite este modelo livremente.\nUse Ctrl+S para salvar e F5 para apresentar.".to_string(),
                    kind: SlideKind::Normal,
                    options: Vec::new(),
                    notes: String::new(),
                    section: String::new(),
                    image_path: String::new(),
                },
            ],
        }
    }

    /// Cria uma apresentação-esqueleto com um slide por seção da estrutura escolhida.
    pub fn new_with_structure(preset: StructurePreset) -> Self {
        let slides = preset
            .sections()
            .iter()
            .enumerate()
            .map(|(index, section)| Slide {
                id: index as u64 + 1,
                title: (*section).to_string(),
                body: String::new(),
                kind: SlideKind::Normal,
                options: Vec::new(),
                notes: String::new(),
                section: (*section).to_string(),
                image_path: String::new(),
            })
            .collect();
        Self {
            schema: SCHEMA_VERSION,
            title: "Missa".to_string(),
            author: String::new(),
            theme: ThemeId::default(),
            background_image: None,
            structure: preset,
            slides,
        }
    }

    /// Reclassifica todos os slides nas seções da estrutura escolhida, usando
    /// palavras-chave do título/texto (ver [`classify_section`]).
    ///
    /// Slides sem palavras-chave herdam a seção do slide anterior. O primeiro slide,
    /// quando o título não indica outra seção, é colocado na primeira seção (capa).
    /// Se a estrutura não tiver a seção canônica do slide (por exemplo, "Liturgia da
    /// Palavra" na estrutura Padrão), o slide vai para a seção intermediária.
    pub fn apply_structure(&mut self, preset: StructurePreset) -> StructureReport {
        let preset_sections = preset.sections();
        let mut counts: Vec<(String, usize)> = preset_sections
            .iter()
            .map(|section| ((*section).to_string(), 0))
            .collect();
        let mut previous: &'static str = SECTION_INICIAIS;

        for (index, slide) in self.slides.iter_mut().enumerate() {
            let title_has_marker = has_title_marker(&slide.title);
            let matched = classify_section(slide);
            let canonical: &'static str = if index == 0 && !title_has_marker {
                // Slide de capa/abertura pertence aos Ritos Iniciais.
                SECTION_INICIAIS
            } else {
                matched.unwrap_or(previous)
            };
            previous = canonical;

            let section = map_canonical_to_preset(canonical, preset_sections);
            slide.section = section.to_string();
            if let Some(entry) = counts.iter_mut().find(|(name, _)| name == section) {
                entry.1 += 1;
            }
        }

        self.structure = preset;
        StructureReport { counts }
    }

    /// Agrupa slides consecutivos pela mesma seção.
    ///
    /// Devolve pares `(nome da seção, índices dos slides)`. Slides sem seção recebem
    /// o rótulo [`NO_SECTION_LABEL`].
    pub fn section_groups(&self) -> Vec<(String, Vec<usize>)> {
        let mut groups: Vec<(String, Vec<usize>)> = Vec::new();
        for (index, slide) in self.slides.iter().enumerate() {
            let label = section_label(&slide.section);
            match groups.last_mut() {
                Some((last, indices)) if *last == label => indices.push(index),
                _ => groups.push((label, vec![index])),
            }
        }
        groups
    }

    /// Valida a apresentação e devolve todos os problemas encontrados.
    pub fn validate(&self) -> Vec<ValidationIssue> {
        validate(self)
    }
}

/// Um grupo da lista de slides da Montagem: os slides de uma mesma música/
/// oração inserida da biblioteca (primeiro com título, os seguintes sem título)
/// ou um slide avulso.
#[derive(Clone, Debug, PartialEq)]
pub struct SlideListGroup {
    /// Nome da música/oração (somente para grupos com 2 ou mais slides).
    pub title: Option<String>,
    /// Seção/rito do primeiro slide do grupo.
    pub section: String,
    /// Índices dos slides do grupo, em ordem.
    pub indices: Vec<usize>,
}

/// Agrupa os slides para exibição na lista da Montagem.
///
/// Slides consecutivos de uma mesma música/oração — o primeiro com título e
/// os seguintes sem título, todos na mesma seção — formam um grupo com o nome
/// da música. Vale tanto para blocos de texto quanto para imagens salvas na
/// biblioteca (o primeiro slide-imagem leva o título do item e os seguintes
/// continuam sem título), de modo que o grupo possa ser arrastado como um só.
/// Slides-imagem sem título (ex.: importação completa de um PowerPoint) ficam
/// avulsos um a um. Os demais viram itens avulsos.
pub fn group_slides(slides: &[Slide]) -> Vec<SlideListGroup> {
    fn is_groupable_slide(slide: &Slide) -> bool {
        slide.kind == SlideKind::Normal
            && (!slide.image_path.trim().is_empty() || !slide.body.trim().is_empty())
    }

    let mut groups: Vec<SlideListGroup> = Vec::new();
    let mut i = 0;
    while i < slides.len() {
        let slide = &slides[i];
        let section = slide.section.trim().to_string();
        let is_song_start = is_groupable_slide(slide)
            && !slide.title.trim().is_empty()
            && slides.get(i + 1).is_some_and(|next| {
                is_groupable_slide(next)
                    && next.title.trim().is_empty()
                    && next.section.trim() == section.as_str()
            });

        if is_song_start {
            let mut indices = vec![i];
            let mut j = i + 1;
            while let Some(next) = slides.get(j) {
                if is_groupable_slide(next)
                    && next.title.trim().is_empty()
                    && next.section.trim() == section.as_str()
                {
                    indices.push(j);
                    j += 1;
                } else {
                    break;
                }
            }
            groups.push(SlideListGroup {
                title: Some(slide.title.trim().to_string()),
                section,
                indices,
            });
            i = j;
        } else {
            groups.push(SlideListGroup {
                title: None,
                section,
                indices: vec![i],
            });
            i += 1;
        }
    }
    groups
}

/// Rótulo de exibição de uma seção (`NO_SECTION_LABEL` quando vazia).
pub fn section_label(section: &str) -> String {
    let trimmed = section.trim();
    if trimmed.is_empty() {
        NO_SECTION_LABEL.to_string()
    } else {
        trimmed.to_string()
    }
}

/// Normaliza texto para comparação: minúsculas, sem acentos e com espaços simples.
pub fn normalize_text(text: &str) -> String {
    let lowered = text.to_lowercase();
    let mut out = String::with_capacity(lowered.len());
    for ch in lowered.chars() {
        match ch {
            'á' | 'à' | 'â' | 'ã' | 'ä' => out.push('a'),
            'é' | 'è' | 'ê' | 'ë' => out.push('e'),
            'í' | 'ì' | 'î' | 'ï' => out.push('i'),
            'ó' | 'ò' | 'ô' | 'õ' | 'ö' => out.push('o'),
            'ú' | 'ù' | 'û' | 'ü' => out.push('u'),
            'ç' => out.push('c'),
            'ñ' => out.push('n'),
            other => out.push(other),
        }
    }
    out.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// Palavras-chave que indicam cada seção da celebração.
///
/// Baseadas na nomenclatura dos folhetos litúrgicos (por exemplo, os da
/// Arquidiocese de São Paulo): "RITOS INICIAIS", "LITURGIA DA PALAVRA",
/// "RITOS FINAIS" e os itens numerados de cada parte (Canto de Abertura, Ato
/// Penitencial, Glória, Coleta, Primeira Leitura, Salmo, Aclamação, Evangelho,
/// Homilia, Profissão de Fé, Oração dos Fiéis, Apresentação das Oferendas, Oração
/// Eucarística, Pai Nosso, Cordeiro de Deus, Comunhão, Bênção Final, Canto Final...).
const SECTION_MARKERS: [(&str, &[&str]); 4] = [
    (
        SECTION_INICIAIS,
        &[
            "canto de abertura",
            "canto inicial",
            "canto de entrada",
            "procissao de entrada",
            "saudacao",
            "ato penitencial",
            "confissao",
            "hino de louvor",
            "gloria a deus",
            "coleta",
            "oracao inicial",
            "oracao do dia",
            "aspersao",
            "aspercao",
            "sinal da cruz",
        ],
    ),
    (
        SECTION_PALAVRA,
        &[
            "primeira leitura",
            "segunda leitura",
            "terceira leitura",
            "leitura do livro",
            "leitura da carta",
            "leitura dos atos",
            "salmo",
            "aclamacao",
            "aleluia",
            "evangelho",
            "homilia",
            "profissao de fe",
            "creio em deus",
            "creio em um so deus",
            "oracao dos fieis",
            "oracao da comunidade",
            "preces da comunidade",
            "preces dos fieis",
            "intencoes da comunidade",
        ],
    ),
    (
        SECTION_EUCARISTICA,
        &[
            "apresentacao das oferendas",
            "apresentacao dos dons",
            "ofertorio",
            "oferendas",
            "pao e vinho",
            "oracao sobre as oferendas",
            "prefacio",
            "oracao eucaristica",
            "santo, santo, santo",
            "santo santo santo",
            "sanctus",
            "hosana",
            "consagracao",
            "misterio da fe",
            "pai nosso",
            "abraco da paz",
            "cordeiro de deus",
            "rito da comunhao",
            "canto de comunhao",
            "comunhao",
            "acao de gracas",
            "oracao apos a comunhao",
            "oracao depois da comunhao",
            "hino de acao de gracas",
            "adoracao",
        ],
    ),
    (
        SECTION_FINAIS,
        &[
            "bencao final",
            "canto final",
            "ide em paz",
            "despedida",
            "encerramento",
            "saudacao final",
            "ave maria",
            "aves maria",
            "cancao mariana",
            "consagracao a nossa senhora",
            "saudacao a nossa senhora",
            "avisos",
        ],
    ),
];

fn has_title_marker(title: &str) -> bool {
    let title = normalize_text(title);
    if title.is_empty() {
        return false;
    }
    SECTION_MARKERS
        .iter()
        .any(|(_, markers)| markers.iter().any(|marker| title.contains(marker)))
}

/// Classifica um slide em uma das quatro seções canônicas usando palavras-chave
/// do título (peso maior) e do texto/alternativas.
///
/// Devolve `None` quando nenhuma palavra-chave é encontrada.
pub fn classify_section(slide: &Slide) -> Option<&'static str> {
    let title = normalize_text(&slide.title);
    let mut body = normalize_text(&slide.body);
    for option in &slide.options {
        body.push(' ');
        body.push_str(&normalize_text(option));
    }

    let mut best: Option<(&'static str, usize)> = None;
    for (section, markers) in SECTION_MARKERS {
        let mut score = 0usize;
        if !title.is_empty() && markers.iter().any(|marker| title.contains(marker)) {
            score += 100;
        }
        score += markers
            .iter()
            .filter(|marker| body.contains(**marker))
            .count();
        if score > 0 && best.is_none_or(|(_, best_score)| score > best_score) {
            best = Some((section, score));
        }
    }
    best.map(|(section, _)| section)
}

/// Adapta uma seção canônica à lista de seções da estrutura escolhida.
fn map_canonical_to_preset(canonical: &str, preset: &[&'static str]) -> &'static str {
    if let Some(found) = preset.iter().find(|section| **section == canonical) {
        return found;
    }
    // A Liturgia da Palavra e a Liturgia Eucarística ficam no bloco do meio quando a
    // estrutura tem apenas três seções.
    if matches!(canonical, SECTION_PALAVRA | SECTION_EUCARISTICA) && preset.len() >= 2 {
        return preset[1];
    }
    if canonical == SECTION_FINAIS {
        return preset[preset.len() - 1];
    }
    preset[0]
}

/// Resultado da aplicação de uma estrutura: quantidade de slides por seção.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct StructureReport {
    /// Pares `(seção, quantidade de slides)`, na ordem da estrutura.
    pub counts: Vec<(String, usize)>,
}

impl StructureReport {
    /// Total de slides classificados.
    pub fn total(&self) -> usize {
        self.counts.iter().map(|(_, count)| *count).sum()
    }

    /// Resumo curto, ex.: `Ritos Iniciais (19) · Liturgia Eucarística (66)`.
    pub fn summary(&self) -> String {
        self.counts
            .iter()
            .map(|(section, count)| format!("{section} ({count})"))
            .collect::<Vec<_>>()
            .join(" · ")
    }
}

/// Gravidade de um problema encontrado na validação.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Severity {
    /// Bloqueia conceitualmente a apresentação (ex.: bloco vazio).
    Error,
    /// Apenas um alerta de qualidade.
    Warning,
}

impl Severity {
    pub fn label(self) -> &'static str {
        match self {
            Severity::Error => "Erro",
            Severity::Warning => "Aviso",
        }
    }
}

/// Um problema encontrado em uma apresentação.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ValidationIssue {
    /// Índice do slide afetado (`None` = problema da apresentação inteira).
    pub slide: Option<usize>,
    pub severity: Severity,
    pub message: String,
}

impl ValidationIssue {
    pub fn error(slide: Option<usize>, message: impl Into<String>) -> Self {
        Self {
            slide,
            severity: Severity::Error,
            message: message.into(),
        }
    }

    pub fn warning(slide: Option<usize>, message: impl Into<String>) -> Self {
        Self {
            slide,
            severity: Severity::Warning,
            message: message.into(),
        }
    }
}

/// Regras de validação executadas antes de apresentar.
///
/// Erros impedem (por padrão) que a apresentação comece; o apresentador ainda pode
/// decidir “Apresentar mesmo assim”.
pub fn validate(presentation: &Presentation) -> Vec<ValidationIssue> {
    let mut issues = Vec::new();

    if presentation.slides.is_empty() {
        issues.push(ValidationIssue::error(
            None,
            "A apresentação não possui nenhum slide. Adicione pelo menos um slide.",
        ));
        return issues;
    }

    if presentation.title.trim().is_empty() {
        issues.push(ValidationIssue::warning(
            None,
            "A apresentação está sem título (ele aparece no rodapé dos slides).",
        ));
    }

    for (index, slide) in presentation.slides.iter().enumerate() {
        let number = index + 1;
        match slide.kind {
            SlideKind::Normal => {
                if slide.is_blank() {
                    issues.push(ValidationIssue::error(
                        Some(index),
                        format!("Bloco {number} está vazio: adicione um título ou um texto."),
                    ));
                }
            }
            SlideKind::Choice => {
                if slide.title.trim().is_empty()
                    && slide.options.iter().all(|o| o.trim().is_empty())
                {
                    issues.push(ValidationIssue::error(
                        Some(index),
                        format!(
                            "Bloco {number} (seleção) está vazio: adicione uma pergunta e alternativas."
                        ),
                    ));
                }
                let non_empty = slide
                    .options
                    .iter()
                    .filter(|option| !option.trim().is_empty())
                    .count();
                if non_empty < 2 {
                    issues.push(ValidationIssue::error(
                        Some(index),
                        format!(
                            "Bloco {number} (seleção) precisa de pelo menos duas alternativas preenchidas."
                        ),
                    ));
                }
                for (option_index, option) in slide.options.iter().enumerate() {
                    if option.trim().is_empty() {
                        issues.push(ValidationIssue::warning(
                            Some(index),
                            format!(
                                "Alternativa {} do bloco {number} está vazia e não será exibida.",
                                option_index + 1
                            ),
                        ));
                    }
                }
            }
        }

        if slide.title.chars().count() > 140 {
            issues.push(ValidationIssue::warning(
                Some(index),
                format!(
                    "O título do bloco {number} é muito longo ({} caracteres) e pode ficar pequeno na projeção.",
                    slide.title.chars().count()
                ),
            ));
        }
        let body_len = match slide.kind {
            SlideKind::Normal => slide.body.chars().count(),
            SlideKind::Choice => slide.options.iter().map(|o| o.chars().count()).sum(),
        };
        if body_len > 900 {
            issues.push(ValidationIssue::warning(
                Some(index),
                format!(
                    "O bloco {number} tem muito texto ({body_len} caracteres); considere dividi-lo em dois slides."
                ),
            ));
        }
    }

    issues
}

/// `true` se há pelo menos um erro (e não somente avisos).
pub fn has_errors(issues: &[ValidationIssue]) -> bool {
    issues.iter().any(|issue| issue.severity == Severity::Error)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn section_options_include_canonical_and_liturgical_moments() {
        for canonical in CANONICAL_SECTIONS {
            assert!(
                SECTION_OPTIONS.contains(&canonical),
                "seção canônica ausente: {canonical}"
            );
        }
        for moment in [
            "Canto de Entrada",
            "Ato Penitencial",
            "Hino de Louvor",
            "Ofertório",
            "Liturgia da Palavra",
            "Liturgia Eucarística",
            "Ritos Finais",
            "Adoração",
            "Salmo",
            "Aclamação do Evangelho",
            "Profissão de Fé",
            "Oração da Comunidade",
            "Oração Eucarística",
            "Avisos",
        ] {
            assert!(
                SECTION_OPTIONS.contains(&moment),
                "momento ausente: {moment}"
            );
        }
        // Sem duplicatas.
        let unique: std::collections::HashSet<&str> = SECTION_OPTIONS.iter().copied().collect();
        assert_eq!(unique.len(), SECTION_OPTIONS.len());
    }

    #[test]
    fn group_slides_groups_song_blocks_and_keeps_standalone_slides() {
        let make = |title: &str, body: &str, section: &str, image: &str| Slide {
            id: 0,
            title: title.to_string(),
            body: body.to_string(),
            kind: SlideKind::Normal,
            options: Vec::new(),
            notes: String::new(),
            section: section.to_string(),
            image_path: image.to_string(),
        };
        let slides = vec![
            make("", "", "", r"C:\x\Slide1.PNG"), // imagem avulsa
            make("A Barca", "bloco 1", "Ritos Iniciais", ""), // início do grupo
            make("", "bloco 2", "Ritos Iniciais", ""), // continuação
            make("", "bloco 3", "Ritos Iniciais", ""), // continuação
            make("Gloria", "único", "Ritos Iniciais", ""), // grupo de 1 = avulso
            make("", "", "", r"C:\x\Slide2.PNG"),
            make("Alegria", "bloco 1", "Liturgia Eucarística", ""),
            make("", "bloco 2", "Liturgia Eucarística", ""),
        ];
        let groups = group_slides(&slides);
        assert_eq!(groups.len(), 5);
        assert_eq!(groups[0].title, None);
        assert_eq!(groups[0].indices, vec![0]);
        assert_eq!(groups[1].title.as_deref(), Some("A Barca"));
        assert_eq!(groups[1].indices, vec![1, 2, 3]);
        assert_eq!(groups[1].section, "Ritos Iniciais");
        assert_eq!(groups[2].title, None);
        assert_eq!(groups[2].indices, vec![4]);
        assert_eq!(groups[3].title, None);
        assert_eq!(groups[3].indices, vec![5]);
        assert_eq!(groups[4].title.as_deref(), Some("Alegria"));
        assert_eq!(groups[4].indices, vec![6, 7]);
    }

    #[test]
    fn group_slides_groups_image_blocks_saved_from_library() {
        let make = |title: &str, body: &str, section: &str, image: &str| Slide {
            id: 0,
            title: title.to_string(),
            body: body.to_string(),
            kind: SlideKind::Normal,
            options: Vec::new(),
            notes: String::new(),
            section: section.to_string(),
            image_path: image.to_string(),
        };
        let slides = vec![
            // Item salvo a partir de imagens: 1º com título, restantes sem título.
            make(
                "Profissão de Fé",
                "",
                "Ritos Iniciais",
                r"C:\bib\imagens\profissao\Slide1.PNG",
            ),
            make(
                "",
                "",
                "Ritos Iniciais",
                r"C:\bib\imagens\profissao\Slide2.PNG",
            ),
            make(
                "",
                "",
                "Ritos Iniciais",
                r"C:\bib\imagens\profissao\Slide3.PNG",
            ),
            // Imagem única com título = avulsa.
            make(
                "Credo imagem única",
                "",
                "Ritos Iniciais",
                r"C:\bib\imagens\credo\Slide1.PNG",
            ),
            // Importação completa de PowerPoint: imagens sem título ficam avulsas.
            make("", "", "", r"C:\bib\missas\x_slides\Slide1.PNG"),
            make("", "", "", r"C:\bib\missas\x_slides\Slide2.PNG"),
            // Misto: texto com título + continuação em imagem na mesma seção.
            make("Mista", "bloco de texto", "Liturgia da Palavra", ""),
            make(
                "",
                "",
                "Liturgia da Palavra",
                r"C:\bib\imagens\mista\Slide1.PNG",
            ),
        ];
        let groups = group_slides(&slides);
        assert_eq!(groups.len(), 5);
        assert_eq!(groups[0].title.as_deref(), Some("Profissão de Fé"));
        assert_eq!(groups[0].indices, vec![0, 1, 2]);
        assert_eq!(groups[1].title, None);
        assert_eq!(groups[1].indices, vec![3]);
        assert_eq!(groups[2].title, None);
        assert_eq!(groups[2].indices, vec![4]);
        assert_eq!(groups[3].title, None);
        assert_eq!(groups[3].indices, vec![5]);
        assert_eq!(groups[4].title.as_deref(), Some("Mista"));
        assert_eq!(groups[4].indices, vec![6, 7]);
    }

    #[test]
    fn demo_is_valid_and_has_choice_slide() {
        let demo = Presentation::demo();
        let issues = demo.validate();
        assert!(issues.is_empty(), "demo deveria ser válido: {issues:?}");
        assert!(demo.slides.iter().any(|s| s.kind == SlideKind::Choice));
        assert!(demo.slides.iter().all(|s| !s.is_blank()));
    }

    #[test]
    fn empty_presentation_is_an_error() {
        let empty = Presentation::default();
        let issues = empty.validate();
        assert_eq!(issues.len(), 1);
        assert_eq!(issues[0].severity, Severity::Error);
        assert_eq!(issues[0].slide, None);
        assert!(has_errors(&issues));
    }

    #[test]
    fn blank_normal_slide_is_flagged() {
        let p = Presentation {
            title: "Teste".into(),
            slides: vec![
                Slide::new_normal(1),
                Slide {
                    id: 2,
                    title: "Ok".into(),
                    body: "Texto".into(),
                    ..Default::default()
                },
            ],
            ..Default::default()
        };
        let issues = p.validate();
        assert_eq!(issues.len(), 1);
        assert_eq!(issues[0].slide, Some(0));
        assert_eq!(issues[0].severity, Severity::Error);
    }

    #[test]
    fn whitespace_only_slide_counts_as_blank() {
        let slide = Slide {
            title: "   ".into(),
            body: "\n\t ".into(),
            ..Default::default()
        };
        assert!(slide.is_blank());
    }

    #[test]
    fn choice_requires_two_filled_options() {
        let mut slide = Slide::new_choice(1);
        slide.title = "Pergunta".into();
        let p = Presentation {
            title: "T".into(),
            slides: vec![slide.clone()],
            ..Default::default()
        };
        // Três alternativas vazias -> erro de mínimo + 3 avisos.
        let issues = p.validate();
        assert!(has_errors(&issues));
        assert!(
            issues
                .iter()
                .any(|i| i.severity == Severity::Error && i.message.contains("duas alternativas"))
        );
        assert_eq!(
            issues
                .iter()
                .filter(|i| i.severity == Severity::Warning)
                .count(),
            3
        );

        slide.options = vec!["A".into(), "B".into(), "".into()];
        let p = Presentation {
            title: "T".into(),
            slides: vec![slide],
            ..Default::default()
        };
        let issues = p.validate();
        assert!(!has_errors(&issues));
        assert_eq!(issues.len(), 1);
        assert_eq!(issues[0].severity, Severity::Warning);
    }

    #[test]
    fn choice_without_title_but_with_options_is_valid() {
        let slide = Slide {
            id: 1,
            kind: SlideKind::Choice,
            options: vec!["Sim".into(), "Não".into()],
            ..Default::default()
        };
        let p = Presentation {
            title: "T".into(),
            slides: vec![slide],
            ..Default::default()
        };
        assert!(!has_errors(&p.validate()));
    }

    #[test]
    fn long_text_produces_warnings() {
        let p = Presentation {
            title: "T".into(),
            slides: vec![Slide {
                id: 1,
                title: "a".repeat(141),
                body: "b".repeat(901),
                ..Default::default()
            }],
            ..Default::default()
        };
        let issues = p.validate();
        assert_eq!(issues.len(), 2);
        assert!(issues.iter().all(|i| i.severity == Severity::Warning));
    }

    #[test]
    fn json_roundtrip_preserves_everything() {
        let demo = Presentation::demo();
        let text = serde_json::to_string_pretty(&demo).unwrap();
        let back: Presentation = serde_json::from_str(&text).unwrap();
        assert_eq!(demo, back);
    }

    #[test]
    fn missing_optional_fields_use_defaults() {
        let json = r#"{
            "title": "Minimal",
            "slides": [
                { "title": "Olá", "body": "Mundo" },
                { "title": "Escolha", "kind": "choice", "options": ["A", "B"] }
            ]
        }"#;
        let p: Presentation = serde_json::from_str(json).unwrap();
        assert_eq!(p.schema, SCHEMA_VERSION);
        assert_eq!(p.theme, ThemeId::Missal);
        assert_eq!(p.author, "");
        assert_eq!(p.slides[0].kind, SlideKind::Normal);
        assert_eq!(p.slides[1].kind, SlideKind::Choice);
        assert_eq!(p.slides[1].options, vec!["A", "B"]);
        // Arquivos antigos não têm imagem de fundo.
        assert!(p.background_image.is_none());
    }

    #[test]
    fn presentation_background_image_roundtrips() {
        let mut p = Presentation::new_empty();
        p.background_image = Some(r"C:\imagens\fundo.png".to_string());
        let json = serde_json::to_string(&p).unwrap();
        assert!(json.contains("background_image"));
        let loaded: Presentation = serde_json::from_str(&json).unwrap();
        assert_eq!(
            loaded.background_image.as_deref(),
            Some(r"C:\imagens\fundo.png")
        );
    }

    #[test]
    fn next_slide_id_is_max_plus_one() {
        let demo = Presentation::demo();
        let max = demo.slides.iter().map(|s| s.id).max().unwrap();
        assert_eq!(demo.next_slide_id(), max + 1);
        assert_eq!(Presentation::default().next_slide_id(), 1);
    }

    #[test]
    fn slide_list_operations_work() {
        let mut p = Presentation::new_empty();
        assert_eq!(p.slides.len(), 1);

        let idx = p.insert_slide(1, Slide::new_normal(2));
        assert_eq!(idx, 1);
        assert_eq!(p.slides.len(), 2);

        // Inserir além do fim é limitado ao fim.
        let idx = p.insert_slide(99, Slide::new_normal(3));
        assert_eq!(idx, 2);
        assert_eq!(p.slides[2].id, 3);

        let dup = p.duplicate_slide(0).unwrap();
        assert_eq!(dup, 1);
        assert_eq!(p.slides.len(), 4);
        assert_eq!(p.slides[1].id, 4);
        assert_eq!(p.slides[1].title, p.slides[0].title);

        // Mover para cima e para baixo.
        assert_eq!(p.move_slide(0, 1), Some(1));
        assert_eq!(p.slides[0].id, 4);
        assert_eq!(p.move_slide(0, -1), Some(0)); // já no topo: fica parado
        assert_eq!(p.move_slide(99, -1), None);

        let removed = p.remove_slide(0).unwrap();
        assert_eq!(removed.id, 4);
        assert_eq!(p.slides.len(), 3);
        assert!(p.remove_slide(99).is_none());
    }

    #[test]
    fn display_title_falls_back_to_number() {
        let mut slide = Slide::new_normal(1);
        assert_eq!(slide.display_title(3), "Slide 3");
        slide.title = "  Santo Antônio  ".into();
        assert_eq!(slide.display_title(3), "Santo Antônio");
    }

    fn slide_with(title: &str, body: &str) -> Slide {
        Slide {
            title: title.to_string(),
            body: body.to_string(),
            ..Default::default()
        }
    }

    #[test]
    fn structure_presets_have_expected_sections() {
        assert_eq!(
            StructurePreset::Padrao.sections(),
            &[SECTION_INICIAIS, SECTION_EUCARISTICA, SECTION_FINAIS]
        );
        assert_eq!(
            StructurePreset::Alternativo.sections(),
            &[SECTION_INICIAIS, SECTION_PALAVRA, SECTION_FINAIS]
        );
        assert_eq!(
            StructurePreset::Completo.sections(),
            &[
                SECTION_INICIAIS,
                SECTION_PALAVRA,
                SECTION_EUCARISTICA,
                SECTION_FINAIS
            ]
        );
        assert_eq!(StructurePreset::default(), StructurePreset::Padrao);
        assert_eq!(StructurePreset::ALL.len(), 3);
    }

    #[test]
    fn structure_parse_accepts_accented_and_ascii_names() {
        assert_eq!(
            StructurePreset::parse("Padrão"),
            Some(StructurePreset::Padrao)
        );
        assert_eq!(
            StructurePreset::parse("padrao"),
            Some(StructurePreset::Padrao)
        );
        assert_eq!(
            StructurePreset::parse("ALTERNATIVO"),
            Some(StructurePreset::Alternativo)
        );
        assert_eq!(
            StructurePreset::parse("alternativo"),
            Some(StructurePreset::Alternativo)
        );
        assert_eq!(
            StructurePreset::parse("completo"),
            Some(StructurePreset::Completo)
        );
        assert_eq!(StructurePreset::parse("xyz"), None);
    }

    #[test]
    fn normalize_text_strips_accents_and_extra_spaces() {
        assert_eq!(
            normalize_text("  Oração  Eucarística   III "),
            "oracao eucaristica iii"
        );
        assert_eq!(normalize_text("ACLAMAÇÃO"), "aclamacao");
        assert_eq!(normalize_text("Bênção Final"), "bencao final");
        assert_eq!(normalize_text("Ação de Graças"), "acao de gracas");
    }

    #[test]
    fn classify_section_detects_all_canonical_sections() {
        let cases: [(&str, &str, &str); 14] = [
            ("CANTO DE ABERTURA", "", SECTION_INICIAIS),
            ("ATO PENITENCIAL", "", SECTION_INICIAIS),
            ("HINO DE LOUVOR (Banda Capella)", "", SECTION_INICIAIS),
            ("COLETA", "", SECTION_INICIAIS),
            ("PRIMEIRA LEITURA", "(Eclo 3,3-7)", SECTION_PALAVRA),
            ("SALMO 22 / 23", "(4º Domingo da Páscoa)", SECTION_PALAVRA),
            ("ACLAMAÇÃO", "Aleluia!", SECTION_PALAVRA),
            ("EVANGELHO", "(Jo 10,1-10)", SECTION_PALAVRA),
            ("PROFISSÃO DE FÉ", "", SECTION_PALAVRA),
            (
                "PRECES DA COMUNIDADE",
                "— Cristo, Bom Pastor...",
                SECTION_PALAVRA,
            ),
            (
                "PÃO E VINHO (Ministério Amor e Adoração)",
                "",
                SECTION_EUCARISTICA,
            ),
            ("ORAÇÃO EUCARÍSTICA III", "", SECTION_EUCARISTICA),
            (
                "SANTO (Pe. Pedro Brito)",
                "1- Santo, Santo, Santo, Senhor Deus do Universo!",
                SECTION_EUCARISTICA,
            ),
            ("BÊNÇÃO FINAL", "", SECTION_FINAIS),
        ];
        for (title, body, expected) in cases {
            assert_eq!(
                classify_section(&slide_with(title, body)),
                Some(expected),
                "título={title:?} corpo={body:?}"
            );
        }
        // Canto final e Aves Maria também em Ritos Finais.
        assert_eq!(
            classify_section(&slide_with("CANTO FINAL", "")),
            Some(SECTION_FINAIS)
        );
        assert_eq!(
            classify_section(&slide_with("", "Ave Maria, cheia de graça")),
            Some(SECTION_FINAIS)
        );
    }

    #[test]
    fn classify_section_does_not_false_positive_on_saints_or_songs() {
        // "SANTO EXPEDITO" não é o Sanctus; "BOM PASTOR" é só um canto.
        assert_eq!(classify_section(&slide_with("SANTO EXPEDITO", "")), None);
        assert_eq!(classify_section(&slide_with("SOU BOM PASTOR", "")), None);
        assert_eq!(
            classify_section(&slide_with("AS PROMESSAS DO BOM PASTOR", "")),
            None
        );
        assert_eq!(
            classify_section(&slide_with(
                "",
                "Atendei propício às preces desta família, que reunistes em vossa presença."
            )),
            None
        );
        // Alternativas de um slide de seleção também contam.
        let choice = Slide {
            title: "Mistério da Fé".into(),
            options: vec!["Anunciamos, Senhor, a vossa morte".into()],
            kind: SlideKind::Choice,
            ..Default::default()
        };
        assert_eq!(classify_section(&choice), Some(SECTION_EUCARISTICA));
    }

    fn missa_example() -> Presentation {
        Presentation {
            title: "Missa".into(),
            slides: vec![
                slide_with(
                    "4º DOMINGO DA PÁSCOA",
                    "PRIMEIRA LEITURA\nApóstolos 2,14a.36-41",
                ),
                slide_with("CANTO DE ABERTURA", ""),
                slide_with("ATO PENITENCIAL", ""),
                slide_with("HINO DE LOUVOR", ""),
                slide_with("SALMO 22 / 23", "O Senhor é o pastor que me conduz."),
                slide_with("EVANGELHO", "João 10,1-10"),
                slide_with("PROFISSÃO DE FÉ", ""),
                slide_with("PÃO E VINHO", ""),
                slide_with("ORAÇÃO EUCARÍSTICA III", ""),
                slide_with("SANTO", "Santo, Santo, Santo!"),
                slide_with("PAI NOSSO", ""),
                slide_with("CORDEIRO DE DEUS", ""),
                slide_with("COMUNHÃO", ""),
                slide_with("BÊNÇÃO FINAL", ""),
                slide_with("CANTO FINAL", ""),
            ],
            ..Default::default()
        }
    }

    #[test]
    fn apply_structure_padrao_folds_middle_into_eucharistic_liturgy() {
        let mut p = missa_example();
        let report = p.apply_structure(StructurePreset::Padrao);
        assert_eq!(p.structure, StructurePreset::Padrao);
        let expected: Vec<&str> = vec![
            SECTION_INICIAIS,    // capa
            SECTION_INICIAIS,    // canto de abertura
            SECTION_INICIAIS,    // ato penitencial
            SECTION_INICIAIS,    // hino de louvor
            SECTION_EUCARISTICA, // salmo (palavra) -> meio
            SECTION_EUCARISTICA, // evangelho -> meio
            SECTION_EUCARISTICA, // profissão de fé -> meio
            SECTION_EUCARISTICA, // pão e vinho
            SECTION_EUCARISTICA, // oração eucarística
            SECTION_EUCARISTICA, // santo
            SECTION_EUCARISTICA, // pai nosso
            SECTION_EUCARISTICA, // cordeiro
            SECTION_EUCARISTICA, // comunhão
            SECTION_FINAIS,      // bênção final
            SECTION_FINAIS,      // canto final
        ];
        let actual: Vec<&str> = p.slides.iter().map(|s| s.section.as_str()).collect();
        assert_eq!(actual, expected);
        assert_eq!(
            report.counts,
            vec![
                (SECTION_INICIAIS.to_string(), 4),
                (SECTION_EUCARISTICA.to_string(), 9),
                (SECTION_FINAIS.to_string(), 2),
            ]
        );
        assert_eq!(report.total(), 15);
        assert_eq!(
            report.summary(),
            "Ritos Iniciais (4) · Liturgia Eucarística (9) · Ritos Finais (2)"
        );
    }

    #[test]
    fn apply_structure_alternativo_uses_liturgy_of_the_word_as_middle() {
        let mut p = missa_example();
        let report = p.apply_structure(StructurePreset::Alternativo);
        let actual: Vec<&str> = p.slides.iter().map(|s| s.section.as_str()).collect();
        assert_eq!(actual[4], SECTION_PALAVRA); // salmo
        assert_eq!(actual[8], SECTION_PALAVRA); // oração eucarística
        assert_eq!(actual[13], SECTION_FINAIS);
        assert_eq!(
            report.counts,
            vec![
                (SECTION_INICIAIS.to_string(), 4),
                (SECTION_PALAVRA.to_string(), 9),
                (SECTION_FINAIS.to_string(), 2),
            ]
        );
    }

    #[test]
    fn apply_structure_completo_keeps_all_four_sections() {
        let mut p = missa_example();
        let report = p.apply_structure(StructurePreset::Completo);
        let actual: Vec<&str> = p.slides.iter().map(|s| s.section.as_str()).collect();
        assert_eq!(actual[4], SECTION_PALAVRA);
        assert_eq!(actual[5], SECTION_PALAVRA);
        assert_eq!(actual[6], SECTION_PALAVRA);
        assert_eq!(actual[7], SECTION_EUCARISTICA);
        assert_eq!(actual[8], SECTION_EUCARISTICA);
        assert_eq!(
            report.counts,
            vec![
                (SECTION_INICIAIS.to_string(), 4),
                (SECTION_PALAVRA.to_string(), 3),
                (SECTION_EUCARISTICA.to_string(), 6),
                (SECTION_FINAIS.to_string(), 2),
            ]
        );
    }

    #[test]
    fn slides_without_keywords_inherit_previous_section() {
        let mut p = Presentation {
            title: "Missa".into(),
            slides: vec![
                slide_with("CANTO DE ABERTURA", ""),
                slide_with("Glória! Glória! Glória!", "Glória a Deus nas alturas"), // casa com Iniciais
                slide_with("Música desconhecida", "letra qualquer sem palavra-chave"),
                slide_with("EVANGELHO", "João 10,1-10"),
                slide_with("Cantiga qualquer", "sem palavra-chave"),
                slide_with("BÊNÇÃO FINAL", ""),
            ],
            ..Default::default()
        };
        p.apply_structure(StructurePreset::Completo);
        let actual: Vec<&str> = p.slides.iter().map(|s| s.section.as_str()).collect();
        assert_eq!(
            actual,
            vec![
                SECTION_INICIAIS,
                SECTION_INICIAIS,
                SECTION_INICIAIS, // herda Iniciais
                SECTION_PALAVRA,
                SECTION_PALAVRA, // herda Palavra
                SECTION_FINAIS,
            ]
        );
    }

    #[test]
    fn first_slide_goes_to_first_section_when_title_has_no_marker() {
        let mut p = Presentation {
            title: "Missa".into(),
            slides: vec![
                slide_with("Tema da celebração", "PRIMEIRA LEITURA\nEVANGELHO"),
                slide_with("EVANGELHO", "João 10,1-10"),
            ],
            ..Default::default()
        };
        p.apply_structure(StructurePreset::Completo);
        assert_eq!(p.slides[0].section, SECTION_INICIAIS);
        assert_eq!(p.slides[1].section, SECTION_PALAVRA);

        // Se o próprio título do primeiro slide indicar uma seção, ela é respeitada.
        let mut p2 = Presentation {
            title: "Missa".into(),
            slides: vec![slide_with("PRIMEIRA LEITURA", "Gn 1,1")],
            ..Default::default()
        };
        p2.apply_structure(StructurePreset::Completo);
        assert_eq!(p2.slides[0].section, SECTION_PALAVRA);
    }

    #[test]
    fn apply_structure_is_deterministic_when_reapplied() {
        let mut p = missa_example();
        p.apply_structure(StructurePreset::Padrao);
        let first: Vec<String> = p.slides.iter().map(|s| s.section.clone()).collect();
        p.apply_structure(StructurePreset::Completo);
        p.apply_structure(StructurePreset::Padrao);
        let second: Vec<String> = p.slides.iter().map(|s| s.section.clone()).collect();
        assert_eq!(first, second);
    }

    #[test]
    fn apply_structure_on_empty_presentation_is_safe() {
        let mut p = Presentation::default();
        let report = p.apply_structure(StructurePreset::Padrao);
        assert_eq!(report.total(), 0);
        assert!(p.slides.is_empty());
    }

    #[test]
    fn new_with_structure_creates_one_slide_per_section() {
        let p = Presentation::new_with_structure(StructurePreset::Padrao);
        assert_eq!(p.slides.len(), 3);
        assert_eq!(p.title, "Missa");
        assert_eq!(p.structure, StructurePreset::Padrao);
        let titles: Vec<&str> = p.slides.iter().map(|s| s.title.as_str()).collect();
        assert_eq!(
            titles,
            vec![SECTION_INICIAIS, SECTION_EUCARISTICA, SECTION_FINAIS]
        );
        assert!(p.slides.iter().all(|s| !s.is_blank()));
        assert!(p.validate().is_empty());

        let p2 = Presentation::new_with_structure(StructurePreset::Completo);
        assert_eq!(p2.slides.len(), 4);
        assert_eq!(p2.slides[1].section, SECTION_PALAVRA);
    }

    #[test]
    fn section_groups_merge_consecutive_slides() {
        let mut p = missa_example();
        p.apply_structure(StructurePreset::Completo);
        let groups = p.section_groups();
        let labels: Vec<&str> = groups.iter().map(|(label, _)| label.as_str()).collect();
        assert_eq!(
            labels,
            vec![
                SECTION_INICIAIS,
                SECTION_PALAVRA,
                SECTION_EUCARISTICA,
                SECTION_FINAIS
            ]
        );
        assert_eq!(groups[0].1.len(), 4);
        assert_eq!(groups[1].1, vec![4, 5, 6]);
        assert_eq!(groups[2].1.len(), 6);
        assert_eq!(groups[3].1, vec![13, 14]);
    }

    #[test]
    fn section_groups_handle_empty_section_and_repeated_sections() {
        let p = Presentation {
            title: "Missa".into(),
            slides: vec![
                slide_with("A", ""),
                Slide {
                    section: SECTION_INICIAIS.into(),
                    ..slide_with("B", "")
                },
                Slide {
                    section: SECTION_FINAIS.into(),
                    ..slide_with("C", "")
                },
                Slide {
                    section: SECTION_INICIAIS.into(),
                    ..slide_with("D", "")
                },
            ],
            ..Default::default()
        };
        let groups = p.section_groups();
        assert_eq!(groups.len(), 4);
        assert_eq!(groups[0].0, NO_SECTION_LABEL);
        assert_eq!(groups[1].0, SECTION_INICIAIS);
        assert_eq!(groups[2].0, SECTION_FINAIS);
        assert_eq!(groups[3].0, SECTION_INICIAIS);
    }

    #[test]
    fn missing_section_and_structure_fields_use_defaults() {
        let json = r#"{ "title": "Missa", "slides": [ { "title": "Olá", "body": "Mundo" } ] }"#;
        let p: Presentation = serde_json::from_str(json).unwrap();
        assert_eq!(p.structure, StructurePreset::Padrao);
        assert_eq!(p.slides[0].section, "");
    }

    #[test]
    fn json_roundtrip_preserves_sections_and_structure() {
        let mut p = missa_example();
        p.apply_structure(StructurePreset::Completo);
        let text = serde_json::to_string_pretty(&p).unwrap();
        let back: Presentation = serde_json::from_str(&text).unwrap();
        assert_eq!(p, back);
        assert!(text.contains("\"structure\": \"completo\""));
        assert!(text.contains("\"section\": \"Liturgia da Palavra\""));
    }
}
