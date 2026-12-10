# Hiraku — desenvolvimento

Workspace Rust com o núcleo do instalador/gestor de configs:

- `hiraku-core`
  - `manifest`, `registry`, `env`: schema TOML, validação, seleção do passo por ambiente.
  - `installer`: orquestra a instalação de um módulo e atualiza o lockfile.
  - `pkg` + `exec` + `elevate`: pacotes do sistema (dnf/apt/pacman/zypper/brew/winget/scoop),
    saída em streaming como eventos e `sudo -v` via trait `Elevator`.
  - `release`: download com sha256 (confere antes de extrair), `.tar.gz`/`.tar.xz`/binário único,
    troca atômica do destino e links de binários que nunca sobrescrevem arquivos alheios.
  - `lockfile`, `paths`: estado em `<state_dir>/lock.toml` (gravação atômica).
  - `configs` + `configstate`: merge de 3 vias com base guardada em `<state_dir>/blobs/<sha256>`,
    backup antes de alterar, conflito pendente sem marcadores no arquivo, `resolve_conflict`
    (manter o meu / usar o novo) e `conflict_diff`. Templates `{{ opção }}`.
  - `regsource` + `verify`: registry embutido no binário (`registry/`) e cache remoto assinado
    com minisign. Ordem: assinatura -> extração segura (só arquivos/diretórios, com limites)
    -> versão sem regressão -> todos os manifests válidos -> troca atômica. Qualquer falha
    deixa o registry atual intacto.
  - `settings` + `sync`: `settings.toml` (módulos, opções, pins, modo) e o `sync`, que
    atualiza tudo (dependências primeiro; um módulo que falha não derruba os outros e
    seus dependentes são pulados), grava o estado a cada módulo e deixa o relatório em
    `<state_dir>/last-sync.toml`. Lock de exclusão mútua contra execuções simultâneas.
  - `schedule`: systemd --user (Linux), LaunchAgent (macOS) e Task Scheduler (Windows).
- **`hiraku-gui`: Hiraku Setup Manager**, o app desktop (Tauri 2, mesmo visual e mesma
  infraestrutura do Hiraku Comics Manager). Veja a seção abaixo.
- `hiraku-hub`: camada de aplicação sem interface, usada pela TUI e pelo app: catálogo de
  opções, `Snapshot` do estado, presets do assistente e `Services` (settings, conflitos,
  pré-visualização de paletas, agendamento, sudo, sync numa thread, registry remoto).
- `hiraku-tui`: TUI (ratatui). `hiraku` sem argumentos abre a TUI num terminal interativo.
  - **Primeira execução (sem `settings.toml`): assistente de instalação** em 6 passos —
    permissões (automático / só usuário / sistema com sudo), editor (Vim, Neovim, os dois),
    o que instalar (checklist com o conjunto do `install.sh` pré-marcado), aparência e
    opções (com pré-visualização da paleta), atualizações automáticas (6h / diária / manual)
    e revisão. Só grava no último passo; aí ajusta o agendamento e roda o primeiro sync.
    `w` no hub refaz o assistente partindo das configurações atuais.
  - **Hub** depois de instalado: Módulos (habilitar, versão instalada, `o` vai às opções,
    `p` fixa versão), **Opções** (todas as opções de todos os módulos: `←/→` muda,
    `Shift` ±10, `Enter` abre a lista com pré-visualização de cores ou o campo de texto,
    `d` volta ao padrão), Conflitos (diff colorido e `m`/`n`), Relatório e Ajuda.
  - **Aplicar ao vivo** (`a` liga/desliga, padrão ligado): cada mudança de opção grava o
    `settings.toml` e, 0,7s depois da última tecla, roda um sync só daquele módulo. O
    kitty tem um hook `reload-config` (SIGUSR1) que faz as janelas abertas relerem a config.
    Se o módulo precisar de root, não pede senha: avisa para usar `s`.
  - O sync roda numa thread; se precisar de root, a TUI sai do modo raw, roda `sudo -v` no
    terminal normal e volta (o app nunca vê a senha), com um keepalive do sudo enquanto roda.
    Respeita o `mode` do `settings.toml` (igual ao `hiraku sync`).
- `hiraku-cli`: `env`, `validate`, `plan`, `install`, `status`, `configure`, `conflicts`, `diff`, `resolve`, `registry info|update`, `enable|disable`, `set`, `pin|unpin`, `mode`, `settings`, `sync`, `report`, `schedule`.
- `registry/modules`: manifests do `kitty` e do `tmux`.

## App desktop: Hiraku Setup Manager

`crates/hiraku-gui` (backend Rust) + `crates/hiraku-gui/ui` (HTML/CSS/JS sem build, como o
Comics Manager). Na primeira execução abre o **assistente** (permissões, editor, o que
instalar, aparência com pré-visualização, atualizações automáticas, revisão); depois vira o
**hub**:

- **Início**: estado do setup, anéis (instalados, conflitos, atualização automática, último
  sync), acesso rápido e o relatório do último sync.
- **Módulos**: cartões com interruptor (habilitar no sync), versão instalada, fixar versão,
  aplicar agora.
- **Personalizar**: todas as opções de todos os módulos. Paletas como cartões com as cores
  reais dos arquivos do módulo, sliders para opacidade/blur, uma janela de terminal de
  exemplo que muda na hora. Com "Aplicar ao vivo", cada mudança grava o `settings.toml` e
  roda o sync só daquele módulo (o hook `reload-config` recarrega os kitty abertos).
- **Conflitos**: diff colorido, "manter o meu" / "usar o novo".
- **Atualizações**: agendamento (6h / diária / manual), registry remoto, atualização do
  próprio app (tauri-plugin-updater, releases do GitHub).
- **Configurações** (⚙): os mesmos 15 temas, cor de destaque e fonte dos títulos do Comics
  Manager; modo user/system; refazer o assistente.

### Organização da interface

Módulos ES nativos, sem build (o Tauri e o navegador carregam direto):

```
ui/index.html          esqueleto da janela; carrega styles/*.css e js/main.js
ui/styles/             base (tokens e temas), layout, components, wizard, options,
                       features, presets, sudo — na ordem em que o index.html liga
ui/js/main.js          ponto de entrada (boot)
ui/js/core/            backend (call/on), state (o estado mutável fica em `S`: S.INFO,
                       S.SNAP, S.VIEW...), app (render e navegação), sync, events, menus,
                       appupdate, consts, util, dom
ui/js/components/      peças usadas em mais de uma tela: options (controles das opções),
                       presets (estilos e mini editor), discover, modal
ui/js/views/           páginas: home, modules, custom, conflicts, updates, settings, wizard
ui/js/dialogs/         janelas: health, uninstall, sudo, pin
ui/js/dev/mock.js      backend simulado (navegador sem Tauri e testes); o app de verdade
                       nunca carrega (import dinâmico só sem `window.__TAURI__`)
```

Um import ES não pode ser reatribuído, por isso o que muda vive em `S` (de `core/state.js`).
`npm run lint` (ESLint) pega nome não declarado e import esquecido ou sobrando; o CI roda
junto com os testes de interface.

Quando precisa de root, o app pede a senha numa janela e a entrega ao `sudo -S -v` (nada é
guardado); os `sudo -n` do sync reaproveitam o ticket. Com argumentos o binário vira o CLI
(`hiraku-setup-manager sync --unattended` é o que o agendador roda), e o `.deb`/`.rpm`
instala também `/usr/bin/hiraku` (sem argumentos abre a TUI).

```sh
sudo apt install libwebkit2gtk-4.1-dev librsvg2-dev   # Linux, uma vez
cargo run -p hiraku-gui                                # app em modo dev
npm install && npx tauri build                         # instaladores em target/release/bundle
```

Abrir `crates/hiraku-gui/ui/index.html` direto no navegador usa dados de exemplo (bom para
mexer só no visual; `?hub` pula o assistente).

**Release**: `.github/workflows/release.yml` gera .deb/.rpm/AppImage, .dmg e .msi/.exe e o
`latest.json` do atualizador a cada tag `v*`. Precisa dos secrets `TAURI_SIGNING_PRIVATE_KEY`
e `TAURI_SIGNING_PRIVATE_KEY_PASSWORD` — a chave pública no `tauri.conf.json` é a mesma do
Comics Manager, então são os mesmos secrets de lá.

## Rodar

```sh
cargo test
cargo run -p hiraku-cli -- validate
cargo run -p hiraku-cli -- plan kitty --user
cargo run -p hiraku-cli -- install kitty --user   # recusa enquanto o sha256 for placeholder
cargo run -p hiraku-cli -- status
cargo run -p hiraku-cli -- configure kitty --set style=solid --first-apply pending
cargo run -p hiraku-cli -- conflicts
```

## Testes de interface

A interface do app (`crates/hiraku-gui/ui`) roda no navegador com um backend simulado (o
`MOCK` de `ui/js/dev/mock.js`) no lugar do Tauri. Os testes em `crates/hiraku-gui/ui-tests` (Playwright)
alimentam esse MOCK com o catálogo e as prévias **reais** do registry, gerados pelo mesmo
código do app (`cargo run -p hiraku-hub --example mock_data`), e falham em qualquer erro de
JavaScript da página.

```sh
npm install
npx playwright install chromium        # uma vez (ou PW_CHROME=/caminho/do/chrome)
npm run test:ui                        # gera target/ui-mock.json e roda tudo
npx playwright test personalizar       # só um arquivo
```

Cobrem o assistente do começo ao fim, as abas e atalhos, ligar módulos, Personalizar (paleta
do kitty, tema do Neovim sem mexer no Vim, estilos que se combinam, prévias de todos os
temas, alias `vim=nvim`), conflitos, lembrar o sudo (consentimento, regra antiga), verificar
integridade e desinstalar. O CI roda no job `ui` e guarda o relatório e o trace se falhar.

Para ver a interface sem o Tauri: `python3 -m http.server -d crates/hiraku-gui/ui` e abra
`index.html` (`?hub` pula o assistente; `&sudowide`, `&alias` simulam casos).

## Registry

`registry/modules/` traz os módulos que o app instala. A lista completa, com plataformas, versões
fixadas, opções, estilos e dependências, está em [MODULOS.md](MODULOS.md), gerada a partir dos
próprios manifests:

```sh
python3 scripts/gen-module-catalog.py           # depois de mexer em registry/modules
python3 scripts/gen-module-catalog.py --check   # o que o CI roda (falha se estiver velho)
```

Versões e `sha256` são preenchidos por `hiraku registry bump` (o `registry.yml` roda toda
segunda); o `install` recusa placeholder. Veja também `registry/README.md` e
`examples/settings.toml`.

**Para que serve** (`tags`): cada manifest diz em quais filtros da página Módulos ele entra,
com valores de uma lista fechada (`KNOWN_TAGS` em `manifest.rs`: `vim`, `tmux`, `kitty`,
`terminal`, `shell`, `git`, `arquivos`, `fonte`, `tema`, `dev`; outro valor é erro no
`validate`). O app ainda deduz o resto (`Manifest::designations`): o próprio programa
(`nvim` → Vim e Neovim) e as abas Descobrir em que ele aparece (`discover = ["tmux"]` →
tmux). Ex.: `tags = ["git", "terminal"]`. No terminal: `hiraku modules --para tmux`.

## Extensões locais (Fase 4)

Guia para quem escreve uma: [EXTENSOES.md](EXTENSOES.md). Por dentro:

- `crates/hiraku-core/src/extensions.rs`:
  - `scan` lê `<config>/extensions/*/module.toml`, valida o manifest, recusa o id de um módulo
    oficial e confere que `src` e `script` existem;
  - `digest` é o hash da pasta (caminho e bytes de cada arquivo, sem seguir links);
  - `Permissions::of` monta, do manifest, o que a extensão pode fazer;
  - `Trust` (`extensions-trust.toml` no estado) guarda id → hash permitido;
  - `with_extensions` junta as permitidas e com o hash igual aos manifests do registry;
  - `hold_back` tira do sync as habilitadas que não podem rodar, com uma nota (em vez do
    erro "não existe no registry").
- O `Services::reload_registry` (app e TUI) e o `hiraku sync` (inclusive o agendado) usam
  `with_extensions`; o catálogo marca `local = true`.
- `crates/hiraku-hub/src/extensions.rs`: listar, permitir, revogar e criar. Permitir e
  revogar gravam no Histórico com a chave `ext|<id>|<pasta de estado>`; o Desfazer volta o
  hash de antes. Se a pasta tiver mudado, a extensão volta como "mudou desde a permissão".
- App: seção no fim de Módulos (`ui/js/views/extensions.js`), com o diálogo que lista as
  permissões e o de criar (o id é sugerido pelo nome). Terminal: `hiraku ext`.

## Vários componentes por módulo

`[[install]]` com o mesmo `group` (padrão `main`) são **alternativas**: vale o primeiro que
casa com o ambiente. Grupos diferentes são **todos** instalados (programa + plugins + fonte).
O lockfile usa a chave `<módulo>` para o principal e `<módulo>#<grupo>` para os demais.

```toml
[[install]]                       # principal: pacote do sistema se houver root...
when = { os = "linux", root = true }
method = "pkg"
names = { dnf = "vim", apt = "vim" }
provides = ["vim"]                # ...e pula se já existir um vim no PATH

[[install]]
group = "plugin-airline"          # componente extra, falha vira aviso
optional = true
method = "git"
url = "https://github.com/vim-airline/vim-airline"
rev = "<commit completo>"
dest = "~/.vim/pack/plugins/opt/vim-airline"
bump = { branch = "master" }

[[install]]
group = "node"
method = "release"
version = "22.0.0"
url = "https://nodejs.org/dist/v{version}/node-v{version}-linux-x64.tar.xz"
sha256 = "..."
dest = "~/.local/share/hiraku/node"
strip_components = 1              # tira a pasta versionada de nível único
bins = [{ src = "bin/node", link = "~/.local/bin/node" }]
bump = { index_url = "https://nodejs.org/dist/latest-v24.x/", index_prefix = "node-v", index_suffix = "-linux-x64.tar.xz" }
```

## Configs: modos, opções e hooks

| `mode` | comportamento |
|---|---|
| `merge` (padrão) | cópia com merge de 3 vias; conflito fica pendente, sem marcadores no arquivo |
| `copy` | sobrescreve (com backup) |
| `symlink` | link para o arquivo do módulo |
| `seed` | cria só se não existir e nunca mais toca (estado do usuário: `lazy-lock.json`) |
| `block` | gerencia só um bloco com marcadores dentro de um arquivo seu (`~/.bashrc`) |

```toml
[[config]]
src = "files/shell.sh"
dest = { unix = "~/.bashrc" }
mode = "block"
[config.block]
begin = "# >>> ícaro-lira >>>"      # reaproveita os marcadores do install.sh atual
end = "# <<< ícaro-lira <<<"
check = ["bash", "-n", "{path}"]    # valida ANTES de gravar; se falhar, nada muda
only_if_exists = false              # true para ~/.zshrc

[options.opacity]
type = "number"                     # inteiro; com divisor = 100, 85 vira 0.85 no template
min = 30
max = 100
default = 85
divisor = 100

[[config]]
src = "files/palettes/{{ palette }}.conf"   # `src` também aceita template
dest = { unix = "~/.config/kitty/current-theme.conf" }

[[hook]]                            # scripts do módulo; nunca esperam senha (use `sudo -n`)
name = "fc-cache"
script = "hooks/fc-cache.sh"        # .sh roda com `sh`, .ps1 com PowerShell; ou argv = [...]
on = "once"                         # change (padrão) | always | once (por versão do script)
needs = ["fc-cache"]                # sem o comando, pula sem erro
optional = true
root = false                        # true: o sync pede `sudo -v` antes, enquanto estiver pendente
```

Variáveis disponíveis nos hooks: `HIRAKU_MODULE`, `HIRAKU_MODULE_DIR`, `HIRAKU_MODE`
(user|system), `HIRAKU_OS`, `HIRAKU_HOME`, `HIRAKU_BIN_DIR`, `HIRAKU_STATE_DIR`,
`HIRAKU_CHANGED`, `HIRAKU_UNATTENDED`, `HIRAKU_PRIVILEGE` e `HIRAKU_OPT_<OPÇÃO>`.

### Tipos de opção e metadados

| `type` | valor | no template |
|---|---|---|
| `choice` | um de `values` (com `labels` opcionais para exibir) | texto |
| `bool` | `true`/`false` | `{{ x }}` → true/false · `{{ x \| onoff }}` → on/off (tmux) |
| `number` | inteiro em `[min, max]` (`divisor` opcional) | número |
| `string` | texto de uma linha | texto · `{{ x \| json }}` → string JSON |
| `lines` | texto de várias linhas (vai como está) | texto |
| `color` | `#rrggbb` | texto |
| `keymaps` | lista JSON `[{"mode","lhs","rhs","desc","remap"}]` (modos: letras de `nivxoct`) | JSON |

Todas aceitam `label` (nome no app), `section` (agrupa no app; com seções, o app segue a
ordem do arquivo) e `description`. Uma `choice` pode ter `preview = "../outro-modulo/files/{value}.vim"`:
o app lê as cores do arquivo (`nome #rrggbb` ou `let s:nome = ['#rrggbb', n]`) e mostra cartões.

`[[config]]` com `triggers_hooks = false`: mudar aquele arquivo não dispara os hooks
`on = "change"` (as opções do nvim não rodam o `Lazy sync` a cada clique).

## Editores: vim, nvim e tmux pelo app

As opções do vim e do nvim (aparência, edição, copiar/colar, busca, atalhos, plugins,
extra) são geradas por `scripts/gen-editor-options.py` (rodar depois de mexer nele) e vão
para `files/hiraku.json`, um template que vira `~/.config/nvim/hiraku.json` e
`~/.vim/hiraku.json`:

- **nvim** (`lua/icaro/hiraku.lua`): aplica ao abrir, observa a pasta e reaplica quando o app
  grava (opções, atalhos com restauração do atalho anterior, tema, transparência, extra).
  Plugins desligados viram `enabled = false` em `plugins/zz_hiraku.lua`. A Central (`:RF`)
  lê os mesmos valores (via `state.lua`) e grava de volta com `hiraku set nvim ...`, em fila.
- **vim** (`config/hiraku.vim`): o mesmo em Vimscript, conferindo o arquivo a cada 2 s.
  `packadd` dos plugins condicionado a `HirakuPlugin()`.
- **tmux**: o `tmux.conf` é template; o hook `reload-config` faz `source-file` no tmux aberto.

`delete_mode`: `copy` (padrão do Vim), `blackhole` (d/c/x/s vão para `"_`; `<leader>d`
recorta) ou `x_only`. `paste_keeps`: `p` no visual não troca o que foi copiado.

## Manter as versões do registry em dia

`hiraku registry bump` (para quem mantém o registry, ou o CI dele) lê o `bump = {...}` de cada
passo, descobre a versão mais nova, baixa, calcula o sha256 e reescreve o manifest preservando
comentários; se algo mudou, sobe a `version` do `registry.toml`.

```sh
hiraku registry bump --registry registry/modules              # tudo
hiraku registry bump nvim tmux --registry registry/modules     # só alguns
hiraku registry bump --check --registry registry/modules       # só lista; sai com erro se houver pendência
```

Fontes: `github = "dono/repo"` (tag de `/releases/latest`, sem API), `index_url` + `index_prefix` +
`index_suffix` (ex.: nodejs.org), `redirect` (URL "sempre a última" que vira um arquivo fixado,
ex.: Adoptium) e, em passos `git`, `branch`.

## Sync e agendamento

```sh
hiraku enable kitty tmux
hiraku set kitty style=solid
hiraku pin nvim 0.10.*        # trava só o binário; configs continuam sincronizando
hiraku sync                   # interativo (pede sudo -v se precisar)
hiraku schedule install --every 6h
hiraku report
```

`sync --unattended` (o que o agendador roda) nunca pergunta nada: usa `sudo -n`, assume
modo `--user` e trata arquivo seu já existente como conflito pendente. Pacotes do sistema
(dnf/apt/pacman/zypper) são instalados uma vez e depois ficam a cargo do gerenciador do SO.

## Atualizações automáticas (configurar uma vez)

1. No seu computador, na raiz do repo: `scripts/setup-signing.sh`. Ele gera a chave minisign
   do registry, cadastra os secrets (`MINISIGN_SECRET_KEY`, `TAURI_SIGNING_PRIVATE_KEY` e a
   senha, reusando a chave do atualizador do Comics Manager), grava `keys/registry.pub` e faz
   o commit. Depois: `git push`.
2. `gh workflow run registry.yml` (ou Actions → Registry → Run workflow): busca as versões,
   commita no `main`, assina e publica a release `registry` (pré-release).
3. `git tag v0.1.0 && git push origin v0.1.0`: o `release.yml` gera os instaladores e o
   `latest.json` do atualizador.

4. Repositório DNF: depois do primeiro `dnf.yml` (roda no fim de cada release, ou
   `gh workflow run dnf.yml -f tag=v0.1.0`), ative o GitHub Pages em Settings → Pages →
   Deploy from a branch → `gh-pages` / root. O `scripts/publish-dnf.sh` assina os .rpm e o
   `repomd.xml` com a chave GPG do secret `RPM_GPG_PRIVATE_KEY` e mantém as últimas 5 versões.

Daí em diante: o `registry.yml` roda toda segunda (e a cada push em `registry/`), e cada tag
`v*` vira uma atualização do app. O app só aceita registry assinado por uma chave de
`keys/registry.pub` (embutida no binário); a URL padrão é a release `registry` deste repo
(`DEFAULT_REMOTE_URL`, sobrescrevível por `registry_url` no settings.toml ou
`$HIRAKU_REGISTRY_URL`). Sem chave em `keys/registry.pub`, o registry remoto fica desligado
sem erro.

Publicar manualmente: `MINISIGN_KEY_FILE=... scripts/publish-registry.sh` gera
`dist/registry.tar.gz` e `.minisig`.

## Ícones e logos

Módulos e apps mostram o logo oficial do programa; sem logo oficial, um ícone de linha do que
ele faz (busca, pasta, atividade...), nunca uma letra. A interface usa os ícones Lucide.

- Os SVGs ficam em `crates/hiraku-gui/ui/js/core/icons-data.js`, gerado por
  `node scripts/gen-icons.mjs` a partir dos pacotes Iconify em `devDependencies` (versões
  fixas): svg-logos e simple-icons (CC0), devicon (MIT) e lucide (ISC). Só entram os usados,
  então o app funciona sem internet. O CI roda `--check` para o arquivo não ficar velho.
- Para dar logo a um app ou módulo novo: acrescente em `APPS` ou `MODULES` no script
  (ex.: `meuapp: "logos:meuapp"`, ou `["simple-icons:x", "#cor"]` para um logo de uma cor
  só) e gere de novo. O teste `icones.spec.mjs` falha se algum card ficar sem SVG.
- Em JS: `icon("search")` (interface), `logo("app:firefox")` e `logoTile("mod:kitty", "sm")`
  (o logo num quadradinho neutro), `osKey(rótulo)` para o logo do sistema e
  `guessLogo(id, nome)` para reconhecer um app pelo nome do `.desktop`.

## Monitoramento de hardware (Sistema › Visão geral)

`crates/hiraku-hub/src/hardware.rs`: o `HwMonitor` usa o `sysinfo` (Linux, macOS e Windows)
para processador, memória, discos, temperaturas, rede e processos, e guarda a leitura
anterior: o uso de CPU e a velocidade da rede são medidos no intervalo entre duas leituras.
O app mantém um monitor só (`AppState.hw`) e a tela pede `hw_sample` a cada 2 s enquanto a
aba está aberta (para quando sai da página ou a janela some); os gráficos guardam ~2 min.

- O que o `sysinfo` não cobre fica em `crates/hiraku-core/src/hardware.rs` (só leitura de
  texto, com testes): GPU pelo `nvidia-smi`, pelo sysfs do amdgpu e nomes pelo `lspci -mm`;
  bateria por `/sys/class/power_supply` (saúde = capacidade atual / de fábrica) ou `pmset`
  no macOS; ventoinhas por `/sys/class/hwmon`.
- Discos de mentira ficam de fora (squashfs, tmpfs, overlay, montagens `fuse.*` de rede); a
  mesma partição em vários pontos (btrfs) aparece uma vez.
- Alertas em frases (`alerts`): disco quase cheio (só partições de 2 GB para cima),
  memória e swap no limite, temperatura perto do crítico, processador no talo, bateria
  gasta ou acabando.
- Encerrar processo: só os do seu usuário, com SIGTERM (o mesmo que fechar a janela), depois
  de uma confirmação que diz que o não salvo pode se perder. No terminal: `hiraku hw`.

## Manutenção (Sistema › Manutenção)

Parte pura em `crates/hiraku-core/src/maintenance.rs` (tamanhos de pasta com limite de
tempo, arquivos grandes, lixeira no padrão freedesktop com `.trashinfo`, links quebrados,
`journalctl --disk-usage`); o resto em `crates/hiraku-hub/src/maintenance.rs`.

- **Sem "otimizar tudo"**: cada item de limpeza (`CleanItem`) traz `what`, `risk` e `undo`,
  e a tela confirma com essas frases. O cache dos programas é por subpasta (escolhidas); o
  do próprio Hiraku e as miniaturas ficam de fora dessa lista. Itens com 0 bytes somem.
- Com root (pacotes baixados, journal): o diálogo do sudo antes e `sudo -n` depois, no
  registro de ações. Os backups do Hiraku não entram: o Histórico usa eles.
- **Arquivos grandes** vão para a lixeira (só arquivos, só dentro da pasta pessoal). Cada um
  vira uma mudança `system` no Histórico com a chave `trash|nome-na-lixeira|caminho`;
  Desfazer tira da lixeira (sem sobrescrever nada). Na lixeira eles também aparecem no
  gerenciador de arquivos, com "Restaurar".
- **Diagnóstico** (`diagnose`): espaço livre, atalhos quebrados em `~/.local/bin`
  (conserto com volta: chave `symlink|caminho`), `~/.local/bin` fora do PATH, serviços com
  falha (só quando o systemd responde, para não dizer "ok" sem ter olhado), relógio
  sincronizado, pacotes pela metade (`dpkg --audit`), falta de swap, lixeira grande.
- **Apps sem uso**: Flatpaks cuja pasta de dados (`~/.var/app/<id>`) não muda há 90 dias.
- Terminal: `hiraku doctor [fix <id>]`, `hiraku clean [item [partes]]`,
  `hiraku bigfiles [MB] [--trash N…]`.

## Dispositivos (Sistema › Dispositivos)

Parte pura em `crates/hiraku-core/src/devices.rs` (saídas do `xrandr`, `kscreen-doctor -j`,
`powerprofilesctl`, `pactl -f json`, `ratbagctl` e `openrgb --list-devices`; o formato de
uma tela); rodar em `crates/hiraku-hub/src/devices.rs`. O Hiraku **não** fala protocolo de
hardware: usa as ferramentas que já fazem isso (OpenRGB, Piper/libratbag), e aponta para
elas na página Apps quando faltam.

- **Telas**: o estado de uma tela vira um texto, `"1920x1080@60.00|normal|0,0|1.25|on"` ou
  `"off"`. `display_apply` aplica e devolve o de antes **sem registrar**; a tela (ou o
  `hiraku display`) pergunta "manter?" e, sem resposta em 15 s, chama `display_revert`.
  Só `display_confirm` grava no Histórico (chave `display|backend|saída`). Recusa modo que
  a tela não tem e desligar a única tela ligada. Quem muda: `xrandr` (X11) e
  `kscreen-doctor` (KDE, X11 ou Wayland). No GNOME com Wayland só o próprio GNOME muda
  (Mutter, por D-Bus com confirmação dele): aqui fica só para ver, lendo `/sys/class/drm`.
- **Energia**: `powerprofilesctl` (chave `power|perfil`, com Desfazer) e as chaves do GNOME
  de apagar a tela, suspender e botão de ligar.
- **Mouse, touchpad e teclado**: a tabela `GNOME_DEVICES` em `desktop.rs`, pelo mesmo
  caminho do gsettings da Área de trabalho (validação, releitura, Histórico). Layouts do
  teclado são o tipo `layouts`: a lista `xkb` em ordem (o primeiro é o padrão); fontes que
  não são `xkb` (ex.: `ibus`) ficam como estavam.
- **Áudio**: `pactl` (PulseAudio ou PipeWire com pipewire-pulse): padrão, volume até 150%,
  mudo. Muda na hora como o controle de volume e não vai para o Histórico.
- **Mouse de jogo**: `ratbagctl` (vem com o Piper) para listar e mudar o DPI; botões e luzes
  ficam no Piper.
- **RGB**: `openrgb --noautoconnect` com modo estático na cor escolhida, em todos os
  aparelhos ou em um; "Cor do tema" usa a cor principal do tema global. Perfis são os `.orp`
  de `~/.config/OpenRGB`. Não vai para o Histórico (o OpenRGB não informa a cor de antes),
  e a tela diz isso.
- Terminal: `hiraku devices`, `hiraku display <tela> <LxA@Hz> [--rotate] [--scale] [--pos] | --off`,
  `hiraku power <perfil>`, `hiraku audio output|input <nome> default|mute|unmute|<vol>`,
  `hiraku rgb <#cor> [--device N]`, `hiraku rgb profile <nome>`.

## Área de trabalho, inicialização e serviços

Parte pura em `crates/hiraku-core/src/desktop.rs` (qual desktop, formato GVariant do
gsettings, saída do Plasma e do systemctl, arquivos `.desktop`); rodar em
`crates/hiraku-hub/src/desktop.rs`. Nada pede root.

- **Área de trabalho** (Personalizar › "Área de trabalho"): GNOME (e derivados: Ubuntu, Pop,
  Budgie) pelo `gsettings`, só as chaves que a versão instalada tem (`list-keys`); KDE Plasma
  pelos `plasma-apply-*` e `kwriteconfig`. Os temas vêm das pastas `themes`/`icons` (GTK só
  com `gtk.css`, que é tema visual; "Emacs"/"Default" são de atalhos). Depois de gravar, lê
  de novo: se o valor não mudou, é erro (não finge que mudou).
- **Inicialização**: XDG autostart (vale no GNOME, KDE, XFCE...). Desligar um item do sistema
  grava uma cópia em `~/.config/autostart` com `Hidden=true` e
  `X-GNOME-Autostart-enabled=false` (como o GNOME faz); o arquivo do sistema não muda.
  Itens com `OnlyShowIn`/`NotShowIn` de outro desktop aparecem apagados.
- **Serviços**: `systemctl --user` (iniciar, parar, reiniciar, ligar/desligar no login); os
  do sistema só são listados. Sem o gerenciador do usuário rodando (contêiner, WSL) a página
  diz isso em vez de mostrar tudo "parado".
- **Histórico**: entradas do tipo `system` guardam, para cada coisa, a chave (ex.:
  `gs|org.gnome.desktop.interface|gtk-theme`, `autostart|discord.desktop`,
  `svc|syncthing.service|enabled`) com o valor de antes e o de depois. Desfazer volta só o
  que ainda está como a mudança deixou (`Services::system_undo`); `hiraku undo` também.

## Central de apps

A parte pura fica em `crates/hiraku-core/src/apps.rs`: o catálogo embutido
(`apps-catalog.toml`), as linhas de comando de cada fonte (`Target::install/remove/update/pin`)
e a leitura da saída de `flatpak`, `dpkg-query`, `rpm`, `pacman`, `zypper` e `brew`. Rodar fica
em `crates/hiraku-hub/src/apps.rs` (`apps_overview`, `run_app_job`, `app_detail`...).

- **Catálogo**: cada `[[app]]` tem id, nome, categoria (uma de `CATEGORIES`), descrição,
  página oficial (https) e o nome do pacote em cada fonte: `flatpak` (id do Flathub), `apt`,
  `dnf`, `pacman`, `zypper`, `brew`, `cask`, `winget`. Só repositórios oficiais: o VLC não tem
  `dnf` (fica no RPM Fusion), o Firefox não tem `apt` (no Ubuntu é um atalho para o snap). Um
  app sem fonte para o sistema some da lista. O teste `catalog_is_well_formed_and_trusted`
  confere tudo isso e que cada categoria tenha um recomendado.
- **Fontes**: Flathub primeiro quando há flatpak (isolado e sem senha), depois a distro. A
  tela deixa escolher por app. Pela distro só instala o que está no catálogo (mais o próprio
  pacote `flatpak`, para quem ainda não tem); pelo Flathub, qualquer id válido (vem da busca).
- **Leitura**: só o que já está na máquina. As atualizações do Flatpak usam `--cached` e as da
  distro o cache local (`apt list --upgradable`, `dnf --cacheonly`...): abrir a página não
  baixa nada. Cada comando tem limite de tempo.
- **Ações**: install, remove, update, pin e unpin, uma por vez. Com root (distro, ou Flatpak
  do sistema) o app pede a senha antes (`apps_need_root` + o diálogo do sudo) e roda com
  `sudo -n`; tudo com root vai para o registro de ações (`elevate::audit`). O andamento chega
  em `apps://progress`. Fixar versão: `flatpak mask`, `brew pin` e `apt-mark hold`.
- **Permissões**: `flatpak info --show-permissions` (instalado) ou
  `flatpak remote-info --show-metadata` (antes de instalar), resumidas em frases por
  `summarize_permissions`. Pacote da distro: avisa que roda sem sandbox.
- **Duplicado**: o mesmo app instalado por mais de uma fonte; em Detalhes dá para remover um.

## Tudo junto: tema global, fontes e ícones

`crates/hiraku-hub/src/look.rs`, no app em Personalizar › "Tudo junto".

- **Tema global**: um por paleta do kitty. Para o Neovim e o Vim escolhe o tema com as cores
  mais parecidas nas prévias: distância "redmean" entre fundo (peso 4), texto (2) e
  vermelho/verde/amarelo/azul/ciano, com claro casando com claro. Quando existe tema de
  mesmo nome (Tokyo Night, Catppuccin, Kanagawa) usa ele direto. O tmux pega o destaque,
  o fundo e o texto da própria paleta. Aplicar é uma mudança só no histórico ("Tema global
  «Nord»").
- **Em destaque**: `FEATURED` em `look.rs` (paleta, nome, etiqueta) põe um tema no topo da
  lista, em card largo com a etiqueta. Hoje é o **Iogurte** ("Popular"): a paleta `indigo`
  do kitty com o colorscheme `sassa` ("Iogurte") no Neovim e no Vim.
- **Fontes**: as Nerd Fonts dos módulos `font-*`, com "instalada?" (`fc-list`, ou a pasta de
  destino) e a fonte do kitty agora. Usar uma fonte habilita o módulo dela (instala no sync)
  e põe no kitty.
- **Ícones**: liga/desliga `nerd_font`/`tab_icons` no Neovim e no Vim juntos.

```sh
hiraku theme [list] | theme apply <tema>
hiraku font [list] | font use <família>
hiraku icons on|off
```

## Perfis (e importar/exportar)

`crates/hiraku-core/src/profiles.rs`. Um perfil guarda módulos habilitados, opções, versões
fixadas e estilos (`[[preset]]`, aplicados por cima das opções) com nome, descrição e ícone,
em `<config>/profiles/<slug>.toml`. O ativo fica em `profiles/.ativo`. Modo de instalação e
registry são da máquina e nunca entram.

- **Prontos** (embutidos, usam estilos do registry, então continuam válidos quando as opções
  mudam): Programação competitiva, Desenvolvimento, Escrita, Minimalista. Um teste confere
  que todo módulo e estilo deles existe no registry.
- **Aplicar** inteiro ou parcial (`only`: só esses módulos recebem o que o perfil tem; o
  resto fica). Grava por `history::save_settings` ("Perfil «X» aplicado"), então dá para
  desfazer no Histórico; devolve os módulos para sincronizar.
- **Comparar** dois perfis (ou com as preferências atuais) usa o mesmo `history::describe`.
- **Exportar** = o próprio TOML (com `hiraku_profile = 1`); o app grava em ~/Downloads e
  copia. **Importar** valida (tamanho, versão, nome) e avisa de módulos/estilos que este
  registry não tem.

```sh
hiraku profile list | save <nome> | use <nome> [--only nvim,kitty] | show <nome>
hiraku profile diff <a> [b] | duplicate <nome> | delete <nome>
hiraku profile export <nome> [arquivo] | import <arquivo>
```

No app: página Perfis (Ctrl+7) e "Usar o perfil …" na busca (Ctrl+K).

## Feedback do sync: progresso por módulo e o que fazer quando falha

O sync emite dois eventos novos:
- `Event::Begin` traz os módulos na ordem em que vão rodar;
- `Event::ModuleDone` traz o resultado de cada módulo: installed, updated, unchanged,
  config_only, skipped, unsupported, failed ou conflict.

O app mostra no dock:
- a barra por módulo (com o download do módulo atual somado);
- "4 de 7 · 12 s";
- o que está fazendo agora ("nvim: baixando 12 de 45 MB");
- um chip por módulo, com o log recolhido.

No fim, o dock vira um **resumo**: a contagem por resultado e, para cada problema, o que fazer.
Se tudo deu certo, o resumo some sozinho; se algo falhou, fica até ser fechado.

A sugestão vem do backend: `crates/hiraku-core/src/advice.rs` lê o erro mais as últimas 40
linhas de log do módulo, onde o dnf/apt diz o motivo de verdade. Ela fica gravada no
relatório, em `ModuleReport::advice`, com o texto e as ações:

| Caso | Ações |
|---|---|
| sem internet, 404, limite de acessos ou servidor fora do ar | `retry` / `registry` |
| sha256 diferente | `retry`, `pin` |
| precisa da senha do sudo | `sudo`, `mode_user` |
| gerenciador de pacotes travado por outro programa | `retry` |
| pacote que não existe na distro | `mode_user`, `retry` |
| falta o git | `enable_prereqs` |
| sem permissão | `health` |
| disco cheio | `retry` |
| hook que falhou | `log`, `health` |
| conflitos | `conflicts` |
| dependência que falhou | (sem ação: resolver a dependência primeiro) |
| módulo que saiu do registry | `disable` |

O app transforma as ações em botões, no resumo e em Atualizações. O CLI e a TUI mostram o
texto ("→ …") no relatório.

## Busca global e paleta de comandos (Ctrl+K)

`ui/js/components/palette.js` monta um índice na hora de abrir com:
- ações e páginas;
- cada módulo (habilitar/desabilitar, personalizar);
- os estilos;
- **todas as opções** do catálogo, por rótulo, chave, seção e descrição;
- **cada valor** das opções de escolha, com o atual marcado;
- as últimas mudanças, para desfazer.

A busca ignora acento e maiúscula. Cada termo tem que aparecer no texto, e os resultados
ficam em ordem de pontuação: começo do título > começo de palavra > meio, com peso por
grupo. Ao escolher um resultado:
- **opção** abre Personalizar na seção certa e destaca a linha (`data-opt="módulo.chave"`);
- **valor** é aplicado como no Personalizar (com "Aplicar ao vivo");
- **estilo** é aplicado;
- **ação** é executada.

## Simulação do sync (`--dry-run`)

`sync::plan_sync` responde "o que o sync faria" sem baixar, instalar, gravar nem mexer no
estado. Usa as mesmas regras do `run_sync`: ordem dos módulos, conflitos entre eles,
"assumir os arquivos" (Vim clássico ↔ Vim) e reparo. Para cada módulo, devolve:

- **instalações** (`installer::plan_install`): instalar/atualizar (de → para), já existe no
  PATH, fixado por pin, ou em dia;
- **arquivos** (`configs::simulate_module_configs`): para cada arquivo, criar, atualizar,
  mesclar com a sua edição, substituir com backup, linkar ou conflito, com o diff de hoje →
  depois. A decisão é a mesma função (`decide`) que o sync de verdade usa, então os dois não
  têm como divergir;
- **hooks** que rodariam (e quais usam sudo), opções que não valem mais e o `alias vim=nvim`
  que seria comentado.

```sh
hiraku sync --dry-run          # o mesmo, com --repair para simular o reparo
```

No app:
- "Ver o que vai mudar" fica no Início, em Atualizações e no menu Arquivo (Ctrl+Shift+S).
- Na aba Módulos, cada módulo ganha "O que muda?".
- Em Personalizar, com "Aplicar ao vivo" desligado, aparece "Revisar e aplicar".
- A janela da simulação tem "Aplicar agora", que roda o sync de verdade.
- Configurações › Sistema › "Mostrar o que vai mudar antes de sincronizar" põe a simulação antes de todo sync.

## Histórico (linha do tempo) e desfazer

Toda mudança vira uma entrada em `<estado>/history/timeline.jsonl` (`crates/hiraku-core/src/history.rs`),
com os conteúdos em `history/blobs/<sha256>` (sem repetição; ficam as 300 entradas mais novas e
os blobs que elas usam):

- **Preferências**: o app, a TUI e o CLI gravam o `settings.toml` por `history::save_settings`,
  que guarda o antes e o depois e descreve a mudança em português ("Neovim · Tema: Nord →
  Kanagawa", "Estilo «Competição» (Neovim)", "Habilitados: Neovim, tmux").
- **Sync**: enquanto o sync roda, toda gravação de config (`configs::write_atomic`, e o
  `alias vim=nvim` comentado) guarda o conteúdo de antes do arquivo; no fim vira uma entrada
  com o antes e o depois de cada arquivo que mudou e os programas instalados/atualizados.
  Sync que não muda nada não aparece. Arquivo acima de 1 MiB aparece sem o conteúdo.

**Desfazer** volta só as chaves daquela mudança que ainda estão como ela deixou (o que foi
mudado de novo depois fica). **Voltar a este ponto** deixa o `settings.toml` inteiro como
ficou depois da entrada. Os dois viram entradas novas (dá para desfazer o desfazer) e dizem
quais módulos precisam de sync; o app roda esse sync sozinho com "Aplicar ao vivo". Nas
entradas de sync dá para ver o diff de cada arquivo e restaurar o conteúdo de antes.

```sh
hiraku history            # as 20 mais novas (--all: todas)
hiraku history 12         # a entrada 12 inteira, com o diff de cada arquivo
hiraku undo               # desfaz a última mudança de preferências (ou: hiraku undo 12)
hiraku restore 12         # volta as preferências para logo depois da 12
```

## Lembrar o sudo (regra do sudoers)

Em Configurações → Sistema (ou `hiraku sudo remember`) o usuário pode deixar o hiraku instalar
sem senha. Nenhuma senha é guardada: o app grava `/etc/sudoers.d/hiraku-<usuário>` com **um
comando exato por pacote** que os módulos do registry usam (`/usr/bin/apt-get install -y tmux`,
...), num `Cmnd_Alias`, sem curinga. Um `.deb`/`.rpm` local, outro pacote, `remove` ou opções
extras continuam pedindo senha. Os pacotes de cada gerenciador estão no fim de
[MODULOS.md](MODULOS.md).

- **Consentimento separado**: ligar abre uma janela própria com os pacotes, o risco (instalar
  um pacote roda os scripts dele como root), o texto exato da regra e como desfazer; só grava
  depois de "Entendi". O pedido de senha na hora de instalar não oferece mais "lembrar".
- **Validação**: usuário (`[a-z_][a-z0-9_.-]*`), pacotes (`[A-Za-z0-9][A-Za-z0-9.+_-]*`) e o
  binário (só `/usr/bin`, `/usr/sbin`, `/bin`, `/sbin`, de root e não gravável por outros) são
  conferidos antes; o `visudo -cf` valida o arquivo antes do `install -m 0440`. Os testes de
  `elevate.rs` montam a regra de dnf, apt, pacman e zypper e passam cada uma no `visudo`.
- **Estado real**: o app lê `sudo -n -ll` (entradas com `!authenticate`) em vez de
  `sudo -l <comando>`, que responde "pode" para tudo o que o usuário roda com senha assim que
  existe qualquer NOPASSWD. Mostra quais pacotes estão liberados e quais faltam (registry
  ganhou pacote novo → "Atualizar a regra").
- **Regra antiga**: até a v0.1.13 a regra era `install -y *`. O app detecta (um pacote que não
  existe passaria sem senha) e oferece trocar pela restrita.
- **Revogar**: desligar no app, `hiraku sudo forget` ou `sudo rm /etc/sudoers.d/hiraku-<usuário>`.
- **Registro**: toda ação com sudo (install de pacote, hook com root, gravar/apagar a regra)
  vira uma linha em `~/.local/share/hiraku/root.log` (`hiraku sudo log`, ou o botão "Registro
  de ações com root").

## Pendências

- Método `script` e `.zip` ainda não implementados (retornam erro explícito).
