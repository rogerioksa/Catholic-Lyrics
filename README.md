# Catholic Lyrics

![Marca Catholic Lyrics](assets/brand/logo.png)

[![Versão](https://img.shields.io/badge/versão-1.0.15-blue)](https://github.com/rogerioksa/Catholic-Lyrics/releases/latest)
[![Download](https://img.shields.io/badge/download-instalador-green)](https://github.com/rogerioksa/Catholic-Lyrics/releases/latest)
[![Licença](https://img.shields.io/badge/licença-MIT-lightgrey)](LICENSE)

Aplicativo desktop em **Rust** para organizar letras católicas e **construir e exibir apresentações**, com editor visual,
modo apresentador em **dois monitores**, slides de **seleção de alternativas** (como o
“Mistério da Fé” em uma missa), **seções da celebração** (Ritos Iniciais · Liturgia da Palavra ·
Liturgia Eucarística · Ritos Finais), **importação do PowerPoint** (`.pptx` e `.ppt`), correção de
erros **ao vivo** sem que o público veja, salvamento em **JSON**, avisos com texto e imagens
e apresentação de espera com relógio configurável, exibida em janela separada com console na janela principal.

Construído com [`eframe`/`egui`](https://github.com/emilk/egui) 0.38 (renderizador **wgpu**),
`serde`/`serde_json`, `rfd` (diálogos nativos de arquivo), `zip` + `roxmltree` (importação de `.pptx`).

---

## Prévia

| Editor — Principal | Editor — Montagem (playlist + prévia do slide) |
|---|---|
| ![Editor](docs/screenshots/editor.png) | ![Montagem](docs/screenshots/secoes-editor.png) |

| Modo apresentador — janela de controle | Exibição em tela cheia (tema Missal) |
|---|---|
| ![Controle do apresentador](docs/screenshots/apresentador-controle.png) | ![Exibição](docs/screenshots/apresentador-exibicao.png) |

| Avisos e apresentação de espera (relógio configurável) |
|---|
| ![Avisos e espera](docs/screenshots/avisos.png) |

Capturas reais da aplicação em execução (build release, Windows, 31/12/2026), incluindo o
seletor de **Exibição** (monitor/janela) no painel do apresentador e a configuração do relógio
da espera (posição, fonte e cor).

---

## Índice

- [Download e instalação](#download-e-instalação)
- [Funcionalidades](#funcionalidades)
- [Requisitos](#requisitos)
- [Como compilar e executar](#como-compilar-e-executar)
- [Linha de comando](#linha-de-comando)
- [Editor](#editor)
- [Modo apresentador (dois monitores)](#modo-apresentador-dois-monitores)
- [Atalhos de teclado](#atalhos-de-teclado)
- [Tipos de slide](#tipos-de-slide)
- [Seções da celebração (estruturas)](#seções-da-celebração-estruturas)
- [Validação antes de apresentar](#validação-antes-de-apresentar)
- [Formato do arquivo JSON](#formato-do-arquivo-json)
- [Importação do PowerPoint (.pptx e .ppt)](#importação-do-powerpoint-pptx-e-ppt)
- [Arquitetura do código](#arquitetura-do-código)
- [Testes](#testes)
- [Observações e limitações](#observações-e-limitações)

---

## Download e instalação

A versão atual é publicada como instalador nas
[Releases do GitHub](https://github.com/rogerioksa/Catholic-Lyrics/releases/latest):

1. Baixe `Catholic-Lyrics-Setup-<versão>.exe` (instalador Inno Setup, Windows 64 bits).
2. Execute o instalador. Ele instala por usuário (sem pedir elevação), em
   `%LOCALAPPDATA%\Programs\Catholic Lyrics`, com atalho no menu Iniciar (e opcionalmente na
   área de trabalho).
3. Para atualizar, baixe a nova versão e execute o instalador por cima; para remover, use
   “Aplicativos” do Windows (desinstalador incluso).

Também é possível baixar o executável avulso `catholic-lyrics.exe` da release e executá-lo
diretamente, sem instalar (nesse caso, crie um atalho manualmente).

### Versionamento

A versão segue [SemVer](https://semver.org/lang/pt-BR/) (`MAJOR.MINOR.PATCH`) e é a mesma em
`Cargo.toml` (`--version`), no instalador (`installer/CatholicLyrics.iss`) e na tag da release
(`vX.Y.Z`). Para publicar uma nova versão:

```powershell
cargo build --release
Copy-Item target\release\catholic-lyrics.exe dist\
& "C:\Program Files (x86)\Inno Setup 6\ISCC.exe" installer\CatholicLyrics.iss   # gera dist\Catholic-Lyrics-Setup-<versão>.exe
git tag v<versão>
git push origin main v<versão>
gh release create v<versão> dist\Catholic-Lyrics-Setup-<versão>.exe --title "Catholic Lyrics <versão>" --notes "<notas da versão>"
```

---

## Funcionalidades

**Editor**
- Lista de slides com criar, duplicar, remover, subir e descer.
- Edição de título, tipo, texto, alternativas e notas do apresentador.
- Pré-visualização 16:9 em tempo real (inclusive pré-visualizando cada alternativa de um slide de seleção).
- 6 temas visuais: **Missal** (padrão, estilo PowerPoint: fundo branco, título vermelho centralizado em serifa e texto preto em serifa itálica justificado), **Noite**, **Marfim**, **Aurora**, **Folha** e **Carmesim**.
- Validação contínua: erros aparecem em vermelho na lista e em cada slide.
- Novo, Abrir, Importar PPT, Salvar (Ctrl+S), Salvar como; confirmação antes de descartar alterações não salvas.
- Abertura de arquivo `.json` e importação de PowerPoint (`.pptx`/`.ppt`) por arrastar-e-soltar na janela.
- Títulos com quebra de linha (comuns em PPTs importados) editáveis em campo multilinha.
- **Seções da celebração** por slide (Ritos Iniciais, Liturgia da Palavra, Liturgia Eucarística, Ritos Finais),
  agrupadas na lista de slides, com **estruturas** Padrão, Alternativo e Completo e classificação
  automática por palavras-chave.

**Modo apresentador**
- Janela de controle no seu monitor (slide no ar, próximo slide, notas, cronômetro, edição ao vivo).
- Janela de exibição separada, em **tela cheia sem bordas no monitor escolhido** — seletor
  **Exibição** na barra do controle (Monitor 1, 2 ou 3, com o monitor atual visível) — ou como
  **janela flutuante**.
- Navegação por botões, teclado e **grade de slides** (ir direto a qualquer slide).
- **Tela preta** (blackout) sem perder a posição, com o botão mostrando o estado ativo.
- Seção do slide atual exibida na barra e atalhos “Ir para a seção” no painel de controle.
- **Edição ao vivo**: alterações não aparecem ao público até você clicar em **“Atualizar no ar”** (ou trocar de slide); enquanto houver alteração fora do ar, a barra do controle mostra o aviso **“Alterações pendentes”** e o botão **“Atualizar no ar”**.
- **Slides de seleção**: o operador clica na alternativa anunciada e o público passa a ver somente ela; é possível corrigir a escolha ou voltar a mostrar todas.
- Cronômetro da apresentação.
- Ao sair, o editor volta no slide que estava ativo.

**Avisos e apresentação de espera** (aba **Avisos**, menu **Ferramentas**)
- A aba organiza o preparo em três blocos: **Conteúdo da espera** (imagens e/ou slide personalizado, avanço automático e botão de exibir), **Relógio (opcional)** (mostrar/ocultar, posição, tamanho e cor) e **Sequência de avisos** (itens de texto ou imagem).
- Sequência manual de avisos com **texto ou imagem** — todos opcionais; sem conteúdo, a exibição abre em **tela branca**.
- Avisos e espera exibem o palco em **janela separada** (mesmo padrão do Bingo): o controle fica num **console na própria janela principal** (aba Avisos, com prévia Atual/Próximo e botões Anterior/Próximo/Encerrar), e dá para manipular arquivos durante o aguardo.
- Ao iniciar Avisos, Espera, Sorteio ou Bingo pelo menu **Ferramentas** com outra exibição ativa, o app pede confirmação antes de trocar.

**Arquivos**
- **Atualização automática via GitHub Releases**: ao abrir, o app verifica se há versão mais
  nova; havendo, avisa e permite baixar e aplicar o instalador (ou o executável) em um clique
  (aba **Configurações → Atualizações**) — o aplicativo fecha, atualiza e reabre sozinho.
- Apresentações em JSON legível (`schema: 1`), com valores padrão para campos omitidos.
- Na primeira execução, cria `biblioteca/` (músicas, orações, preces, avisos e módulos) e `missas/`, além de `historico.json`; arquivos existentes nunca são substituídos.
- **Backup e restauração** (aba **Configurações → Backup**): cria um `.zip` com os dados do aplicativo (biblioteca, missas, histórico, avisos, configurações e a apresentação atual, quando fora da pasta de dados); binários e artefatos de compilação são ignorados. O botão **Restaurar backup (.zip)** permite escolher um backup, mostra quantos arquivos serão restaurados e pede confirmação antes de sobrescrever os dados atuais; ao concluir, recarrega biblioteca, apresentação, avisos e configurações.
- Ao excluir um item da **Bibliotecas**, remove também seu JSON individual e as imagens copiadas (preservando arquivos compartilhados com outros itens). Na abertura, uma rotina de limpeza remove imagens órfãs da pasta `imagens/` e JSONs individuais duplicados ou sem item correspondente.
- **Importação do PowerPoint**: `.pptx` lido nativamente (texto de cada slide, tabelas e notas); `.ppt` (formato antigo) convertido automaticamente via Microsoft PowerPoint (Windows) ou LibreOffice. Slides sem texto (só imagens/objetos) são ignorados e relatados. Os slides importados já são classificados nas seções da estrutura escolhida.

---

## Requisitos

- **Rust** com suporte a *edition 2024* e *let chains* (Rust 1.88+; desenvolvido e testado com **Rust 1.100.1**).
- Windows 10/11, Linux (X11/Wayland) ou macOS.
- GPU com suporte a DirectX 12/Vulkan/Metal via `wgpu`.
- Desenvolvido e testado no **Windows 11** com dois monitores (1280×720 a 100% + 1920×1080 a 150%).

As dependências são baixadas e compiladas automaticamente pelo Cargo.

---

## Como compilar e executar

```powershell
# Executar em modo de desenvolvimento (na primeira execução, abre com o modelo demonstrativo)
cargo run

# Abrir um arquivo
cargo run -- exemplos/modelo.json

# Abrir direto no modo apresentador
cargo run -- apresentar exemplos/modelo.json

# Build otimizado
cargo build --release
.\target\release\catholic-lyrics.exe
```

O binário gerado é `target/release/catholic-lyrics.exe` (Windows) ou `target/release/catholic-lyrics` (Linux/macOS).

---

## Linha de comando

```
USO:
    catholic-lyrics [ARQUIVO.json]            Abre o editor (com a apresentação do arquivo, se informado)
    catholic-lyrics apresentar [ARQUIVO.json] [--isolado] [--prioridade] [--origem ARQUIVO.json] [--slide N]
                                               Abre direto no modo apresentador
                                               (--isolado fecha o processo ao sair; --prioridade mantém o palco no topo)
    catholic-lyrics espera [AVISOS.json] [--isolado]
                                               Apresentação de espera (imagem + relógio) em processo separado
                                               (tela branca se não houver conteúdo)
    catholic-lyrics avisos [AVISOS.json] [--isolado]
                                               Avisos em processo separado (tela branca se a lista estiver vazia)
    catholic-lyrics importar ARQUIVO.pptx [SAIDA.json] [--estrutura padrao|alternativo|completo]
                                               Importa uma apresentação do PowerPoint (.pptx ou .ppt)
                                               e salva em JSON (padrão: mesmo nome, extensão .json)
    catholic-lyrics estrutura ARQUIVO.json [padrao|alternativo|completo] [SAIDA.json]
                                               Reclassifica os slides nas seções da estrutura escolhida
    catholic-lyrics exemplo [ARQUIVO.json]    Salva o modelo demonstrativo (padrão: exemplo.json) e sai
    catholic-lyrics --help | -h               Mostra esta ajuda
    catholic-lyrics --version | -V            Mostra a versão

SEÇÕES DA CELEBRAÇÃO (estruturas):
    padrao (padrão)   Ritos Iniciais · Liturgia Eucarística · Ritos Finais
    alternativo       Ritos Iniciais · Liturgia da Palavra · Ritos Finais
    completo          Ritos Iniciais · Liturgia da Palavra · Liturgia Eucarística · Ritos Finais
    A classificação usa palavras-chave do título e do texto de cada slide.

IMPORTAÇÃO DO POWERPOINT:
    .pptx é lido nativamente (texto de cada slide, tabelas e notas).
    .ppt (formato antigo) é convertido automaticamente via Microsoft PowerPoint (Windows)
    ou LibreOffice, quando instalados. Imagens e objetos incorporados não são importados.
```

Exemplos:

```powershell
# Gera o arquivo de modelo
.\target\release\catholic-lyrics.exe exemplo exemplos\modelo.json

# Importa uma apresentação do PowerPoint (pptx ou ppt) — estrutura padrão
.\target\release\catholic-lyrics.exe importar "G:\Meu Drive\MISSAS\2026\4º DOMINGO DA PÁSCOA - 26 de ABRIL de 2026 (ANO A).ppt" exemplos\4-domingo-da-pascoa-2026.json

# Importa usando a estrutura alternativa (ou completa)
.\target\release\catholic-lyrics.exe importar missa.pptx missa-alternativa.json --estrutura alternativo
.\target\release\catholic-lyrics.exe importar missa.pptx missa-completa.json --estrutura completo

# Reclassifica um JSON existente usando outra estrutura
.\target\release\catholic-lyrics.exe estrutura exemplos\4-domingo-da-pascoa-2026.json completo outro.json

# Apresentação de espera / avisos dedicados por linha de comando (palco + console)
.\target\release\catholic-lyrics.exe espera --isolado
.\target\release\catholic-lyrics.exe avisos --isolado
```

No Windows o executável é compilado como aplicativo de interface gráfica
(`windows_subsystem = "windows"`): não aparece janela de console ao abrir pelo Explorer, e
quando executado a partir de um terminal a saída é anexada ao console existente
(`AttachConsole`).

---

## Editor

| Controle | O que faz |
|---|---|
| **Novo** (Ctrl+N) | Nova apresentação (um slide em branco). Pede confirmação se houver alterações não salvas. |
| **Abrir…** (Ctrl+O) | Abre um arquivo `.json` ou um PowerPoint (`.pptx`/`.ppt`), que é importado com cada slide em imagem (PNG). |
| **Importar PPT…** | Importa um arquivo `.pptx`/`.ppt`, já classificado nas seções da estrutura selecionada. |
| **Salvar** (Ctrl+S) | Salva no arquivo atual ou pergunta o caminho. |
| **Salvar como…** (Ctrl+Shift+S) | Sempre pergunta o caminho. |
| **Apresentar (F5)** | Valida e entra no modo apresentador. |
| **Ajuda** | Janela com atalhos, fluxo e dicas. |
| **Título / Tema / Salvar** | Somente na aba **Montagens** (segunda linha do topo): título da apresentação, tema visual e botão **Salvar** (grava a apresentação; Ctrl+S). |

**Abas do editor:** **Principal**, **Montagens**, **Bibliotecas**, o menu **Ferramentas** (Avisos,
Sorteio e Bingo), **Configurações** e, por último, **Sobre** (o modo apresentação é aberto pelo botão
**Apresentar (F5)**, no topo).

- **Principal** (página rolável): explicação breve do aplicativo (“O que é Catholic Lyrics”), cartões de
  visão geral (slides, biblioteca, estrutura, tema) e **histórico das últimas 5 apresentações
  projetadas** (título, data/hora e nº de slides; clique reabre o arquivo — fica em
  `historico.json` ao lado do executável).
- **Montagens** (aba própria, tela cheia): lista de slides à esquerda e pré-visualização do slide à
  direita (o formulário “Conteúdo do slide” não fica aqui; a edição de texto/alternativas é feita na
  janela **Edição ao vivo**, com **Ctrl+E** no modo apresentador). Na lista:
  - `Remover`, `Subir`, `Descer`.
  - **Inserir da biblioteca:** digite na busca para listar músicas/orações/preces; **clique em um
    resultado ou pressione Enter** para inserir os slides (as setas ↑/↓ movem o destaque; `Limpar
    busca` limpa o campo). Abaixo da busca ficam **Seção sugerida de “<item>” (opcional)**, o botão
    **Inserir na projeção** e a contagem `N bloco(s)/slide(s) ao inserir` — aplicados ao item
    destacado.
  - **Lista de slides com miniaturas:** cada item mostra a **miniatura do slide** (em vez do nome)
    e o número; clique seleciona. **Arrastar e soltar** um slide em outra posição reordena a
    apresentação (uma linha laranja indica onde ele vai entrar; a miniatura acompanha o ponteiro).
    As miniaturas de slides-imagem são decodificadas aos poucos (até 6 novas por quadro) para não
    travar a abertura de apresentações grandes.
  - **Slides agrupados por música:** os blocos de uma mesma música/oração inserida da biblioteca
    aparecem num grupo recolhível `▾ Título  (N slides)` com as miniaturas numeradas de cada bloco.
    Os demais slides (imagens, slides avulsos) aparecem individualmente, sob o cabeçalho da seção.
  - É também a única aba que mostra a segunda linha do topo (Arquivo, Título, Tema).
- **Bibliotecas** (aba própria, tela cheia; carrega a biblioteca consolidada e também os JSONs
  individuais de `biblioteca/musicas|oracoes|preces` ao lado da apresentação, no cwd e junto ao
  executável, sem duplicar): à esquerda, a lista de arquivos cadastrados (clique
  seleciona para editar à direita; **Excluir** apaga o item; **Novo** cria um item e **Salvar**
  grava a biblioteca). À
  direita, o cadastro do item selecionado: **Título** e logo abaixo o **Conteúdo** amplo
  (letra/oracão; blocos separados por linha em branco viram slides ao inserir; o título do item aparece só no primeiro slide, sem marcação de quantidade; slides sem título ficam com o texto centralizado verticalmente), seguidos de fonte,
  tags e seção sugerida. O botão **Inserir na projeção** insere o item na apresentação. A seção
  sugerida escolhida aqui (ou na Montagem) define a seção dos slides quando o item é inserido.
- **Avisos** (pelo menu **Ferramentas**): sequência manual de avisos (texto ou imagem —
  tudo opcional) e a **apresentação de espera** (imagens e/ou slide personalizado, com
  relógio opcional/configurável). A exibição roda em janela separada e o controle fica no
  console da própria aba (como o do Bingo), deixando o editor livre; sem conteúdo, abre em
  **tela branca**.
- **Sobre:** informações do sistema — descrição, versão, código-fonte e dependências, mapa dos
  módulos em `src/`, arquivos gerados (`biblioteca.json`, `historico.json`, PNGs de slides) e
  comandos de compilação.

**Lista de slides (Montagem):** `Remover`, `Subir`, `Descer`. Cada item mostra
o número, o título (ou “Slide N”/trecho da letra), um marcador `(!)` para erros ou `(?)` para avisos.
A lista é agrupada por música (músicas inseridas da biblioteca) e por seção (cabeçalhos `RITOS
INICIAIS`, `LITURGIA DA PALAVRA`, `LITURGIA EUCARÍSTICA`, `RITOS FINAIS`, `SEM SEÇÃO`).

**Editor do slide (somente na janela “Edição ao vivo”, Ctrl+E no apresentador):** título do slide
(multilinha), tipo do slide, texto (uma linha por parágrafo) ou alternativas (quando o tipo é
*Seleção de alternativas*) e notas do apresentador. A seção do slide vem de “Seção sugerida” do
item no painel lateral da Montagem (ou da Biblioteca) ao inserir na apresentação. Na Montagem, em
slides de seleção é possível pré-visualizar cada alternativa pelos botões numerados acima do preview.

---

## Modo apresentador (dois monitores)

### Preparando o Windows (ou o sistema)

1. Conecte o projetor / TV.
2. Pressione **Windows + P** e escolha **Estender** (e **não** *Duplicar*: em *Duplicar* as duas
   telas mostram a mesma coisa).
3. No editor, clique em **Apresentar (F5)**.
4. A janela **Catholic Lyrics** (controle) permanece no seu monitor, maximizada; a janela
   **Catholic Lyrics · Exibição** abre em tela cheia sem bordas (por padrão, no segundo monitor).
5. Tecla **F** alterna a exibição entre tela cheia no monitor e janela flutuante.

> No Linux/macOS o princípio é o mesmo: estenda a área de trabalho antes de apresentar.

### Janela de controle

Layout no estilo da tela do apresentador do PowerPoint (fundo escuro, sem barra superior):

- **Topo:** cronômetro da apresentação (`0:00:00`, com pausa/retomar e reiniciar) à esquerda e
  o relógio local à direita.
- **Esquerda:** slide atual em destaque — **clique avança** para o próximo.
- **Direita:** **Próximo slide** em miniatura — **clique avança** para ele; abaixo, as notas do
  apresentador (`Sem Anotações.` quando vazias), com zoom pelos botões **A−/A+** no canto inferior direito.
- **Barra inferior:** grade de miniaturas (ícone de quadrados ou tecla **G**) para saltar direto a
  qualquer slide; ícone de atualizar (aparece quando há edição pendente); tela preta (**B**);
  navegação `◀ Slide X de N ▶`.
- **Seletor de arquivo (topo, ao lado do cronômetro):** lista as apresentações recentes projetadas
  (histórico) e **Abrir arquivo da montagem…**; selecionar outro arquivo (ex.: outra missa gerada
  na montagem) carrega o JSON e reinicia a exibição do primeiro slide, sem sair do apresentador.
- **Grade de miniaturas (G):** tela cheia com todos os slides em miniatura numerada; o slide atual
  fica com borda laranja. Clique numa miniatura para ir até ela; **Esc/G** volta ao apresentador.
- **Edição ao vivo:** janela flutuante aberta com **Ctrl+E** (título/texto/seção, alternativas em
  slides de seleção com **Mostrar todas**, salto por seção e grade de slides). Nada muda para o
  público até clicar no ícone de atualizar ou trocar de slide.

### Corrigindo um erro durante a apresentação (sem o público ver)

1. O erro aparece destacado em vermelho (`Erro · Slide X: …`) na janela de edição.
2. Abra a edição com **Ctrl+E** e corrija título/texto/alternativas.
3. O público continua vendo o slide original (instantâneo).
4. Clique no ícone de atualizar na barra inferior (ou mude para outro slide e volte) para aplicar.

Isso substitui o antigo “congelar imagem” no controle remoto do projetor.

### Seleção de alternativas

Em um slide do tipo **Seleção de alternativas**:
- Sem seleção, o público vê a pergunta/título e todas as alternativas numeradas.
- Ao clicar em uma alternativa na janela de controle, o público vê somente ela, em destaque.
- Clicar em outra alternativa troca a exibição imediatamente.
- **Mostrar todas** volta a listar todas as alternativas.

### Tela de exibição

- Tela cheia sem bordas no monitor padrão (segundo monitor) ou janela 1280×720 redimensionável
  (**Janela flutuante**); **F** alterna entre os dois.
- `Esc` dentro da janela de exibição (ou na janela de controle) encerra o modo apresentador.
- Fechar a janela de exibição pelo “X” não sai do modo apresentador: pressione **F** para reabri-la.
- O redimensionamento do texto é automático: o título e o corpo são dimensionados conforme a
  altura da tela e diminuem até caber.

---

## Atalhos de teclado

### Editor

| Tecla | Ação |
|---|---|
| `Ctrl+N` | Nova apresentação |
| `Ctrl+O` | Abrir |
| `Ctrl+S` | Salvar |
| `Ctrl+Shift+S` | Salvar como |
| `F5` | Iniciar modo apresentador |

### Modo apresentador

| Tecla | Ação |
|---|---|
| `Seta direita`, `PageDown` ou `Espaço` | Próximo slide |
| `Seta esquerda` ou `PageUp` | Slide anterior |
| `Home` / `End` | Primeiro / último slide |
| `B` | Tela preta / mostrar slide |
| `F` | Alternar entre tela cheia no monitor e janela flutuante (reabre a exibição) |
| `G` | Grade de miniaturas de todos os slides (clique salta para o slide) |
| `Ctrl+E` | Abrir/fechar a edição ao vivo do slide ativo |
| Clique no slide atual ou no “Próximo slide” | Avançar para o próximo slide |
| `Esc` | Sair do modo apresentador (com a grade aberta, apenas fecha a grade) |

Enquanto um campo de texto está em foco, as setas editam o texto normalmente (os atalhos de
navegação são suspensos).

---

## Tipos de slide

- **Slide normal (`normal`)**: título + texto. Cada linha do texto vira um parágrafo.
- **Seleção de alternativas (`choice`)**: título (pergunta) + lista de alternativas. Usado, por
  exemplo, no *Mistério da Fé* logo após a consagração.

---

## Seções da celebração (estruturas)

Cada slide pertence a uma **seção/rito** (`"section"` no JSON) e a apresentação guarda a
**estrutura** escolhida (`"structure"` no JSON). As seções canônicas, na ordem da celebração, são:

1. **Ritos Iniciais**
2. **Liturgia da Palavra**
3. **Liturgia Eucarística**
4. **Ritos Finais**

### Estruturas disponíveis

| Estrutura | Seções (na ordem) | Quando usar |
|---|---|---|
| **Padrão** | Ritos Iniciais · Liturgia Eucarística · Ritos Finais | Estrutura desejável padrão (3 blocos) |
| **Alternativo** | Ritos Iniciais · Liturgia da Palavra · Ritos Finais | Estrutura alternativa (3 blocos) |
| **Completo** | Ritos Iniciais · Liturgia da Palavra · Liturgia Eucarística · Ritos Finais | Estrutura completa da missa (4 blocos), como nos folhetos da Arquidiocese de São Paulo |

Na estrutura **Padrão** (3 seções), o conteúdo classificado como *Liturgia da Palavra* ou
*Liturgia Eucarística* vai para a seção do meio (**Liturgia Eucarística**). Na estrutura
**Alternativo**, o conteúdo de *Liturgia Eucarística* também vai para a seção do meio
(**Liturgia da Palavra**). Na **Completo**, cada conteúdo fica na sua seção original.

### Classificação automática (importação e linha de comando)

Na importação (`catholic-lyrics importar --estrutura …`) e no comando `catholic-lyrics estrutura`, cada slide é
classificado por palavras-chave (sem diferenciar maiúsculas/minúsculas ou acentos) no **título**
(peso maior) e no **texto/alternativas**:

| Seção | Palavras-chave reconhecidas (exemplos) |
|---|---|
| Ritos Iniciais | Canto de Entrada / Abertura / Canto Inicial, Procissão de Entrada, Saudação, Ato Penitencial, Confissão, Hino de Louvor, Glória a Deus, Coleta, Oração Inicial / do Dia, Aspersão |
| Liturgia da Palavra | Primeira / Segunda / Terceira Leitura, Leitura do Livro / da Carta / dos Atos, Salmo, Aclamação, Aleluia, Evangelho, Homilia, Profissão de Fé, Creio em Deus, Oração dos Fiéis, Oração da Comunidade, Preces da Comunidade |
| Liturgia Eucarística | Apresentação das Oferendas, Ofertório, Oferendas, Pão e Vinho, Oração sobre as Oferendas, Prefácio, Oração Eucarística, Santo, Santo, Santo / Sanctus, Hosana, Consagração, Mistério da Fé, Pai Nosso, Abraço da Paz, Cordeiro de Deus, Rito da Comunhão, Canto de Comunhão, Comunhão, Ação de Graças, Oração após a Comunhão, Adoração |
| Ritos Finais | Bênção Final, Canto Final, Ide em Paz, Despedida, Encerramento, Saudação Final, Ave Maria / Aves Maria, Canção Mariana, Consagração a Nossa Senhora, Avisos |

Momentos disponíveis no seletor **Seção sugerida** (Montagem e Biblioteca):
Ritos Iniciais, Canto de Entrada, Ato Penitencial, Hino de Louvor, Liturgia da Palavra, Salmo, Aclamação do Evangelho, Profissão de Fé, Oração da Comunidade, Liturgia Eucarística, Ofertório, Oração Eucarística, Adoração, Ritos Finais e Avisos.

Regras:
- Slides **sem nenhuma palavra-chave** herdam a seção do slide anterior.
- O **primeiro slide** (capa), quando o título não indica outra seção, vai para a primeira seção
  da estrutura (**Ritos Iniciais**).
- A classificação é refeita a partir do texto a cada reclassificação (`catholic-lyrics estrutura`), então
  você pode alternar entre Padrão, Alternativo e Completo quando quiser.
- A seção de cada slide é definida ao inserir o item: o primeiro slide recebe a **Seção sugerida**
  do item (escolhida no painel lateral da Montagem ou na Biblioteca) e os blocos seguintes herdam a
  mesma seção. Sem seção sugerida, herda a seção do slide selecionado no momento da inserção.
- Na lista de slides, um cabeçalho mostra a seção sempre que ela muda (ex.: `RITOS INICIAIS`,
  `LITURGIA EUCARÍSTICA`).


### Na importação e na linha de comando

- A importação do PowerPoint já classifica os slides na estrutura padrão (**Padrão**).
- `catholic-lyrics importar ARQUIVO.pptx [SAIDA.json] [--estrutura padrao|alternativo|completo]`
- `catholic-lyrics estrutura ARQUIVO.json [padrao|alternativo|completo] [SAIDA.json]` reclassifica um JSON
  existente (sem saída, grava no próprio arquivo).
- No modo apresentador, a barra mostra `Seção: …` e o painel de controle tem botões
  **Ir para a seção**.

Exemplo com a missa importada do 4º Domingo da Páscoa:

| Estrutura | Distribuição obtida |
|---|---|
| Padrão (padrão) | Ritos Iniciais (19) · Liturgia Eucarística (66) · Ritos Finais (0) |
| Alternativo | Ritos Iniciais (19) · Liturgia da Palavra (66) · Ritos Finais (0) |
| Completo | Ritos Iniciais (19) · Liturgia da Palavra (4) · Liturgia Eucarística (62) · Ritos Finais (0) |

*O Ritos Finais ficou com 0 slides porque o `.ppt` original não tem slides de Bênção Final/Canto
Final.*

---

## Validação antes de apresentar

Ao clicar em **Apresentar (F5)**, Catholic Lyrics valida a apresentação. Se houver problemas, uma janela
“Antes de apresentar” lista cada ponto com sua localização, permitindo **Ir para** o slide,
**Corrigir agora** ou **Apresentar mesmo assim**.

**Erros**
- Apresentação sem nenhum slide.
- Bloco vazio (sem título e sem texto, ou sem pergunta e sem alternativas).
- Slide de seleção com menos de duas alternativas preenchidas.

**Avisos**
- Apresentação sem título.
- Alternativa vazia em slide de seleção (não é exibida).
- Título com mais de 140 caracteres.
- Mais de 900 caracteres de texto no slide (pode ficar pequeno na projeção).

---

## Formato do arquivo JSON

```json
{
  "schema": 1,
  "title": "Bem-vindo ao Catholic Lyrics",
  "author": "Catholic Lyrics",
  "theme": "noite",
  "structure": "padrao",
  "slides": [
    {
      "id": 1,
      "title": "Bem-vindo ao Catholic Lyrics",
      "body": "Um jeito simples e seguro de criar\ne apresentar slides em dois monitores.",
      "kind": "normal",
      "options": [],
      "notes": "Use as setas do teclado para avançar e voltar.",
      "section": "Ritos Iniciais"
    },
    {
      "id": 2,
      "title": "Qual é o seu estilo?",
      "body": "",
      "kind": "choice",
      "options": ["Clássico", "Dinâmico", "Híbrido"],
      "notes": "",
      "section": "Liturgia Eucarística"
    }
  ]
}
```

- `theme`: `missal` (padrão, estilo PowerPoint), `noite`, `marfim`, `aurora`, `folha` ou `carmesim`.
- `kind`: `normal` ou `choice`.
- `structure`: `padrao`, `alternativo` ou `completo` (estrutura de seções da celebração).
- `section`: nome da seção/rito do slide (`""` = sem seção).
- Campos opcionais (`schema`, `author`, `theme`, `structure`, `id`, `options`, `notes`, `section`)
  assumem valores padrão quando omitidos.
- Um arquivo de exemplo pronto está em [`exemplos/modelo.json`](exemplos/modelo.json).
- Uma missa real importada de um `.ppt` está em
  [`exemplos/4-domingo-da-pascoa-2026.json`](exemplos/4-domingo-da-pascoa-2026.json) (85 slides).

---

## Importação do PowerPoint (.pptx e .ppt)

**No editor:** abra pelo menu **Arquivo → Abrir…** (Ctrl+O) ou pelo botão **Abrir apresentação…**
da aba Principal: aceita `.json` e também `.ppt`/`.pptx`. Quando é um PowerPoint, cada slide é
exportado pelo PowerPoint como **imagem PNG** (1920×1080) e exibido na íntegra, sem converter o
texto. As imagens e o JSON são salvos em `biblioteca/missas/AAAA/MM/` ao lado do executável; o JSON
usa o nome original do arquivo e as imagens ficam em `<nome>_slides/`. Se já existir um arquivo com
esse nome, é escolhido um sufixo numérico para preservar a importação anterior.

**Na linha de comando:**

```powershell
catholic-lyrics importar "arquivo.pptx" [saida.json]
```

Para importar como imagens (fidelidade visual, requer Microsoft PowerPoint no Windows):

```powershell
catholic-lyrics importar "arquivo.pptx" saida.json --imagens
```

As imagens são gravadas em `saida_slides/` na mesma pasta do JSON de saída.

O restante desta seção descreve a importação **de texto** (sem `--imagens`).

O que é importado de cada slide:
- **Título**: o placeholder `title`/`ctrTitle` do PowerPoint. Se não houver placeholder de título e
  o slide tiver duas ou mais caixas de texto, a primeira caixa curta (uma linha, até 80 caracteres)
  vira o título; caso contrário o texto todo vai para o corpo.
- **Texto**: todas as formas de texto (`p:sp`), inclusive dentro de grupos (`p:grpSp`), com uma
  linha de Catholic Lyrics para cada parágrafo (`a:p`), quebras de linha (`a:br`) preservadas e campos
  automáticos (`a:fld`) ignorados.
- **Tabelas** (`a:tbl`): cada linha da tabela vira uma linha de texto com as células separadas por
  `·`.
- **Notas do apresentador**: do `notesSlide` vinculado ao slide.
- **Ordem dos slides**: a definida em `ppt/presentation.xml` (`p:sldIdLst`), não pelo nome do arquivo.

O que é ignorado:
- Placeholders automáticos: data (`dt`), número do slide (`sldNum`), rodapé (`ftr`) e cabeçalho (`hdr`).
- Imagens, vídeos, objetos OLE incorporados, equações, SmartArt e animações.
  Slides que possuem apenas esses elementos são **ignorados** e informados no resumo
  (ex.: `44 sem texto ignorado(s)`), com a lista de posições no arquivo original.

**`.ppt` (formato antigo):** o arquivo é reconhecido pela assinatura binária OLE e convertido
automaticamente para `.pptx`:
1. Microsoft PowerPoint via COM no Windows (presente na máquina, sem interação do usuário);
2. LibreOffice (`soffice`/`libreoffice`) em qualquer plataforma, se instalado.

Se nenhum conversor estiver disponível, Catholic Lyrics mostra uma mensagem pedindo para salvar o arquivo
como `.pptx` no PowerPoint. Arquivos `.pptx` protegidos por senha também são OLE e recebem uma
mensagem específica (um `.pptx` válido é um ZIP).

Exemplo real (esta missa):

```text
> catholic-lyrics importar "4º DOMINGO DA PÁSCOA - 26 de ABRIL de 2026 (ANO A).ppt" exemplos\4-domingo-da-pascoa-2026.json
Importado: 85 slide(s) importado(s) · 44 sem texto ignorado(s) · convertido de .ppt
Estrutura: Padrão: Ritos Iniciais · Liturgia Eucarística · Ritos Finais
Seções: Ritos Iniciais (19) · Liturgia Eucarística (66) · Ritos Finais (0)
Slides sem texto ignorados (posições no arquivo original): 2, 3, 4, 5, 7, ...
Salvo em exemplos\4-domingo-da-pascoa-2026.json
```

- A estrutura pode ser escolhida com `--estrutura alternativo` ou `--estrutura completo`
  (veja [Seções da celebração](#seções-da-celebração-estruturas)).
- No editor, a importação usa a estrutura padrão (**Padrão**).

---

## Arquitetura do código

```
src/
├── main.rs            Ponto de entrada, parsing da CLI, criação da janela eframe
├── lib.rs             Declaração dos módulos (biblioteca `catholic_lyrics`)
├── cli.rs             Parsing e testes dos argumentos de linha de comando
├── model.rs          Presentation, Slide, SlideKind, seções/estruturas (StructurePreset,
│                      classify_section, apply_structure), validação e modelo demonstrativo
├── theme.rs          Temas (ThemeId, ThemePalette, conversão para HEX)
├── presenter_state.rs  Estado do modo apresentador (instantâneo do slide ativo, navegação,
│                      seleção, blackout, tela de exibição) — sem dependência de GUI
├── render.rs         Desenho dos slides com o Painter do egui (exibição, pré-visualizações,
│                      ajuste automático do tamanho do texto)
├── app.rs             CatholicLyricsApp: estado global, ações (novo/abrir/salvar/apresentações),
│                      processos separados (apresentador/avisos/espera), validação, toasts
│                      e implementação de eframe::App
├── editor.rs         Interface do editor (barra, abas, lista de slides, modais, ajuda)
├── presenter.rs      Interface do modo apresentador (barra de controle, painéis, janela de
│                      exibição em segundo monitor, grade de slides)
├── updater.rs         Atualização automática via GitHub Releases (verificar, baixar, instalar)
├── avisos.rs          Avisos (texto/imagem) e apresentação de espera com
│                      relógio configurável; palco em janela separada, console na aba Avisos
├── library.rs         Biblioteca local (músicas, orações, preces) e tipos personalizados
├── lyrics_import.rs   Busca/importação de letras por link
├── instances.rs       Marcadores de instâncias/processos abertos (telas em paralelo)
├── usage.rs           Registro de uso da biblioteca (relatório e CSV)
├── sorteio.rs         Módulos Sorteio e Bingo (configuração e sorteio de números)
├── icons.rs           Ícones de linha desenhados com o Painter do egui
├── import.rs         Importação do PowerPoint: leitura nativa de .pptx (ZIP + XML via zip e
│                      roxmltree) e conversão de .ppt via PowerPoint COM ou LibreOffice
└── storage.rs        Leitura/gravação de JSON e diálogos nativos (rfd)
```

Pontos de destaque:
- **`PresenterState::active`** é uma cópia do slide no momento em que ele foi ativado; por isso
  editar o slide no editor ao vivo não altera o que o público vê até `refresh_active()`.
- A janela de exibição usa `egui::Context::show_viewport_immediate` com `ViewportBuilder::with_monitor(n)`
  (tela cheia sem bordas no monitor alvo) e, no modo janela, `with_inner_size([1280, 720])`.
- O renderizador **wgpu** é usado para evitar problemas de DPI/tela cheia em monitores diferentes.
- O mesmo `draw_slide` é usado na exibição em tela cheia e nas pré-visualizações, garantindo que
  o editor mostre exatamente o que será projetado.

---

## Testes

```powershell
cargo test
cargo clippy --all-targets
```

A suíte tem **190 testes** cobrindo:
- `model`: validação (erros e avisos), round-trip JSON, valores padrão, operações na lista de slides,
  normalização de texto, classificação por palavras-chave (4 seções, sem falsos positivos para
  “Santo Expedito”/“Bom Pastor”), presets Padrão/Alternativo/Completo, herança de seção, regra do
  primeiro slide, determinismo ao reaplicar, grupos de seções, template `new_with_structure`.
- `presenter_state`: navegação com limites, instantâneo vs. edição ao vivo, `has_pending_changes`,
  seleção de alternativas, blackout, formatação do cronômetro, alternância monitor/janela.
- `app`: confirmação antes de apresentar, confirmação de alterações não salvas, salvar/abrir,
  importação de PowerPoint (incluindo pendência quando há alterações não salvas), aplicação de
  estrutura, novo com estrutura, duplicar/remover/mover slides, nomes de arquivo sugeridos.
- `import`: construção de `.pptx` sintéticos e verificação de: ordem pelo `presentation.xml`,
  título/corpo, parágrafos e quebras de linha, placeholders automáticos ignorados, campos
  ignorados, grupos e tabelas, notas do apresentador, heurística de título, slides sem texto
  ignorados e reportados, classificação automática nas 3 estruturas, escape de entidades
  XML/Unicode, erros para arquivos inválidos.
- `storage`: gravação/leitura JSON e erros de leitura.
- `avisos`: deck de avisos (texto/imagem), slides da espera e relógio.
- `cli`: todos os comandos (incluindo `importar --estrutura` e `estrutura`) e rejeição de
  argumentos inválidos.
- `theme`, `render`, `presenter`: paletas, helpers e truncamento de texto.

---

## Observações e limitações

- O seletor de monitor usa a ordem de monitores do `winit` (índice 0 = “Monitor 1”, etc.); se o
  monitor escolhido não existir, a janela abre em modo janela comum.
- A janela de controle abre onde o sistema decidir (normalmente no monitor em uso); arraste-a para
  o monitor do operador.
- As fontes padrão do egui cobrem acentuação do português; por isso os textos da interface usam
  “Seta direita/esquerda” em vez de símbolos de seta.
- A janela de exibição pode ficar em tela cheia em um dos monitores (seletor **Exibição**) ou como
  **janela flutuante** livre; nesse caso ela pode ser movida/redimensionada como qualquer janela.
- A importação do PowerPoint traz apenas texto: imagens, objetos OLE incorporados (alguns `.ppt`
  guardam letras de música dentro de objetos WordPerfect/OLE), equações, SmartArt e animações não
  são representados. Slides sem texto são ignorados e contabilizados no relatório.
- Slides de seleção do PowerPoint (por exemplo, as três versões do *Mistério da Fé*, uma por
  slide) viram slides normais separados; para transformá-los em um slide de seleção do Catholic Lyrics,
  altere o tipo para “Seleção de alternativas” na janela **Edição ao vivo** (Ctrl+E, no modo
  apresentador) e preencha as alternativas.
- A conversão de `.ppt` antigo depende do Microsoft PowerPoint (via PowerShell/COM, no Windows) ou
  do LibreOffice. Sem nenhum dos dois, salve o arquivo como `.pptx` antes de importar.
- A classificação por seções é heurística (palavras-chave) e pode errar em títulos atípicos:
  escolha a seção do item em **Seção sugerida** (na Biblioteca ou no painel lateral da Montagem)
  antes de inserir, ou ajuste a lista de palavras-chave em `SECTION_MARKERS` (`src/model.rs`).
- A distribuição das seções na estrutura **Padrão** e **Alternativo** resume tudo à seção
  intermediária (veja [Seções da celebração](#seções-da-celebração-estruturas)).
- Os folhetos da Arquidiocese de São Paulo (`arquisp.org.br`) foram usados como referência dos
  itens canônicos de cada seção (Ritos Iniciais: Canto de Abertura, Saudação, Ato Penitencial,
  Glória, Coleta; Liturgia da Palavra: Leitura, Salmo, Aclamação, Evangelho, Homilia, Profissão
  de Fé, Oração dos Fiéis; Liturgia Eucarística: Oferendas, Oração Eucarística, Rito da
  Comunhão, Canto de Comunhão, Oração após a Comunhão; Ritos Finais: Bênção Final, Canto Final).
  A importação direta de arquivos PDF de folhetos não foi implementada nesta entrega.
- Desenvolvido e verificado manualmente no Windows 11 com dois monitores; o código é
  multiplataforma (egui/winit/wgpu), mas não foi executado em Linux/macOS nesta entrega.
