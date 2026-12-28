# Catholic Lyrics — identidade e primeira execução

## Jornada

Como pessoa instalando o Catholic Lyrics pela primeira vez, quero encontrar a
marca correta e ter os arquivos auxiliares criados automaticamente, sem perder
arquivos que já existam.

## Evidências

| Garantia | Teste/verificação | Resultado |
|---|---|---|
| A primeira execução cria `missas/`, as pastas da biblioteca, o histórico e as configurações JSON válidas. | `library::tests::initializes_support_files_and_directories_on_first_launch` | PASS |
| Arquivos de usuário presentes antes da inicialização não são substituídos. | `library::tests::first_run_initialization_preserves_existing_user_files` | PASS |
| Ajuda da CLI usa o nome `Catholic Lyrics` / `catholic-lyrics`. | `cli::tests::help_and_version` | PASS |
| A suíte não regrediu após a renomeação. | `cargo test` | 145 passaram; 0 falharam |
| Rustfmt e validação estrutural de SVG/PNG. | `cargo fmt --check`; validação Python dos arquivos em `assets/brand/` | PASS |
| Release exibe nome/versão novos e gera ajuda, JSON de exemplo e HTML com favicon embutido. | `dist/catholic-lyrics.exe` — smoke de `--version`, `--help`, `exemplo` e `exportar-html` | PASS |
| Instalador instala o novo executável e a desinstalação não remove dados de biblioteca simulados. | Inno Setup 7.1.1 + smoke de instalação/desinstalação em pasta temporária | PASS |

O teste de inicialização foi escrito antes da função e produziu falha de
compilação por ausência de `initialize_support_files_at`; após a implementação,
os testes direcionados e a suíte completa passaram.

## Limitações e próximos passos

- O teste visual manual da janela e da projeção em dois monitores não foi executado.
- O atualizador automático ainda depende da criação do repositório público no
  GitHub e da definição do fluxo de publicação; nenhum endpoint de atualização
  foi inventado ou ativado.
