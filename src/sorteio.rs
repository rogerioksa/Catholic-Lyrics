use std::collections::HashSet;
use std::path::{Path, PathBuf};

use rand::Rng;
use serde::{Deserialize, Serialize};

pub const BINGO_MAX: u32 = 90;
/// Quantidade mínima de bolas do Bingo (uma por letra B-I-N-G-O).
pub const BINGO_MIN_BALLS: u32 = 5;
/// Quantidade máxima de bolas do Bingo.
pub const BINGO_MAX_BALLS: u32 = 90;
/// Quantidade padrão de bolas do Bingo (B-I-N-G-O com 15 números por letra).
pub const BINGO_DEFAULT_BALLS: u32 = 75;
pub const MAX_POOL_SIZE: usize = 100_000;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SorteioFonte {
    #[default]
    Faixa,
    Lista,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct SorteioConfig {
    pub imagem_fundo: Option<String>,
    pub fonte: SorteioFonte,
    pub minimo: u32,
    pub maximo: u32,
    pub numeros_lista: String,
    pub quantidade: usize,
    /// Inclui o número 0 no sorteio (“Zero (Preencher)”).
    pub incluir_zero: bool,
    /// Números ou faixas excluídos do sorteio (ex.: `8, 15, 40, 70, 20-30`).
    pub excluir: String,
}

impl Default for SorteioConfig {
    fn default() -> Self {
        Self {
            imagem_fundo: None,
            fonte: SorteioFonte::Faixa,
            minimo: 1,
            maximo: 100,
            numeros_lista: String::new(),
            quantidade: 1,
            incluir_zero: false,
            excluir: String::new(),
        }
    }
}

impl SorteioConfig {
    pub fn pool(&self) -> Result<Vec<u32>, String> {
        let mut numbers = match self.fonte {
            SorteioFonte::Faixa => {
                if self.minimo > self.maximo {
                    return Err("O início da faixa deve ser menor ou igual ao fim.".to_string());
                }
                let count = u64::from(self.maximo) - u64::from(self.minimo) + 1;
                if count > MAX_POOL_SIZE as u64 {
                    return Err(format!(
                        "A faixa pode conter no máximo {MAX_POOL_SIZE} números."
                    ));
                }
                (self.minimo..=self.maximo).collect()
            }
            SorteioFonte::Lista => parse_number_list(&self.numeros_lista)?,
        };
        if self.incluir_zero && !numbers.contains(&0) {
            if numbers.len() >= MAX_POOL_SIZE {
                return Err(format!(
                    "A lista pode conter no máximo {MAX_POOL_SIZE} números."
                ));
            }
            numbers.insert(0, 0);
        }
        let excluded = parse_exclusion_list(&self.excluir)?;
        if !excluded.is_empty() {
            numbers.retain(|number| !excluded.contains(number));
        }
        if numbers.is_empty() {
            return Err("Nenhum número disponível para sortear após as exclusões.".to_string());
        }
        if self.quantidade == 0 {
            return Err("Informe uma quantidade maior que zero.".to_string());
        }
        if self.quantidade > numbers.len() {
            return Err(format!(
                "A quantidade ({}) excede os {} números disponíveis.",
                self.quantidade,
                numbers.len()
            ));
        }
        Ok(numbers)
    }
}

/// Interpreta a lista de exclusões (“Excluir”): números e faixas separados por
/// vírgula, ponto e vírgula ou quebra de linha. Vazio devolve conjunto vazio.
pub fn parse_exclusion_list(input: &str) -> Result<HashSet<u32>, String> {
    let mut excluded = HashSet::new();
    for entry in input.split([',', ';', '\n', '\r']) {
        let entry = entry.trim();
        if entry.is_empty() {
            continue;
        }
        let normalized = entry.replace(['–', '—'], "-");
        if normalized.contains('-') {
            let mut endpoints = normalized.split('-');
            let start_text = endpoints.next().unwrap_or_default().trim();
            let end_text = endpoints.next().unwrap_or_default().trim();
            if endpoints.next().is_some() || start_text.is_empty() || end_text.is_empty() {
                return Err(format!("A faixa “{entry}” deve usar o formato início-fim."));
            }
            let start = start_text
                .parse::<u32>()
                .map_err(|_| format!("“{start_text}” não é um número inteiro válido."))?;
            let end = end_text
                .parse::<u32>()
                .map_err(|_| format!("“{end_text}” não é um número inteiro válido."))?;
            if start > end {
                return Err(format!(
                    "O início da faixa {start}-{end} deve ser menor ou igual ao fim."
                ));
            }
            if u64::from(end) - u64::from(start) + 1 > MAX_POOL_SIZE as u64 {
                return Err(format!(
                    "A lista de exclusões pode conter no máximo {MAX_POOL_SIZE} números."
                ));
            }
            for number in start..=end {
                excluded.insert(number);
            }
        } else {
            for token in entry.split_whitespace() {
                let number = token
                    .parse::<u32>()
                    .map_err(|_| format!("“{token}” não é um número inteiro válido."))?;
                excluded.insert(number);
            }
        }
    }
    Ok(excluded)
}

pub fn parse_number_list(input: &str) -> Result<Vec<u32>, String> {
    let mut numbers = Vec::new();
    let mut unique = HashSet::new();
    for entry in input.split([',', ';', '\n', '\r']) {
        let entry = entry.trim();
        if entry.is_empty() {
            continue;
        }
        let normalized = entry.replace(['–', '—'], "-");
        if normalized.contains('-') {
            let mut endpoints = normalized.split('-');
            let start_text = endpoints.next().unwrap_or_default().trim();
            let end_text = endpoints.next().unwrap_or_default().trim();
            if endpoints.next().is_some() || start_text.is_empty() || end_text.is_empty() {
                return Err(format!("A faixa “{entry}” deve usar o formato início-fim."));
            }
            let start = start_text
                .parse::<u32>()
                .map_err(|_| format!("“{start_text}” não é um número inteiro válido."))?;
            let end = end_text
                .parse::<u32>()
                .map_err(|_| format!("“{end_text}” não é um número inteiro válido."))?;
            if start > end {
                return Err(format!(
                    "O início da faixa {start}-{end} deve ser menor ou igual ao fim."
                ));
            }
            let range_size = u64::from(end) - u64::from(start) + 1;
            if range_size > (MAX_POOL_SIZE - numbers.len()) as u64 {
                return Err(format!(
                    "A lista pode conter no máximo {MAX_POOL_SIZE} números."
                ));
            }
            for number in start..=end {
                push_unique_number(number, &mut numbers, &mut unique)?;
            }
        } else {
            for token in entry.split_whitespace() {
                let number = token
                    .parse::<u32>()
                    .map_err(|_| format!("“{token}” não é um número inteiro válido."))?;
                push_unique_number(number, &mut numbers, &mut unique)?;
            }
        }
    }
    if numbers.is_empty() {
        return Err("Informe ao menos um número na lista.".to_string());
    }
    Ok(numbers)
}

fn push_unique_number(
    number: u32,
    numbers: &mut Vec<u32>,
    unique: &mut HashSet<u32>,
) -> Result<(), String> {
    if numbers.len() >= MAX_POOL_SIZE {
        return Err(format!(
            "A lista pode conter no máximo {MAX_POOL_SIZE} números."
        ));
    }
    if !unique.insert(number) {
        return Err(format!(
            "O número {number} aparece mais de uma vez na lista."
        ));
    }
    numbers.push(number);
    Ok(())
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct BingoConfig {
    pub imagem_fundo: Option<String>,
    /// Quantidade de bolas do Bingo (5 a 90; padrão 75 = B-I-N-G-O com 15 por letra).
    pub bolas: u32,
}

impl Default for BingoConfig {
    fn default() -> Self {
        Self {
            imagem_fundo: None,
            bolas: BINGO_DEFAULT_BALLS,
        }
    }
}

impl BingoConfig {
    /// Quantidade de bolas normalizada para o intervalo suportado.
    pub fn bolas_efetivas(&self) -> u32 {
        self.bolas.clamp(BINGO_MIN_BALLS, BINGO_MAX_BALLS)
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct ModulosConfig {
    pub sorteio: SorteioConfig,
    pub bingo: BingoConfig,
}

impl ModulosConfig {
    pub fn load(path: &Path) -> Result<Self, String> {
        if !path.exists() {
            return Ok(Self::default());
        }
        let json = std::fs::read_to_string(path)
            .map_err(|error| format!("Não foi possível ler {}: {error}", path.display()))?;
        serde_json::from_str(&json).map_err(|error| {
            format!(
                "Configuração de módulos inválida {}: {error}",
                path.display()
            )
        })
    }

    pub fn save(&self, path: &Path) -> Result<(), String> {
        let json = serde_json::to_string_pretty(self)
            .map_err(|error| format!("Não foi possível serializar os módulos: {error}"))?;
        if let Some(parent) = path.parent()
            && !parent.as_os_str().is_empty()
        {
            std::fs::create_dir_all(parent)
                .map_err(|error| format!("Não foi possível criar {}: {error}", parent.display()))?;
        }
        std::fs::write(path, json)
            .map_err(|error| format!("Não foi possível salvar {}: {error}", path.display()))
    }
}

pub fn default_modules_path() -> PathBuf {
    crate::library::default_library_base_dir().join("modulos.json")
}

pub fn bingo_pool(bolas: u32) -> Vec<u32> {
    (1..=bolas.clamp(BINGO_MIN_BALLS, BINGO_MAX_BALLS)).collect()
}

pub fn show_operator(app: &mut crate::app::CatholicLyricsApp, ui: &mut egui::Ui) {
    let ctx = ui.ctx().clone();
    crate::editor::show_editor(app, ui);
    if show_stage(app, &ctx) {
        close_number_stage(app, &ctx);
    }
}

fn show_stage(app: &mut crate::app::CatholicLyricsApp, ctx: &egui::Context) -> bool {
    if !app.module_stage_open {
        return false;
    }
    let bingo_mode = app.mode == crate::app::Mode::Bingo;
    let stage_id = egui::ViewportId::from_hash_of("slides-number-module-stage");
    let builder = egui::ViewportBuilder::default()
        .with_title(if bingo_mode {
            "Catholic Lyrics · Bingo".to_string()
        } else {
            "Catholic Lyrics · Sorteio".to_string()
        })
        .with_min_inner_size([480.0, 270.0])
        .with_monitor(app.presenter.stage_monitor.unwrap_or(1))
        .with_fullscreen(true)
        .with_decorations(false);
    let mut exit_requested = false;
    ctx.show_viewport_immediate(stage_id, builder, |ui, _class| {
        let background = if bingo_mode {
            app.modulos.bingo.imagem_fundo.as_deref()
        } else {
            app.modulos.sorteio.imagem_fundo.as_deref()
        };
        ui.painter()
            .rect_filled(ui.max_rect(), 0.0, egui::Color32::BLACK);
        if let Some(path) = background {
            crate::avisos::draw_image(ui, path);
        }
        ui.painter().rect_filled(
            ui.max_rect(),
            0.0,
            egui::Color32::from_rgba_unmultiplied(0, 0, 0, 115),
        );
        if bingo_mode {
            draw_bingo_board(
                ui,
                ui.max_rect(),
                app.bingo_draw.as_ref(),
                app.modulos.bingo.bolas_efetivas(),
            );
        } else {
            draw_numbers(
                ui,
                "SORTEIO",
                app.sorteio_draw.as_ref(),
                app.module_history_page,
            );
        }
        exit_requested = ui.input(|input| {
            input.key_pressed(egui::Key::Escape) || input.viewport().close_requested()
        });
    });
    exit_requested
}

fn draw_numbers(ui: &mut egui::Ui, title: &str, draw: Option<&NumberDraw>, requested_page: usize) {
    let rect = ui.max_rect();
    let painter = ui.painter();
    let height = rect.height();
    painter.text(
        egui::pos2(rect.center().x, rect.top() + height * 0.075),
        egui::Align2::CENTER_CENTER,
        title,
        egui::FontId::proportional((height * 0.055).clamp(34.0, 68.0)),
        egui::Color32::WHITE,
    );

    let history = draw.map(NumberDraw::drawn).unwrap_or_default();
    let latest = history.last().copied();
    painter.text(
        egui::pos2(rect.center().x, rect.top() + height * 0.32),
        egui::Align2::CENTER_CENTER,
        latest.map_or_else(|| "—".to_string(), |number| number.to_string()),
        egui::FontId::proportional((height * 0.25).clamp(100.0, 280.0)),
        egui::Color32::from_rgb(255, 215, 90),
    );

    if history.is_empty() {
        painter.text(
            egui::pos2(rect.center().x, rect.top() + height * 0.49),
            egui::Align2::CENTER_CENTER,
            "Aguardando o primeiro número",
            egui::FontId::proportional((height * 0.035).clamp(24.0, 42.0)),
            egui::Color32::WHITE,
        );
        return;
    }

    let page_count = history.len().div_ceil(90);
    let page = requested_page.min(page_count - 1);
    let start = page * 90;
    let end = (start + 90).min(history.len());
    let shown = &history[start..end];
    let history_title = format!("NÚMEROS SORTEADOS · PÁGINA {} DE {}", page + 1, page_count);
    painter.text(
        egui::pos2(rect.center().x, rect.top() + height * 0.565),
        egui::Align2::CENTER_CENTER,
        history_title,
        egui::FontId::proportional((height * 0.027).clamp(18.0, 30.0)),
        egui::Color32::WHITE,
    );

    let columns = shown.len().min(10);
    let tile_h = (height * 0.035).clamp(24.0, 44.0);
    let gap = (height * 0.0045).clamp(3.0, 6.0);
    let tile_w =
        ((rect.width() - 80.0 - gap * (columns as f32 - 1.0)) / columns as f32).min(tile_h * 2.15);
    let grid_w = columns as f32 * tile_w + (columns as f32 - 1.0) * gap;
    let start_x = rect.center().x - grid_w / 2.0;
    let start_y = rect.top() + height * 0.61;
    for (index, number) in shown.iter().enumerate() {
        let row = index / columns;
        let column = index % columns;
        let tile = egui::Rect::from_min_size(
            egui::pos2(
                start_x + column as f32 * (tile_w + gap),
                start_y + row as f32 * (tile_h + gap),
            ),
            egui::vec2(tile_w, tile_h),
        );
        let current = Some(*number) == latest;
        painter.rect_filled(
            tile,
            7.0,
            if current {
                egui::Color32::from_rgb(145, 105, 25)
            } else {
                egui::Color32::from_rgba_unmultiplied(25, 30, 42, 220)
            },
        );
        painter.rect_stroke(
            tile,
            7.0,
            egui::Stroke::new(
                1.0,
                if current {
                    egui::Color32::from_rgb(255, 215, 90)
                } else {
                    egui::Color32::from_gray(170)
                },
            ),
            egui::StrokeKind::Inside,
        );
        painter.text(
            tile.center(),
            egui::Align2::CENTER_CENTER,
            number.to_string(),
            egui::FontId::proportional((tile_h * 0.58).clamp(17.0, 29.0)),
            egui::Color32::WHITE,
        );
    }
}

/// Desenha o tabuleiro do Bingo no estilo B-I-N-G-O: 5 colunas coloridas (uma
/// por letra) com os números em faixas iguais — 75 bolas = 15 por coluna
/// (B 1–15, I 16–30, N 31–45, G 46–60, O 61–75). Os sorteados mudam de cor e
/// o último sorteado é destacado.
pub fn draw_bingo_board(ui: &egui::Ui, rect: egui::Rect, draw: Option<&NumberDraw>, bolas: u32) {
    if rect.width() < 20.0 || rect.height() < 20.0 {
        return;
    }
    let painter = ui.painter_at(rect);
    let bolas = bolas.clamp(BINGO_MIN_BALLS, BINGO_MAX_BALLS);
    let drawn: HashSet<u32> = draw
        .map(|draw| draw.drawn().iter().copied().collect())
        .unwrap_or_default();
    let latest = draw.and_then(|draw| draw.drawn().last().copied());

    const LETTERS: [&str; 5] = ["B", "I", "N", "G", "O"];
    let colors = [
        egui::Color32::from_rgb(0x1F, 0x77, 0xB5),
        egui::Color32::from_rgb(0x2E, 0x8B, 0x57),
        egui::Color32::from_rgb(0xD9, 0x82, 0x0E),
        egui::Color32::from_rgb(0x25, 0x63, 0xEB),
        egui::Color32::from_rgb(0xDC, 0x26, 0x48),
    ];

    let margin_x = (rect.width() * 0.02).clamp(6.0, 60.0);
    let margin_y = (rect.height() * 0.025).clamp(4.0, 40.0);
    let gap = (rect.width() * 0.006).clamp(2.0, 12.0);
    let col_w = ((rect.width() - margin_x * 2.0 - gap * 4.0) / 5.0).max(10.0);
    let rows = bolas.div_ceil(5) as usize;
    let header_h = (rect.height() * 0.075).clamp(14.0, 78.0);
    let top = rect.top() + margin_y;
    let grid_top = top + header_h + gap;
    let grid_bottom = rect.bottom() - margin_y;
    let row_h =
        ((grid_bottom - grid_top - gap * (rows.saturating_sub(1)) as f32) / rows as f32).max(4.0);

    for (column, letter) in LETTERS.iter().enumerate() {
        let x = rect.left() + margin_x + column as f32 * (col_w + gap);
        let header = egui::Rect::from_min_size(egui::pos2(x, top), egui::vec2(col_w, header_h));
        painter.rect_filled(header, 5.0, colors[column]);
        painter.text(
            header.center(),
            egui::Align2::CENTER_CENTER,
            *letter,
            egui::FontId::proportional((header_h * 0.62).clamp(9.0, 68.0)),
            egui::Color32::WHITE,
        );
        for row in 0..rows {
            let number = (column * rows + row + 1) as u32;
            if number > bolas {
                break;
            }
            let y = grid_top + row as f32 * (row_h + gap);
            let tile = egui::Rect::from_min_size(egui::pos2(x, y), egui::vec2(col_w, row_h));
            let is_drawn = drawn.contains(&number);
            let is_latest = latest == Some(number);
            let fill = if is_latest {
                egui::Color32::from_rgb(0xFF, 0xD7, 0x5A)
            } else if is_drawn {
                egui::Color32::from_rgb(0x2B, 0x30, 0x40)
            } else {
                egui::Color32::from_rgb(0xF2, 0xF2, 0xF2)
            };
            painter.rect_filled(tile, 3.0, fill);
            painter.rect_stroke(
                tile,
                3.0,
                egui::Stroke::new(
                    1.0,
                    if is_drawn {
                        colors[column]
                    } else {
                        egui::Color32::from_gray(205)
                    },
                ),
                egui::StrokeKind::Inside,
            );
            let text_color = if is_latest {
                egui::Color32::from_rgb(0x1B, 0x14, 0x08)
            } else if is_drawn {
                egui::Color32::WHITE
            } else {
                egui::Color32::from_rgb(0x33, 0x33, 0x33)
            };
            painter.text(
                tile.center(),
                egui::Align2::CENTER_CENTER,
                number.to_string(),
                egui::FontId::proportional((row_h * 0.6).clamp(6.0, 42.0)),
                text_color,
            );
        }
    }
}

/// Lista dos números já sorteados (chips), com o último destacado.
pub fn show_drawn_list(
    ui: &mut egui::Ui,
    id_salt: &str,
    drawn: &[u32],
    total: usize,
    max_height: f32,
) {
    ui.horizontal_wrapped(|ui| {
        ui.label(egui::RichText::new(format!("Números sorteados ({})", drawn.len())).strong());
        ui.weak(format!("de {total}"));
    });
    if drawn.is_empty() {
        ui.weak("Nenhum número sorteado ainda.");
        return;
    }
    let latest = drawn.last().copied();
    egui::ScrollArea::vertical()
        .id_salt(id_salt)
        .max_height(max_height)
        .auto_shrink([false, false])
        .show(ui, |ui| {
            ui.horizontal_wrapped(|ui| {
                for number in drawn {
                    let is_latest = Some(*number) == latest;
                    let fill = if is_latest {
                        egui::Color32::from_rgb(0xFF, 0xD7, 0x5A)
                    } else {
                        ui.visuals().widgets.inactive.bg_fill
                    };
                    let text = if is_latest {
                        egui::RichText::new(format!("{number:02}"))
                            .monospace()
                            .strong()
                            .color(egui::Color32::from_rgb(0x1B, 0x14, 0x08))
                    } else {
                        egui::RichText::new(format!("{number:02}"))
                            .monospace()
                            .strong()
                    };
                    egui::Frame::new()
                        .fill(fill)
                        .corner_radius(4.0)
                        .inner_margin(egui::Margin::symmetric(6, 2))
                        .show(ui, |ui| {
                            ui.label(text);
                        });
                }
            });
        });
}

pub(crate) fn show_sorteio_controls(app: &mut crate::app::CatholicLyricsApp, ui: &mut egui::Ui) {
    let mut exit = false;
    ui.group(|ui| {
        ui.heading("Controle do sorteio");
        let drawn = app
            .sorteio_draw
            .as_ref()
            .map_or(0, |draw| draw.drawn().len());
        let finished = app
            .sorteio_draw
            .as_ref()
            .is_none_or(NumberDraw::is_finished);
        let total = app.modulos.sorteio.quantidade;
        ui.label(format!("{drawn} de {total} números sorteados"));
        ui.horizontal(|ui| {
            if ui
                .add_enabled(!finished, egui::Button::new("Sortear próximo número"))
                .clicked()
            {
                app.draw_next_sorteio_number();
            }
            if ui.button("Reiniciar sequência").clicked() {
                app.start_sorteio();
            }
            if ui.button("Encerrar projeção").clicked() {
                exit = true;
            }
        });
        if finished {
            ui.label("Sequência concluída.");
        }
        show_history_paging_controls(app, ui);
    });
    if exit {
        close_number_stage(app, ui.ctx());
    }
}

pub(crate) fn show_bingo_controls(app: &mut crate::app::CatholicLyricsApp, ui: &mut egui::Ui) {
    let mut exit = false;
    let bolas = app.modulos.bingo.bolas_efetivas();
    ui.group(|ui| {
        ui.heading(format!("Controle do Bingo · 1 a {bolas}"));
        ui.horizontal(|ui| {
            ui.radio_value(&mut app.bingo_auto, true, "Chamadas pelo sistema");
            ui.radio_value(&mut app.bingo_auto, false, "Entrada manual");
        });
        ui.add_space(6.0);
        if app.bingo_auto {
            let can_draw = app
                .bingo_draw
                .as_ref()
                .is_some_and(|draw| !draw.is_finished());
            if ui
                .add_enabled(
                    can_draw,
                    egui::Button::new(egui::RichText::new("Sortear").strong()),
                )
                .clicked()
            {
                app.draw_next_bingo_number();
            }
        } else {
            ui.horizontal(|ui| {
                let response = ui.add(
                    egui::TextEdit::singleline(&mut app.bingo_manual_input)
                        .hint_text(format!("Digite um número de 1 a {bolas}"))
                        .desired_width(220.0),
                );
                let submit = ui.button("Exibir número").clicked()
                    || (response.lost_focus()
                        && ui.input(|input| input.key_pressed(egui::Key::Enter)));
                if submit {
                    match app.draw_manual_bingo_number() {
                        Ok(_) => app.module_control_error = None,
                        Err(error) => app.module_control_error = Some(error),
                    }
                }
            });
        }
        let drawn = app.bingo_draw.as_ref().map_or(0, |draw| draw.drawn().len());
        ui.label(format!("{drawn} de {bolas} números chamados"));
        if app.bingo_draw.as_ref().is_some_and(NumberDraw::is_finished) {
            ui.label("Todos os números já foram chamados.");
        }
        ui.horizontal(|ui| {
            if ui.button("Nova partida").clicked() {
                let automatic = app.bingo_auto;
                app.start_bingo(automatic);
            }
            if ui.button("Encerrar projeção").clicked() {
                exit = true;
            }
        });
        if let Some(error) = &app.module_control_error {
            ui.colored_label(egui::Color32::LIGHT_RED, error);
        }
    });
    if exit {
        close_number_stage(app, ui.ctx());
    }
}

fn show_history_paging_controls(app: &mut crate::app::CatholicLyricsApp, ui: &mut egui::Ui) {
    let drawn_count = match app.mode {
        crate::app::Mode::Sorteio => app
            .sorteio_draw
            .as_ref()
            .map_or(0, |draw| draw.drawn().len()),
        crate::app::Mode::Bingo => app.bingo_draw.as_ref().map_or(0, |draw| draw.drawn().len()),
        _ => 0,
    };
    let pages = drawn_count.div_ceil(90).max(1);
    app.module_history_page = app.module_history_page.min(pages - 1);
    ui.horizontal(|ui| {
        let can_prev = app.module_history_page > 0;
        crate::icons::icon_slot(
            ui,
            crate::icons::Icon::ChevronLeft,
            14.0,
            if can_prev {
                ui.visuals().text_color()
            } else {
                ui.visuals().weak_text_color()
            },
        );
        if ui
            .add_enabled(can_prev, egui::Button::new("Histórico anterior"))
            .clicked()
        {
            app.module_history_page -= 1;
        }
        ui.label(format!(
            "Página {} de {} do histórico",
            app.module_history_page + 1,
            pages
        ));
        let can_next = app.module_history_page + 1 < pages;
        if ui
            .add_enabled(can_next, egui::Button::new("Histórico seguinte"))
            .clicked()
        {
            app.module_history_page += 1;
        }
        crate::icons::icon_slot(
            ui,
            crate::icons::Icon::ChevronRight,
            14.0,
            if can_next {
                ui.visuals().text_color()
            } else {
                ui.visuals().weak_text_color()
            },
        );
    });
}

fn close_number_stage(app: &mut crate::app::CatholicLyricsApp, ctx: &egui::Context) {
    app.exit_number_module();
    ctx.send_viewport_cmd_to(
        egui::ViewportId::from_hash_of("slides-number-module-stage"),
        egui::ViewportCommand::Close,
    );
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct NumberDraw {
    remaining: Vec<u32>,
    drawn: Vec<u32>,
    draw_limit: usize,
}

impl NumberDraw {
    pub fn new(numbers: Vec<u32>, draw_limit: usize) -> Result<Self, String> {
        if numbers.is_empty() {
            return Err("A sequência não contém números para sortear.".to_string());
        }
        if numbers.len() > MAX_POOL_SIZE {
            return Err(format!(
                "A sequência pode conter no máximo {MAX_POOL_SIZE} números."
            ));
        }
        if draw_limit == 0 || draw_limit > numbers.len() {
            return Err("A quantidade de sorteios deve caber na sequência.".to_string());
        }
        if numbers.iter().copied().collect::<HashSet<_>>().len() != numbers.len() {
            return Err("A sequência contém números repetidos.".to_string());
        }
        Ok(Self {
            remaining: numbers,
            drawn: Vec::with_capacity(draw_limit),
            draw_limit,
        })
    }

    pub fn draw_next(&mut self) -> Option<u32> {
        if self.is_finished() {
            return None;
        }
        let mut rng = rand::rng();
        let index = rng.random_range(0..self.remaining.len());
        Some(self.record_at(index))
    }

    pub fn draw_manual(&mut self, number: u32) -> Result<u32, String> {
        if self.is_finished() {
            return Err("Esta sequência de sorteio já terminou.".to_string());
        }
        let Some(index) = self
            .remaining
            .iter()
            .position(|candidate| *candidate == number)
        else {
            return Err(format!(
                "O número {number} não está disponível ou já foi sorteado."
            ));
        };
        Ok(self.record_at(index))
    }

    fn record_at(&mut self, index: usize) -> u32 {
        let number = self.remaining.swap_remove(index);
        self.drawn.push(number);
        number
    }

    pub fn drawn(&self) -> &[u32] {
        &self.drawn
    }

    pub fn remaining_count(&self) -> usize {
        self.remaining.len()
    }

    pub fn is_finished(&self) -> bool {
        self.drawn.len() >= self.draw_limit
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn custom_number_lists_accept_common_separators_and_reject_duplicates() {
        assert_eq!(parse_number_list("1, 3; 7\n10").unwrap(), vec![1, 3, 7, 10]);
        assert_eq!(
            parse_number_list("1 - 150, 250 - 350, 1000 - 1500").unwrap(),
            (1..=150)
                .chain(250..=350)
                .chain(1000..=1500)
                .collect::<Vec<_>>()
        );
        assert_eq!(
            parse_number_list("1–3; 5—7").unwrap(),
            vec![1, 2, 3, 5, 6, 7]
        );
        assert!(parse_number_list("").is_err());
        assert!(parse_number_list("1, dois, 3").is_err());
        assert!(parse_number_list("1, 2, 1").is_err());
        assert!(parse_number_list("1-5, 5-10").is_err());
        assert!(parse_number_list("5-1").is_err());
        assert!(parse_number_list("1-100001").is_err());
    }

    #[test]
    fn draw_config_builds_a_range_or_custom_pool_and_validates_count() {
        let range = SorteioConfig {
            fonte: SorteioFonte::Faixa,
            minimo: 4,
            maximo: 8,
            numeros_lista: String::new(),
            quantidade: 3,
            ..SorteioConfig::default()
        };
        assert_eq!(range.pool().unwrap(), vec![4, 5, 6, 7, 8]);

        let custom = SorteioConfig {
            fonte: SorteioFonte::Lista,
            numeros_lista: "12; 24; 36".into(),
            quantidade: 3,
            ..SorteioConfig::default()
        };
        assert_eq!(custom.pool().unwrap(), vec![12, 24, 36]);
        assert!(
            SorteioConfig {
                minimo: 9,
                maximo: 2,
                ..range
            }
            .pool()
            .is_err()
        );
        assert!(
            SorteioConfig {
                fonte: SorteioFonte::Lista,
                numeros_lista: "1,2".into(),
                quantidade: 3,
                ..SorteioConfig::default()
            }
            .pool()
            .is_err()
        );
    }

    #[test]
    fn random_draw_is_unique_and_stops_at_requested_quantity() {
        let mut draw = NumberDraw::new(vec![2, 4, 6, 8], 3).unwrap();
        let mut result = Vec::new();
        while let Some(number) = draw.draw_next() {
            result.push(number);
        }

        assert_eq!(result.len(), 3);
        assert_eq!(
            result
                .iter()
                .copied()
                .collect::<std::collections::HashSet<_>>()
                .len(),
            3
        );
        assert!(result.iter().all(|number| [2, 4, 6, 8].contains(number)));
        assert!(draw.is_finished());
    }

    #[test]
    fn manual_bingo_call_accepts_each_number_once_in_range() {
        let mut bingo = NumberDraw::new((1..=BINGO_MAX).collect(), BINGO_MAX as usize).unwrap();

        assert_eq!(bingo.draw_manual(37), Ok(37));
        assert!(bingo.draw_manual(37).is_err());
        assert!(bingo.draw_manual(0).is_err());
        assert!(bingo.draw_manual(BINGO_MAX + 1).is_err());
        assert_eq!(bingo.drawn(), &[37]);
    }

    #[test]
    fn default_bingo_range_is_one_through_configured_balls() {
        assert_eq!(
            bingo_pool(BINGO_DEFAULT_BALLS),
            (1..=75).collect::<Vec<_>>()
        );
        assert_eq!(bingo_pool(BINGO_MAX_BALLS), (1..=90).collect::<Vec<_>>());
        assert_eq!(BingoConfig::default().bolas, 75);
        assert_eq!(
            BingoConfig {
                bolas: 5,
                ..Default::default()
            }
            .bolas_efetivas(),
            5
        );
        assert_eq!(
            BingoConfig {
                bolas: 999,
                ..Default::default()
            }
            .bolas_efetivas(),
            90
        );
    }

    #[test]
    fn sorteio_config_excludes_numbers_and_includes_zero() {
        let config = SorteioConfig {
            minimo: 1,
            maximo: 20,
            incluir_zero: true,
            excluir: "8, 15, 20-30".into(),
            quantidade: 5,
            ..SorteioConfig::default()
        };
        let pool = config.pool().unwrap();
        assert_eq!(pool[0], 0);
        assert!(!pool.contains(&8));
        assert!(!pool.contains(&15));
        assert!(!pool.contains(&20));
        assert!(pool.contains(&19));
        assert_eq!(pool.len(), 18); // 0 + 1..=20 menos 8, 15 e 20

        let too_many = SorteioConfig {
            quantidade: 999,
            ..config
        };
        assert!(too_many.pool().is_err());

        assert_eq!(parse_exclusion_list("").unwrap().len(), 0);
        assert_eq!(
            parse_exclusion_list("8, 15, 40, 70, 20-30").unwrap().len(),
            4 + 11
        );
        assert!(parse_exclusion_list("8, x").is_err());
        assert!(parse_exclusion_list("30-20").is_err());
    }

    #[test]
    fn bingo_board_columns_follow_letter_ranges() {
        // 75 bolas: B 1–15, I 16–30, N 31–45, G 46–60, O 61–75.
        let bolas = 75u32;
        let rows = bolas.div_ceil(5) as usize;
        assert_eq!(rows, 15);
        let column_numbers = |column: usize| -> Vec<u32> {
            (0..rows)
                .map(|row| (column * rows + row + 1) as u32)
                .filter(|number| *number <= bolas)
                .collect()
        };
        assert_eq!(column_numbers(0), (1..=15).collect::<Vec<_>>());
        assert_eq!(column_numbers(1), (16..=30).collect::<Vec<_>>());
        assert_eq!(column_numbers(4), (61..=75).collect::<Vec<_>>());
    }

    #[test]
    fn module_configuration_roundtrips_background_and_draw_options() {
        let path =
            std::env::temp_dir().join(format!("slides-module-config-{}.json", std::process::id()));
        let config = ModulosConfig {
            sorteio: SorteioConfig {
                imagem_fundo: Some("fundo-sorteio.png".into()),
                fonte: SorteioFonte::Lista,
                numeros_lista: "5, 15, 25".into(),
                quantidade: 2,
                incluir_zero: true,
                excluir: "8, 15, 20-30".into(),
                ..SorteioConfig::default()
            },
            bingo: BingoConfig {
                imagem_fundo: Some("fundo-bingo.jpg".into()),
                bolas: 90,
            },
        };
        config.save(&path).unwrap();
        let loaded = ModulosConfig::load(&path).unwrap();
        let _ = std::fs::remove_file(path);

        assert_eq!(loaded, config);
    }

    #[test]
    fn old_module_config_without_new_fields_uses_defaults() {
        let old = r#"{"sorteio":{"imagem_fundo":null,"fonte":"faixa","minimo":1,"maximo":100,"numeros_lista":"","quantidade":1},"bingo":{"imagem_fundo":null}}"#;
        let config: ModulosConfig = serde_json::from_str(old).unwrap();
        assert!(!config.sorteio.incluir_zero);
        assert_eq!(config.sorteio.excluir, "");
        assert_eq!(config.bingo.bolas, BINGO_DEFAULT_BALLS);
    }
}
