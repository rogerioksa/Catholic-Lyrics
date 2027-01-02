# blood-data — validador de missas (Blood)

Protótipo da **camada de dados em Blood** do Catholic Lyrics: lê um JSON de
missa (mesmo contrato do app Rust/serde), valida as imagens referenciadas e
imprime um resumo. É uma ferramenta de manutenção/offline — o app Rust **não**
depende dela em runtime.

## Pré-requisitos

- Toolchain Blood 0.0.30+ (`%LOCALAPPDATA%\Programs\Blood\bin` no PATH)
- LLVM (Clang 16+ e `lld-link`) no PATH — ex.: `winget install LLVM.LLVM`

## Build e testes

```powershell
cd scripts\blood-data
blood check
blood test
blood lint
blood build blooddata.main -o blooddata.exe
```

## Uso (stdin)

No Blood 0.0.30 no Windows, `Fs.read_text` de disco real falha (experimental);
por isso o JSON entra pela **entrada padrão**:

```powershell
type missa.json | .\blooddata.exe
```

Saída (JSON, uma linha):

```json
{"title":"...","slides":101,"com_imagem":101,"imagens_faltantes":0}
```

Códigos de saída: `0` ok · `1` erro de I/O · `2` JSON inválido (`std.json.Bad`) · `3` texto inválido (`std.Malformed`).

### Lote (todas as missas)

Com `--lote`, a entrada é **NDJSON** (um JSON de missa compacto por linha) e a
saída é um `BatchSummary` (`missas`, `slides`, `com_imagem`,
`imagens_faltantes`, `erros`). Linhas inválidas contam como erro e não
interrompem o lote. O wrapper `scripts\validar_missas_blood.ps1` resolve a
pasta da biblioteca, compacta os JSONs e roda o lote:

```powershell
powershell -NoProfile -ExecutionPolicy Bypass -File scripts\validar_missas_blood.ps1
```

## Contrato JSON

- `Missa`: `schema` (u64), `title`, `author`, `theme`, `background_image`
  (`Option<str>`, default `.None`), `structure`, `slides`.
- `Slide`: `id` (**numérico**, u64), `title`, `body`, `kind`, `options`
  (`Vec<str>`), `notes`, `section`, `image_path` (default `""`).
- Os defaults fazem o decode tolerar arquivos antigos sem
  `background_image`/`image_path`, como o `serde(default)` do Rust.

## Testes

- `conta imagens`: função pura, sem FS.
- `resume missa via MemFs`: escreve um PNG virtual e um JSON mínimo em
  `std.sys.MemFs` e confere contagens — padrão de teste da linguagem, sem
  tocar o disco real.

## Limitações conhecidas (0.0.30/Windows)

- `Fs.read_text` de arquivos reais do disco falha (I/O error) tanto no
  binário compilado quanto em `blood run` — daí o stdin.
- Reavaliar a leitura direta por arquivo e uma eventual integração em
  runtime (sidecar/FFI) quando o Blood sair do pré-alpha.
