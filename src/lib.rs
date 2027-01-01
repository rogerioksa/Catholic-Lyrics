//! # Catholic Lyrics
//!
//! Aplicação para criar e projetar letras e apresentações de celebrações.
//!
//! Módulos principais:
//! - [`model`]: apresentações, slides, validação e o modelo demonstrativo.
//! - [`presenter_state`]: máquina de estados do modo apresentador (inclui o
//!   “instantâneo” do slide exibido, que permite editar ao vivo sem mudar o que o
//!   público vê).
//! - [`render`]: desenho dos slides com o `Painter` do egui (tela cheia, pré-visualizações).
//! - [`app`]: estado da aplicação e ações de arquivo/edição.
//! - [`editor`]: interface do editor.
//! - [`presenter`]: interface do modo apresentador e a janela de exibição (segundo monitor).
//! - [`storage`]: leitura/gravação em JSON.
//! - [`import`]: importação de apresentações do PowerPoint (`.pptx` e `.ppt`).
//! - [`theme`]: temas visuais.
//! - [`usage`]: histórico de itens projetados e relatório de uso.
//! - [`cli`]: argumentos de linha de comando.

pub mod app;
pub mod avisos;
pub mod cli;
pub mod editor;
pub mod icons;
pub mod import;
pub mod instances;
pub mod library;
pub mod lyrics_import;
pub mod model;
pub mod presenter;
pub mod presenter_state;
pub mod render;
pub mod sorteio;
pub mod storage;
pub mod theme;
pub mod updater;
pub mod usage;
