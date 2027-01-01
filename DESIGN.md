---
name: Catholic Lyrics
description: App desktop local para montar e projetar letras católicas com rapidez e projeção uniforme.
colors:
  accent-amber: "#F59E0B"
  accent-amber-deep: "#B45309"
  danger: "#F87171"
  success: "#22C55E"
  app-bg: "#16181F"
  app-surface: "#1B1E27"
  app-surface-deep: "#0E1015"
  app-border: "#333845"
  text-primary: "#C8CDD6"
  text-muted: "#9A9FA8"
  presenter-bg: "#1B1B1B"
  presenter-surface: "#121212"
  presenter-surface-raised: "#2A2A2A"
  presenter-border: "#3A3A3A"
  presenter-highlight: "#E86B3A"
  slide-paper: "#FFFFFF"
  slide-liturgical-red: "#C00000"
  slide-ink: "#000000"
  slide-muted: "#404040"
typography:
  app-ui:
    fontFamily: "egui proportional (sistema/padrão egui)"
    fontSize: "13-16px (padrão egui, com destaques maiores)"
    fontWeight: 400
    lineHeight: 1.4
  slide-title:
    fontFamily: "Times New Roman, Liberation Serif, DejaVu Serif, serif"
    fontSize: "responsivo (ajuste automático por altura)"
    fontWeight: 400
    lineHeight: 1.1
  slide-body:
    fontFamily: "Arial, Liberation Sans, DejaVu Sans, sans-serif"
    fontSize: "responsivo (ajuste automático por altura)"
    fontWeight: 700
    lineHeight: 1.12
spacing:
  xs: "4px"
  sm: "6px"
  md: "8px"
  lg: "12px"
  xl: "16px"
rounded:
  sm: "4px"
  md: "8px"
  lg: "10px"
---

# Design System: Catholic Lyrics

## Overview

**Creative North Star: "Missal de Controle"**

Catholic Lyrics é uma ferramenta de preparação e operação ao vivo. Sua interface deve transmitir calma, clareza e confiança: o operador prepara em casa ou minutos antes da celebração e, durante a missa, precisa enxergar o estado do sistema sem hesitar. A estética é sóbria e litúrgica no conteúdo projetado, e funcional/contida no painel de controle — como um missal bem organizado sobre uma mesa de operação.

A personalidade visual combina reverência discreta (conteúdo católico, uniforme, legível) com pragmatismo de bastidor (controles claros, estados óbvios, sem enfeite). O vermelho litúrgico pertence ao slide/conteúdo; o âmbar é o acento de ação da interface do app. A interface não compete com o que será projetado: ela serve o operador.

**Key Characteristics:**
- **Operação segura ao vivo:** estados ativos, erros e "no ar" são reconhecíveis de imediato; sem animações decorativas.
- **Conteúdo litúrgico em primeiro plano:** slides seguem linguagem de missal (papel claro, título vermelho, corpo preto) com tipografia serifada/sans clássica.
- **Controle contido:** UI do editor/apresentador em tons escuros neutros, com um único acento âmbar para ação/foco.
- **Uniformidade por padrão:** a renderização do slide prioriza consistência e leitura em projeção (16:9), não customização livre.
- **Local e direto:** linguagem e fluxos simples, sem elementos de produto SaaS, conta ou telemetria.

## Colors

Paleta escura e neutra para o app, com acento âmbar único; paleta litúrgica clara reservada aos slides (tema Missal padrão).

### Primary
- **Âmbar de Ação** (`#F59E0B`, `{colors.accent-amber}`): acento principal da UI do app. Usado em botões de ação/realce, seleção ativa, indicadores de foco e avisos. Deve ser raro o suficiente para sinalizar "ação" ou "atenção".
- **Âmbar Profundo** (`#B45309`, `{colors.accent-amber-deep}`): variante escura para contraste/pressed/apoio do acento âmbar.

### Secondary
- **Laranja de Palco** (`#E86B3A`, `{colors.presenter-highlight}`): destaque específico do modo apresentador (estado ativo/no palco). Usado com parcimônia para indicar o item em exibição.

### Neutral
- **Fundo do App** (`#16181F`, `{colors.app-bg}`): fundo principal de painéis do editor.
- **Superfície do App** (`#1B1E27`, `{colors.app-surface}`): janelas/cartões/superfícies elevadas do editor.
- **Superfície Profunda** (`#0E1015`, `{colors.app-surface-deep}`): fundos de maior profundidade/inputs/áreas extremas.
- **Borda do App** (`#333845`, `{colors.app-border}`): contornos e separadores sutis.
- **Texto Primário** (`#C8CDD6`, `{colors.text-primary}`): texto principal da UI.
- **Texto Suave** (`#9A9FA8`, `{colors.text-muted}`): texto secundário, dicas e metadados.
- **Fundo do Apresentador** (`#1B1B1B`, `{colors.presenter-bg}`): base do painel de controle do apresentador.
- **Superfície do Apresentador** (`#121212`, `{colors.presenter-surface}`): áreas de conteúdo/preview no apresentador.
- **Superfície Elevada do Apresentador** (`#2A2A2A`, `{colors.presenter-surface-raised}`): blocos e chips internos.
- **Borda do Apresentador** (`#3A3A3A`, `{colors.presenter-border}`): divisores do modo apresentador.

### Semantic
- **Perigo/Erro** (`#F87171`, `{colors.danger}`): erros, validações e ações destrutivas.
- **Sucesso** (`#22C55E`, `{colors.success}`): confirmações e estados positivos.

### Liturgical (conteúdo de slide / tema Missal)
- **Papel do Slide** (`#FFFFFF`, `{colors.slide-paper}`): fundo do tema Missal.
- **Vermelho Litúrgico** (`#C00000`, `{colors.slide-liturgical-red}`): títulos/acentos litúrgicos no slide (Missal). Não usar como cor de ação genérica da UI do app.
- **Tinta do Slide** (`#000000`, `{colors.slide-ink}`): corpo do slide.
- **Cinza de Apoio do Slide** (`#404040`, `{colors.slide-muted}`): rodapé/metadados do slide.

### Named Rules
**The Two-Red Rule.** O vermelho litúrgico (`#C00000`) pertence ao conteúdo projetado (tema Missal/slides). Ações e foco da interface do app usam âmbar (`#F59E0B`); erro usa `#F87171`. Nunca usar vermelho litúrgico como botão/estado padrão da UI.
**The One-Accent Rule.** Em uma tela do editor/apresentador, o âmbar aparece apenas em elementos acionáveis, seleção ativa ou alerta — não como decoração de fundo.

## Typography

**UI Font:** fonte proporcional padrão do egui/sistema (sem fonte customizada na UI do app).
**Slide Title Font:** Times New Roman (com fallbacks Liberation Serif / DejaVu Serif).
**Slide Body Font:** Arial (com fallbacks Liberation Sans / DejaVu Sans), peso forte/itálico no estilo Missal.

**Character:** a UI é neutra e legível; os slides são clássicos e cerimoniais, com voz de missal/letra de projeção. A tipografia do slide prioriza leitura à distância e uniformidade.

### Hierarchy
- **UI Label/Body** (400, 13-16px, line-height 1.4): rótulos, campos, listas e texto operacional do editor/apresentador.
- **UI Section/Emphasis** (600/strong, 14-18px): títulos de seção, cabeçalhos de painel e contagens importantes.
- **Slide Title** (serif, tamanho responsivo por altura, line-height ~1.1): título do slide; centralizado no perfil Missal/PPT.
- **Slide Body** (Arial bold/bold-italic, tamanho responsivo por altura, line-height ~1.12): letra/conteúdo principal; quebra/encaixe automático para caber no 16:9.
- **Slide Footer/Meta** (proporcional/serif pequena, responsivo): título da apresentação e numeração.

### Named Rules
**The Projection-First Rule.** No slide, legibilidade à distância vence densidade. O tamanho é calculado pelo espaço disponível (layout fitted) e o texto deve caber sem overflow.
**The UI-Stays-Quiet Rule.** A UI do app não usa tipografia decorativa; a personalidade tipográfica vive no slide projetado.

## Layout

- **Plataforma:** desktop (Windows prioritário), janelas redimensionáveis; operação comum com dois monitores (controle + projeção).
- **Editor:** layout em painéis (barra superior/abas + área de conteúdo) com espaçamento compacto e consistente (`item_spacing` 8x6, `button_padding` 10x5). Listas e pré-visualização privilegiam fluxo de montagem rápido.
- **Apresentador (controle):** painel escuro operacional com preview do slide ativo, próximo slide, notas, status e controles de navegação; informações críticas visíveis sem rolagem quando possível.
- **Projeção (palco):** superfície 16:9, conteúdo centralizado/ajustado ao retângulo disponível; rodapé discreto com título e numeração quando habilitado.
- **Ritmo:** grupos compactos (controles relacionados) e separação clara entre blocos (lista de slides, editor, preview, controles ao vivo).

## Elevation & Depth

O sistema é predominantemente **plano e por camadas tonais** (flat/layered), adequado a ferramenta de operação.

- **Superfícies:** profundidade comunicada por mudança de tom (`app-bg` -> `app-surface` -> `app-surface-deep`; equivalentes no apresentador), não por sombras dramáticas.
- **Bordas:** contornos de 1px (`app-border` / `presenter-border`) para delimitar painéis, previews e campos.
- **Ênfase de estado:** seleção/ativo usa cor de acento (âmbar/laranja de palco) e preenchimento sutil; blackout/alerta usa contraste forte.
- **Sombras:** evitar sombras decorativas na UI; se usadas, apenas sutis e funcionais (não é um padrão dominante no código atual).

### Named Rules
**The Flat-Control Rule.** Painéis de controle permanecem planos; o estado é comunicado por cor, borda e contraste, não por efeito de profundidade.

## Shapes

- **Linguagem de forma:** cantos levemente arredondados a retos-práticos, utilitários.
- **Raios observados:** pequenos (aprox. 4-10px) em cards/blocos, botões e destaques; previews de slide podem usar raio pequeno (ex.: 4px) ou borda simples.
- **Bordas:** 1px, discretas; 2-3px apenas para foco/seleção/alerta quando necessário.
- **Ícones:** traço linear consistente (grade 24x24, traço ~2), desenhados por painter (`src/icons.rs`), sem emoji como ícone de UI.

## Components

### Botões (UI do app/apresentador)
- **Shape:** cantos levemente arredondados (4-8px), padding compacto (`~10x5` na UI).
- **Primary/Action:** destaque com acento âmbar quando a ação é principal; estado hover/active deve ser claramente perceptível.
- **Secondary/Neutral:** superfície escura com borda sutil; texto claro.
- **Danger:** vermelho de erro (`#F87171`) apenas para ações destrutivas/confirmações de risco.
- **Estados:** disabled reduz contraste; foco/seleção visível.

### Painéis e cartões
- **Shape:** retângulos de raio pequeno (4-10px).
- **Background:** `#1B1E27` / `#2A2A2A` conforme contexto.
- **Border:** 1px em `#333845` / `#3A3A3A`.
- **Uso:** agrupar controles (lista de slides, inspector, preview, notas, configurações).

### Campos de entrada / busca
- **Style:** fundo profundo (`#0E1015`/equivalente), borda sutil, texto claro.
- **Focus:** indicar foco com acento âmbar ou borda reforçada.
- **Conteúdo:** placeholders discretos (`text-muted`).

### Lista/grade de slides e miniaturas
- **Style:** miniaturas 16:9 com borda discreta; item ativo com destaque âmbar.
- **Comportamento:** seleção clara, suporte a reordenação/ações rápidas; preview fiel ao slide real.

### Preview do slide (editor e apresentador)
- **Style:** renderização real via painter (não mockup), proporção 16:9.
- **Fidelidade:** usa o mesmo pipeline de desenho do palco (tema, fontes, ajuste de texto, rodapé).

### Palco de projeção
- **Style:** slide em tela cheia/16:9; fundo conforme tema; blackout em preto puro.
- **Overlay de alerta:** faixa âmbar com texto escuro, alto contraste, canto arredondado (10px), temporária.
- **Rodapé:** discreto, com título da apresentação e numeração.

### Ícones
- **Style:** outline Lucide-like, grade 24x24, traço consistente, cor herdada do contexto.
- **Uso:** navegação, busca, mídia, ordenar, confirmar/cancelar; sem ícones emoji.

## Do's and Don'ts

### Do:
- **Do** usar âmbar (`#F59E0B`) como acento principal de ação/foco na UI do app e laranja de palco (`#E86B3A`) para "no ar/ativo" no apresentador.
- **Do** manter a UI escura neutra e plana; comunicar estado por cor, borda e contraste.
- **Do** preservar a fidelidade do slide: preview e palco devem compartilhar a mesma lógica de renderização.
- **Do** priorizar legibilidade de projeção (16:9, texto ajustado automaticamente, hierarquia título/corpo clara).
- **Do** manter linguagem e iconografia sóbrias, compatíveis com contexto católico.
- **Do** usar vermelho litúrgico (`#C00000`) para títulos/acentos do tema Missal nos slides.

### Don't:
- **Don't** usar vermelho litúrgico como cor padrão de botões/links/ações da UI do app.
- **Don't** adicionar decoração visual que dispute atenção com o conteúdo projetado (gradientes chamativos, sombras pesadas, ruído).
- **Don't** introduzir linguagem/elementos não católicos no conteúdo padrão ou na comunicação do produto.
- **Don't** depender de cor sozinha para estados críticos sem rótulo/ícone/texto quando houver risco operacional.
- **Don't** quebrar a uniformidade do slide com ajustes manuais por slide que contrariem o sistema de temas/renderização.
- **Don't** tratar o editor como vitrine SaaS; é ferramenta local de operação litúrgica.
