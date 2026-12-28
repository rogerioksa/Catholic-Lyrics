# Sorteio e Bingo — evidências de teste

## Decisões de escopo

- Sorteio aceita uma faixa ou uma lista própria com números individuais e intervalos (ex.: `1-150, 250-350`), sorteia um número por ação e não repete.
- Bingo usa 1–90 e permite chamadas aleatórias pelo sistema ou registro manual.
- A projeção destaca a chamada atual e mostra o histórico em páginas de até 90 números; novos sorteios voltam à página mais recente.
- Os controles ficam embutidos na tela do módulo do operador; a projeção usa uma janela de segundo monitor.
- Nenhum módulo administra cartelas ou apura ganhadores.

## Evidências

| Garantia | Teste/evidência | Resultado |
|---|---|---|
| Lista customizada aceita números e intervalos separados por vírgula/ponto e vírgula; rejeita intervalos inválidos, repetidos e listas acima do limite | `sorteio::tests::custom_number_lists_accept_common_separators_and_reject_duplicates` | PASS |
| Faixas e listas produzem pools válidos; quantidade não pode exceder os números disponíveis | `sorteio::tests::draw_config_builds_a_range_or_custom_pool_and_validates_count` | PASS |
| Sorteio aleatório não repete números e termina na quantidade definida | `sorteio::tests::random_draw_is_unique_and_stops_at_requested_quantity`; `app::tests::sorteio_uses_configured_amount_and_stops_when_complete` | PASS |
| Bingo cobre 1–90 e a entrada manual recusa chamadas repetidas ou fora da faixa | `sorteio::tests::default_bingo_range_is_one_through_ninety`; `sorteio::tests::manual_bingo_call_accepts_each_number_once_in_range` | PASS |
| Bingo inicia em modo automático ou manual | `app::tests::bingo_can_draw_randomly_or_register_unique_manual_calls` | PASS |
| Histórico passa à página seguinte quando ultrapassa 90 chamadas | `app::tests::number_history_moves_to_the_latest_page_as_calls_are_added` | PASS |
| Imagens de fundo e opções do sorteio persistem em JSON | `sorteio::tests::module_configuration_roundtrips_background_and_draw_options` | PASS |

O teste direcionado de intervalos foi executado antes da implementação e falhou ao tentar interpretar o hífen como número; após a implementação, passou com exemplos como `1 - 150, 250 - 350, 1000 - 1500`.

## Validação executada

- `cargo fmt --check` — PASS
- `cargo test` — PASS, 143 testes
- `cargo clippy --all-targets` — PASS; permanecem avisos preexistentes de depreciação/estilo em outras áreas.
- `cargo build` — PASS

Não foi executada medição de cobertura nem validação manual da interface projetada em dois monitores. O comportamento visual deve ser conferido no ambiente real de projeção.
