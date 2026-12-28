# Avisos e imagem com relógio — evidências de teste

## Jornadas cobertas

- Como operador, quero preparar uma sequência persistente de textos, imagens e vídeos e avançar item por item durante a projeção.
- Como operador, quero exibir uma imagem fixa com o relógio local em uma tela de projeção.

## Evidências

| Garantia | Teste/evidência | Resultado |
|---|---|---|
| Itens de texto, imagem, vídeo local e YouTube sobrevivem ao formato JSON | `avisos::tests::avisos_deck_roundtrips_text_images_local_video_and_youtube` | PASS |
| A lista pode ser salva e reaberta; arquivo ausente inicia uma lista vazia | `avisos::tests::avisos_deck_persists_and_missing_file_loads_empty` | PASS |
| Navegação manual respeita os limites da sequência | `avisos::tests::aviso_navigation_is_manual_and_stays_within_deck_bounds` | PASS |
| URLs de incorporação aceitam YouTube e recusam hosts/IDs inválidos | `avisos::tests::youtube_*` | PASS |
| Vídeo local vira URL de arquivo e rejeita arquivo ausente ou extensão não suportada | `avisos::tests::local_video_*` | PASS |
| A interface só inicia avisos com itens e só inicia o relógio com imagem existente | `app::tests::avisos_requires_items_and_starts_with_first_item`; `app::tests::image_clock_requires_existing_image_and_exit_returns_to_editor` | PASS |

O teste direcionado de URL local foi executado primeiro e falhou porque `video_file_url` ainda não existia; após a implementação, os testes direcionados passaram.

## Validação executada

- `cargo fmt --check` — PASS
- `cargo test` — PASS, 134 testes
- `cargo clippy --all-targets` — PASS; permanecem avisos preexistentes de depreciação e estilo em outros pontos do projeto.
- `cargo build` — PASS

Não há medição de cobertura configurada/executada. A reprodução real de arquivos e links no WebView2, incluindo seleção de monitor, ainda requer verificação manual em uma máquina com WebView2; vídeos online também dependem de internet.
