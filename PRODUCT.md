# Product

<!-- impeccable:product-schema 1 -->

## Platform

desktop

## Users
- **Usuário principal:** operador de slides (projeção) de celebrações católicas (ex.: equipe de liturgia/ministério de música/projecionista da paróquia).
- **Contexto de uso:** prepara a apresentação em casa/escritório com antecedência ou com poucos minutos antes da celebração; opera ao vivo durante a celebração, em geral em setup de dois monitores (controle + projeção).

## Product Purpose
- **O que faz:** aplicativo desktop para organizar letras católicas e construir/exibir apresentações (slides) para celebrações, com editor, modo apresentador e exportação.
- **Problema que resolve:** unir capacidades do PowerPoint às necessidades específicas de celebrações católicas, permitindo montar slides com agilidade sem copiar/colar e ajustar fontes/formatação manualmente.
- **Sucesso:** o operador consegue montar uma apresentação rapidamente e obter uma projeção uniforme e consistente durante a celebração.

## Positioning
- Alternativa focada em celebrações católicas frente a ferramentas genéricas (ex.: PowerPoint) e softwares de projeção eclesiástica genéricos (ex.: Holyrics, EasyWorship): prioriza fluxo rápido de montagem e saída visual uniforme para o contexto litúrgico católico, em aplicação local.

## Operating Context
- Uso em computador desktop/notebook, tipicamente Windows; eventualmente Linux (macOS suportado conforme README).
- Operação comum com dois monitores: janela de controle para o operador e janela de exibição em tela cheia para o público.
- Conteúdo centrado em celebrações católicas (letras, orações, preces, avisos, seções da celebração como Ritos Iniciais/Liturgia da Palavra/Liturgia Eucarística/Ritos Finais).
- Importa apresentações existentes do PowerPoint (`.pptx`/`.ppt`) e exporta HTML; salva projetos em JSON local.

## Capabilities and Constraints
- **Capacidades confirmadas (existentes no produto):** editor de slides (criar/duplicar/remover/reordenar), temas visuais, pré-visualização 16:9, validação de slides, modo apresentador com tela cheia no monitor escolhido, blackout, cronômetro, edição ao vivo com atualização explícita, slides de seleção de alternativas, seções da celebração/estruturas, importação PPT/PPTX, exportação HTML, abertura por arrastar-e-soltar.
- **Plataforma/prioridade:** Windows prioritário; Linux eventual; macOS suportado (README). Aplicação desktop nativa (Rust/egui/wgpu).
- **Idioma:** pt-BR como idioma padrão da interface/conteúdo.
- **Local/offline:** aplicação local; sem telemetria, sem conta. Atualização automática via repositório GitHub (quando disponível) por meio do instalador; fora isso, sem dependência online obrigatória para uso.
- **Distribuição:** via instalador, com auto-update pelo repositório GitHub.
- **Acessibilidade:** não haverá recursos de acessibilidade dedicados (decisão de produto confirmada).
- **Conteúdo/linguagem:** termos e palavreados não católicos devem ser evitados.
- **Em aberto:** roadmap de funcionalidades além do existente.

## Brand Commitments
- **Nome/marca:** “Catholic Lyrics”.
- **Identidade visual:** logo oficial obrigatório em `assets/brand/logo.png` (e assets relacionados em `assets/brand/`); manter coerência com a marca existente.
- **Tom/linguagem:** linguagem compatível com contexto católico; evitar termos/palavreados não católicos.

## Evidence on Hand
- Código-fonte e estrutura do produto em `src/` (editor, presenter, render, theme, import, storage, etc.).
- Documentação: `README.md` com descrição de funcionalidades, formato JSON e uso.
- Assets de marca: `assets/brand/logo.png` (e ícones em `assets/brand/`).
- Exemplos: `exemplos/` (inclui HTML exportado de exemplo).
- Capturas de tela: `docs/screenshots/`.
- **Ausências:** não foram fornecidas métricas de uso, pesquisa com usuários, depoimentos, benchmarks formais ou metas quantitativas de desempenho/adoção; não inventar.

## Product Principles
1. **Agilidade na montagem, segurança na operação:** complexo na criação, fácil na utilização — otimizar para preparar rápido (inclusive minutos antes) e operar ao vivo com confiança.
2. **Projeção uniforme por padrão:** a formatação/estilo deve produzir resultado consistente sem ajustes manuais repetitivos.
3. **Foco litúrgico católico:** fluxos, nomenclaturas e conteúdo alinhados a celebrações católicas; evitar linguagem não católica.
4. **Local e confiável:** funciona offline, sem conta/telemetria; dados do usuário permanecem locais.
5. **Clareza para o operador:** interface prioriza previsibilidade no controle (o que está no ar vs. o que o público vê), especialmente em dois monitores.

## Accessibility & Inclusion
- Sem recursos de acessibilidade dedicados planejados (decisão confirmada). Não assumir conformidade com padrões formais (ex.: WCAG).