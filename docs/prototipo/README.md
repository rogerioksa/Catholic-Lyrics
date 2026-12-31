# Esboço das telas novas

Protótipo visual navegável: [`telas-novas.html`](telas-novas.html) (abra no navegador, sem servidor ou dependências).

O objetivo é validar **organização, fluxos e vocabulário** antes de tocar no código do Catholic Lyrics. As telas seguem a identidade atual do app (`#16181F`, `#1B1E27`, destaque `#F59E0B`, preview de slide no tema Missal) e usam dados fictícios de uma celebração da Sagrada Família.

## Status (30/12/2026)

| # | Tela | Prioridade | Status | Observação |
|---|---|---|---|---|
| 01 | Biblioteca com grupos | P0-3 | Implementado | Grupos litúrgicos, favoritos (★), ajuste de blocos antes de inserir e prévia no tema Missal. |
| 02 | Histórico e relatório | P0-2 | Implementado | Registro por item em `dist/usage.json` (ao lado do executável), "mais usadas"/"última celebração" e exportação CSV. |
| 03 | Lecionário do dia | P1-6 | Removido | Aba, módulo e dados removidos do projeto a pedido do usuário (30/12/2026). |
| 04 | Roteiros por data | P1-4 | Removido | Aba, módulo e snapshots removidos do projeto a pedido do usuário (30/12/2026); `dist/roteiro-missas.json` continua como roteiro ativo. |
| 05 | Alerta ao vivo | P0-1 | Implementado (parcial) | Envio/expiração/overlay na exibição ok. Destinos "Só retorno" e "Ambos" permanecem desabilitados até existir Visão do Palco. |
| 06 | Visão do Palco | P2-8 | Bloqueado | Depende do módulo de apresentação; por decisão atual, **o módulo de apresentação não será alterado**. |

As anotações sob cada tela no protótipo indicam o arquivo/área de dados afetado na implementação. Use o interruptor **Mostrar anotações** para esconder os marcadores e ver a tela "limpa".

## Decisões registradas

1. **Navegação:** abas atuais mantidas (`Principal`, `Montagem`, `Biblioteca`); `Lecionário` e `Roteiros` foram removidos do projeto.
2. **Lecionário:** removido (módulo, aba e pasta `lecionario/`).
3. **Roteiros por data:** removido (módulo, aba e pasta `roteiros/`); `dist/roteiro-missas.json` permanece como roteiro ativo.
4. **Alertas e retorno:** "Só retorno/Ambos" dependem da Visão do Palco (P2-8). Como o módulo de apresentação está congelado, P2-8 não será iniciado agora.
5. **Ordem executada:** P0-1 + P0-2 → P0-3 → P1-6 → P1-4 (+ refinamento P1-5 do painel de blocos), com testes ao final de cada etapa; P1-6 e P1-4 removidos em seguida.

## Pendências (somente fora do módulo de apresentação)

- Definir se P2-8 será retomado no futuro (exigiria autorização explícita para alterar o módulo de apresentação).
- Commit/push das mudanças somente com confirmação explícita do usuário.

Este esboço **não altera** `Cargo.toml` nem a lógica de importação PowerPoint (COM + fallback Office). O módulo de apresentação deve permanecer inalterado.
