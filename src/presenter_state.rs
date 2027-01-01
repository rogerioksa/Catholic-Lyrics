//! Estado do modo apresentador (independente da interface gráfica).
//!
//! O ponto central é o “instantâneo” (`active`): o que o público vê é uma cópia do
//! slide feita no momento em que ele foi ativado. Editar o slide original no editor
//! ao vivo **não** altera o que está no ar até o operador chamar
//! [`PresenterState::refresh_active`].

use std::time::{Duration, Instant};

use crate::model::{Presentation, Slide, SlideKind};

/// Duração de um alerta ao vivo.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum AlertDuration {
    /// Some após 10 segundos.
    #[default]
    Seconds10,
    /// Some após 30 segundos.
    Seconds30,
    /// Permanece até o operador dispensar.
    Permanent,
}

impl AlertDuration {
    /// Duração em segundos, ou `None` para permanente.
    pub fn seconds(self) -> Option<u64> {
        match self {
            AlertDuration::Seconds10 => Some(10),
            AlertDuration::Seconds30 => Some(30),
            AlertDuration::Permanent => None,
        }
    }

    /// Nome curto exibido na interface.
    pub fn label(self) -> &'static str {
        match self {
            AlertDuration::Seconds10 => "10 s",
            AlertDuration::Seconds30 => "30 s",
            AlertDuration::Permanent => "Permanente",
        }
    }
}

/// Onde o alerta ao vivo deve aparecer.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum AlertTarget {
    /// Apenas na tela de exibição (monitor do público).
    #[default]
    Stage,
    /// Apenas no monitor de retorno (Visão do Palco).
    Return,
    /// Nas duas telas.
    Both,
}

impl AlertTarget {
    /// Nome curto exibido na interface.
    pub fn label(self) -> &'static str {
        match self {
            AlertTarget::Stage => "Exibição",
            AlertTarget::Return => "Só retorno",
            AlertTarget::Both => "Ambos",
        }
    }

    /// `true` se o alerta deve ser desenhado na tela de exibição.
    pub fn shows_on_stage(self) -> bool {
        matches!(self, AlertTarget::Stage | AlertTarget::Both)
    }

    /// `true` se o alerta deve ser desenhado no retorno do palco.
    pub fn shows_on_return(self) -> bool {
        matches!(self, AlertTarget::Return | AlertTarget::Both)
    }
}

/// Mensagem temporária exibida por cima do slide, sem trocar o slide ativo.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LiveAlert {
    pub text: String,
    pub duration: AlertDuration,
    pub target: AlertTarget,
    /// Instante em que o alerta foi enviado (para cálculo da expiração).
    pub started_at: Instant,
}

impl LiveAlert {
    /// Tempo restante antes de desaparecer, ou `None` se permanente.
    pub fn remaining(&self) -> Option<Duration> {
        self.duration
            .seconds()
            .map(|secs| Duration::from_secs(secs).saturating_sub(self.started_at.elapsed()))
    }

    /// `true` se a duração já terminou.
    pub fn expired(&self) -> bool {
        self.remaining().is_some_and(|r| r.is_zero())
    }
}

/// Estado da apresentação em andamento.
#[derive(Clone, Debug)]
pub struct PresenterState {
    /// Índice do slide ativo na apresentação.
    pub active_index: usize,
    /// Cópia do slide atualmente exibido para o público.
    pub active: Slide,
    /// Alternativa selecionada em um slide de seleção (índice em `options`).
    pub selected_option: Option<usize>,
    /// Se verdadeiro, a exibição fica toda preta.
    pub blackout: bool,
    /// Momento em que a apresentação começou.
    pub started_at: Instant,
    /// Zoom da pré-visualização no painel de controle.
    pub zoom: f32,
    /// Se a janela de exibição (segundo monitor) está aberta.
    pub stage_open: bool,
    /// Monitor alvo da exibição (`Some(índice)`) ou janela flutuante (`None`).
    pub stage_monitor: Option<usize>,
    /// Último monitor usado, para alternar com a tecla F.
    pub last_monitor: usize,
    /// Se o cronômetro da apresentação está pausado.
    pub timer_paused: bool,
    /// Tempo acumulado quando o cronômetro foi pausado.
    pub paused_elapsed: Duration,
    /// Se a janela de edição ao vivo está aberta sobre a tela do apresentador.
    pub edit_open: bool,
    /// Zoom das anotações (botões A−/A+), multiplicador do tamanho da fonte.
    pub notes_zoom: f32,
    /// Se a grade de miniaturas (ver todos os slides) está aberta.
    pub slide_grid_open: bool,
    /// Alerta ao vivo atualmente ativo, se houver.
    pub alert: Option<LiveAlert>,
    /// Se a janela de composição de alerta está aberta.
    pub alert_open: bool,
    /// Texto em digitação na janela de alerta.
    pub alert_draft: String,
    /// Duração escolhida para o próximo alerta.
    pub alert_duration: AlertDuration,
    /// Destino escolhido para o próximo alerta.
    pub alert_target: AlertTarget,
}

impl PresenterState {
    /// Inicia o modo apresentador no slide indicado (limitado ao intervalo válido).
    pub fn start(presentation: &Presentation, index: usize) -> Self {
        let index = clamp_index(index, presentation.slides.len());
        let active = presentation.slides.get(index).cloned().unwrap_or_default();
        Self {
            active_index: index,
            active,
            selected_option: None,
            blackout: false,
            started_at: Instant::now(),
            zoom: 1.0,
            stage_open: true,
            stage_monitor: Some(1),
            last_monitor: 1,
            timer_paused: false,
            paused_elapsed: Duration::ZERO,
            edit_open: false,
            notes_zoom: 1.0,
            slide_grid_open: false,
            alert: None,
            alert_open: false,
            alert_draft: String::new(),
            alert_duration: AlertDuration::default(),
            alert_target: AlertTarget::default(),
        }
    }

    /// Quantidade total de slides na apresentação.
    pub fn total_slides(&self, presentation: &Presentation) -> usize {
        presentation.slides.len()
    }

    /// Vai para um slide específico. Ignora mudanças de slide durante a tela preta?
    /// Não: navegar sempre desliga a tela preta e limpa a seleção de alternativa.
    pub fn go_to(&mut self, presentation: &Presentation, index: usize) -> bool {
        if presentation.slides.is_empty() {
            return false;
        }
        let index = clamp_index(index, presentation.slides.len());
        self.active_index = index;
        self.active = presentation.slides[index].clone();
        self.selected_option = None;
        self.blackout = false;
        true
    }

    /// Avança um slide. Devolve `true` se o slide mudou.
    pub fn next(&mut self, presentation: &Presentation) -> bool {
        if self.active_index + 1 < presentation.slides.len() {
            self.go_to(presentation, self.active_index + 1)
        } else {
            false
        }
    }

    /// Volta um slide. Devolve `true` se o slide mudou.
    pub fn prev(&mut self, presentation: &Presentation) -> bool {
        if self.active_index > 0 {
            self.go_to(presentation, self.active_index - 1)
        } else {
            false
        }
    }

    /// Vai para o primeiro slide.
    pub fn first(&mut self, presentation: &Presentation) -> bool {
        self.go_to(presentation, 0)
    }

    /// Vai para o último slide.
    pub fn last(&mut self, presentation: &Presentation) -> bool {
        if presentation.slides.is_empty() {
            return false;
        }
        let last = presentation.slides.len() - 1;
        self.go_to(presentation, last)
    }

    /// `true` se o slide ativo (no editor) difere do que está no ar.
    pub fn has_pending_changes(&self, presentation: &Presentation) -> bool {
        presentation
            .slides
            .get(self.active_index)
            .is_some_and(|slide| slide != &self.active)
    }

    /// Copia o slide ativo do editor para a exibição (aplica edições feitas ao vivo).
    pub fn refresh_active(&mut self, presentation: &Presentation) {
        if let Some(slide) = presentation.slides.get(self.active_index) {
            self.active = slide.clone();
            if self.selected_option.is_some_and(|i| {
                self.active.kind != SlideKind::Choice || i >= self.active.options.len()
            }) {
                self.selected_option = None;
            }
        }
    }

    /// Seleciona uma alternativa de um slide de seleção.
    /// Devolve `true` se a seleção foi aceita.
    pub fn select_option(&mut self, option: usize) -> bool {
        if self.active.kind == SlideKind::Choice && option < self.active.options.len() {
            self.selected_option = Some(option);
            true
        } else {
            false
        }
    }

    /// Volta a exibir todas as alternativas do slide de seleção.
    pub fn clear_option(&mut self) {
        self.selected_option = None;
    }

    /// Envia um alerta ao vivo, substituindo qualquer alerta anterior.
    /// Texto vazio ou só espaços é recusado. Devolve `true` se enviado.
    pub fn show_alert(
        &mut self,
        text: impl Into<String>,
        duration: AlertDuration,
        target: AlertTarget,
    ) -> bool {
        let text = text.into().trim().to_string();
        if text.is_empty() {
            return false;
        }
        self.alert = Some(LiveAlert {
            text,
            duration,
            target,
            started_at: Instant::now(),
        });
        true
    }

    /// Dispensa o alerta ativo (se houver). Devolve `true` se havia alerta.
    pub fn dismiss_alert(&mut self) -> bool {
        self.alert.take().is_some()
    }

    /// Alerta ainda vigente (ignora alertas cuja duração já terminou).
    pub fn active_alert(&self) -> Option<&LiveAlert> {
        self.alert.as_ref().filter(|a| !a.expired())
    }

    /// Remove o alerta se a duração terminou. Devolve `true` se removeu.
    pub fn clear_expired_alert(&mut self) -> bool {
        if self.alert.as_ref().is_some_and(LiveAlert::expired) {
            self.alert = None;
            true
        } else {
            false
        }
    }

    /// Alterna a tela preta.
    pub fn toggle_blackout(&mut self) {
        self.blackout = !self.blackout;
    }

    /// Slide que está efetivamente visível ao público (`None` durante a tela preta).
    pub fn display_slide(&self) -> Option<&Slide> {
        if self.blackout {
            None
        } else {
            Some(&self.active)
        }
    }

    /// Tempo decorrido desde o início da apresentação (respeita a pausa).
    pub fn elapsed(&self) -> Duration {
        if self.timer_paused {
            self.paused_elapsed
        } else {
            self.started_at.elapsed()
        }
    }

    /// Pausa ou retoma o cronômetro (botão ❚❚/▶ da tela do apresentador).
    pub fn toggle_timer_pause(&mut self) {
        if self.timer_paused {
            self.started_at = Instant::now()
                .checked_sub(self.paused_elapsed)
                .unwrap_or_else(Instant::now);
            self.timer_paused = false;
        } else {
            self.paused_elapsed = self.started_at.elapsed();
            self.timer_paused = true;
        }
    }

    /// Reinicia o cronômetro do zero, já rodando.
    pub fn restart_timer(&mut self) {
        self.started_at = Instant::now();
        self.paused_elapsed = Duration::ZERO;
        self.timer_paused = false;
    }

    /// Alterna a exibição entre tela cheia (em um monitor) e janela flutuante.
    pub fn toggle_fullscreen(&mut self) {
        match self.stage_monitor {
            Some(monitor) => {
                self.last_monitor = monitor;
                self.stage_monitor = None;
            }
            None => {
                self.stage_monitor = Some(self.last_monitor);
            }
        }
        self.stage_open = true;
    }

    /// Define o destino da exibição: monitor específico ou janela flutuante.
    pub fn set_stage_monitor(&mut self, monitor: Option<usize>) {
        if let Some(m) = monitor {
            self.last_monitor = m;
        }
        self.stage_monitor = monitor;
        self.stage_open = true;
    }
}

/// Limita `index` ao intervalo válido de uma lista com `len` itens.
pub fn clamp_index(index: usize, len: usize) -> usize {
    if len == 0 { 0 } else { index.min(len - 1) }
}

/// Formata uma duração como `MM:SS` ou `HH:MM:SS`.
pub fn format_duration(duration: Duration) -> String {
    let total = duration.as_secs();
    let hours = total / 3600;
    let minutes = (total % 3600) / 60;
    let seconds = total % 60;
    if hours > 0 {
        format!("{hours:02}:{minutes:02}:{seconds:02}")
    } else {
        format!("{minutes:02}:{seconds:02}")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn demo() -> Presentation {
        Presentation::demo()
    }

    #[test]
    fn start_clamps_index() {
        let p = demo();
        let state = PresenterState::start(&p, 999);
        assert_eq!(state.active_index, p.slides.len() - 1);
        assert_eq!(state.active, p.slides[p.slides.len() - 1]);
        assert_eq!(state.selected_option, None);
        assert!(!state.blackout);
        assert!(state.stage_open);
    }

    #[test]
    fn start_on_empty_presentation_is_safe() {
        let p = Presentation::default();
        let mut state = PresenterState::start(&p, 0);
        assert_eq!(state.active_index, 0);
        assert_eq!(state.active, Slide::default());
        assert!(!state.next(&p));
        assert!(!state.prev(&p));
        assert!(!state.first(&p));
        assert!(!state.last(&p));
    }

    #[test]
    fn navigation_clamps_at_edges() {
        let p = demo();
        let mut state = PresenterState::start(&p, 0);
        assert!(!state.prev(&p));
        assert_eq!(state.active_index, 0);

        for i in 1..p.slides.len() {
            assert!(state.next(&p));
            assert_eq!(state.active_index, i);
            assert_eq!(state.active, p.slides[i]);
        }
        assert!(!state.next(&p));
        assert_eq!(state.active_index, p.slides.len() - 1);

        assert!(state.first(&p));
        assert_eq!(state.active_index, 0);
        assert!(state.last(&p));
        assert_eq!(state.active_index, p.slides.len() - 1);
    }

    #[test]
    fn editing_source_does_not_change_audience_view_until_refresh() {
        let mut p = demo();
        let mut state = PresenterState::start(&p, 2);
        let original_title = state.active.title.clone();

        p.slides[2].title = "Título corrigido ao vivo".into();
        p.slides[2].body = "Texto novo".into();

        // Público continua vendo o instantâneo antigo.
        assert_eq!(state.display_slide().unwrap().title, original_title);
        assert!(state.has_pending_changes(&p));

        state.refresh_active(&p);
        assert_eq!(state.active.title, "Título corrigido ao vivo");
        assert_eq!(state.active.body, "Texto novo");
        assert!(!state.has_pending_changes(&p));
    }

    #[test]
    fn navigating_picks_up_edits() {
        let mut p = demo();
        let mut state = PresenterState::start(&p, 0);
        p.slides[0].title = "Editado".into();
        assert!(state.has_pending_changes(&p));

        // Ao ir para o próximo, o slide antigo não importa mais.
        state.next(&p);
        assert!(!state.has_pending_changes(&p));
        assert_eq!(state.active_index, 1);
        assert_eq!(state.active, p.slides[1]);

        // Voltando, o slide já vem editado.
        state.prev(&p);
        assert_eq!(state.active.title, "Editado");
        assert!(!state.has_pending_changes(&p));
    }

    #[test]
    fn select_option_only_works_on_choice_slides() {
        let p = demo();
        let choice_index = p
            .slides
            .iter()
            .position(|s| s.kind == SlideKind::Choice)
            .unwrap();
        let mut state = PresenterState::start(&p, choice_index);

        assert!(state.select_option(0));
        assert_eq!(state.selected_option, Some(0));
        assert!(state.select_option(2));
        assert_eq!(state.selected_option, Some(2));
        assert!(!state.select_option(3));
        assert_eq!(state.selected_option, Some(2));

        state.clear_option();
        assert_eq!(state.selected_option, None);

        // Slide normal rejeita seleção.
        state.go_to(&p, 0);
        assert!(!state.select_option(0));
        assert_eq!(state.selected_option, None);
    }

    #[test]
    fn navigating_clears_selection_and_blackout() {
        let p = demo();
        let choice_index = p
            .slides
            .iter()
            .position(|s| s.kind == SlideKind::Choice)
            .unwrap();
        let mut state = PresenterState::start(&p, choice_index);
        state.select_option(1);
        state.blackout = true;

        state.next(&p);
        assert_eq!(state.selected_option, None);
        assert!(!state.blackout);
    }

    #[test]
    fn blackout_hides_slide_but_keeps_state() {
        let p = demo();
        let mut state = PresenterState::start(&p, 0);
        assert!(state.display_slide().is_some());
        state.toggle_blackout();
        assert!(state.blackout);
        assert!(state.display_slide().is_none());
        state.toggle_blackout();
        assert!(state.display_slide().is_some());
        assert_eq!(state.active_index, 0);
    }

    #[test]
    fn refresh_clears_invalid_selection() {
        let mut p = demo();
        let choice_index = p
            .slides
            .iter()
            .position(|s| s.kind == SlideKind::Choice)
            .unwrap();
        let mut state = PresenterState::start(&p, choice_index);
        state.select_option(2);
        p.slides[choice_index].options.truncate(2);
        state.refresh_active(&p);
        assert_eq!(state.selected_option, None);
    }

    #[test]
    fn toggle_fullscreen_cycles_monitor_and_window() {
        let p = demo();
        let mut state = PresenterState::start(&p, 0);
        assert_eq!(state.stage_monitor, Some(1));
        state.toggle_fullscreen();
        assert_eq!(state.stage_monitor, None);
        assert_eq!(state.last_monitor, 1);

        state.stage_monitor = Some(2);
        state.toggle_fullscreen();
        assert_eq!(state.stage_monitor, None);
        assert_eq!(state.last_monitor, 2);
        state.toggle_fullscreen();
        assert_eq!(state.stage_monitor, Some(2));
    }

    #[test]
    fn duration_formatting() {
        assert_eq!(format_duration(Duration::from_secs(0)), "00:00");
        assert_eq!(format_duration(Duration::from_secs(59)), "00:59");
        assert_eq!(format_duration(Duration::from_secs(61)), "01:01");
        assert_eq!(format_duration(Duration::from_secs(3599)), "59:59");
        assert_eq!(format_duration(Duration::from_secs(3600)), "01:00:00");
        assert_eq!(format_duration(Duration::from_secs(3725)), "01:02:05");
    }

    #[test]
    fn timer_pause_freezes_and_restart_zeroes() {
        let p = demo();
        let mut state = PresenterState::start(&p, 0);
        state.toggle_timer_pause();
        assert!(state.timer_paused);
        state.paused_elapsed = Duration::from_secs(42);
        assert_eq!(state.elapsed(), Duration::from_secs(42));
        state.toggle_timer_pause();
        assert!(!state.timer_paused);
        assert!(state.elapsed() >= Duration::from_secs(42));
        state.restart_timer();
        assert!(!state.timer_paused);
        assert!(state.elapsed() < Duration::from_secs(1));
    }

    #[test]
    fn clamp_index_handles_empty() {
        assert_eq!(clamp_index(5, 0), 0);
        assert_eq!(clamp_index(5, 3), 2);
        assert_eq!(clamp_index(1, 3), 1);
    }

    #[test]
    fn alert_requires_non_empty_text_and_does_not_change_slide() {
        let p = demo();
        let mut state = PresenterState::start(&p, 3);
        let slide = state.active.clone();

        assert!(!state.show_alert("   ", AlertDuration::Seconds10, AlertTarget::Stage));
        assert!(state.active_alert().is_none());

        assert!(state.show_alert(
            "  Comunhão em 5 minutos  ",
            AlertDuration::Seconds10,
            AlertTarget::Stage
        ));
        let alert = state.active_alert().unwrap();
        assert_eq!(alert.text, "Comunhão em 5 minutos");
        assert_eq!(alert.duration, AlertDuration::Seconds10);
        assert_eq!(alert.target, AlertTarget::Stage);
        assert_eq!(state.active_index, 3);
        assert_eq!(state.active, slide);
        assert_eq!(state.display_slide(), Some(&slide));
    }

    #[test]
    fn alert_replaces_previous_and_can_be_dismissed() {
        let p = demo();
        let mut state = PresenterState::start(&p, 0);

        assert!(state.show_alert("Primeiro", AlertDuration::Seconds10, AlertTarget::Stage));
        assert!(state.show_alert("Segundo", AlertDuration::Permanent, AlertTarget::Both));
        assert_eq!(state.active_alert().unwrap().text, "Segundo");
        assert!(state.dismiss_alert());
        assert!(state.active_alert().is_none());
        assert!(!state.dismiss_alert());
    }

    #[test]
    fn alert_expires_after_duration_and_permanent_never_expires() {
        let p = demo();
        let mut state = PresenterState::start(&p, 0);

        assert!(state.show_alert("Temporário", AlertDuration::Seconds10, AlertTarget::Stage));
        state.alert.as_mut().unwrap().started_at = Instant::now() - Duration::from_secs(11);
        assert!(state.active_alert().is_none());
        assert!(state.clear_expired_alert());
        assert!(state.alert.is_none());

        assert!(state.show_alert("Fixo", AlertDuration::Permanent, AlertTarget::Stage));
        state.alert.as_mut().unwrap().started_at = Instant::now() - Duration::from_secs(600);
        assert_eq!(state.active_alert().unwrap().text, "Fixo");
        assert!(!state.clear_expired_alert());
    }

    #[test]
    fn alert_target_controls_stage_and_return_visibility() {
        assert!(AlertTarget::Stage.shows_on_stage());
        assert!(!AlertTarget::Stage.shows_on_return());
        assert!(!AlertTarget::Return.shows_on_stage());
        assert!(AlertTarget::Return.shows_on_return());
        assert!(AlertTarget::Both.shows_on_stage());
        assert!(AlertTarget::Both.shows_on_return());
        assert_eq!(AlertDuration::Seconds10.seconds(), Some(10));
        assert_eq!(AlertDuration::Seconds30.seconds(), Some(30));
        assert_eq!(AlertDuration::Permanent.seconds(), None);
        assert_eq!(AlertDuration::Seconds30.label(), "30 s");
        assert_eq!(AlertTarget::Both.label(), "Ambos");
    }
}
