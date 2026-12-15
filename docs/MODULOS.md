# Catálogo de módulos

> Gerado por `scripts/gen-module-catalog.py` a partir de `registry/modules/*/module.toml`.
> Não edite à mão: rode `python3 scripts/gen-module-catalog.py` (o CI confere com `--check`).

O registry tem **36 módulos**.

| Módulo | O que faz | Plataformas | Como instala | Versão fixada | Opções | Estilos | Depende de |
|---|---|---|---|---|---|---|---|
| `atuin` | **atuin** — Histórico do shell com busca de verdade (Ctrl+R): por pasta, por sessão, com tempo e código de saída | Linux, macOS | binário fixado (sha256) · pacote do sistema | 18.28.0 | 7 | — | — |
| `bat` | **bat** — Substituto do cat com realce de sintaxe | Linux, macOS, Windows | binário fixado (sha256) · pacote do sistema | 0.27.0 | 4 | — | — |
| `btop` | **btop** — Monitor de CPU, memória, disco e processos, bonito e com mouse | Linux, macOS | pacote do sistema | da distro | — | — | — |
| `delta` | **delta** — Diffs do git bonitos: realce de sintaxe, números de linha e lado a lado | Linux, macOS, Windows | binário fixado (sha256) · pacote do sistema | 0.23.0 | 6 | — | — |
| `dev-prereqs` | **Pré-requisitos de build** — git, gcc, make e unzip (treesitter e mason do nvim compilam/descompactam) | Linux | pacote do sistema | da distro | — | — | — |
| `direnv` | **direnv** — Variáveis de ambiente por pasta: entra na pasta, carrega o .envrc; sai, descarrega | Linux, macOS | binário fixado (sha256) · pacote do sistema | 2.38.2 | — | — | — |
| `dust` | **dust** — O que está ocupando o disco, em árvore com barras (dust ~/Downloads) | Linux, macOS, Windows | binário fixado (sha256) · pacote do sistema | 1.2.8 | — | — | — |
| `eza` | **eza** — Substituto moderno do ls (com ícones) | Linux, macOS, Windows | binário fixado (sha256) · pacote do sistema | 0.23.5 | — | — | — |
| `fastfetch` | **fastfetch** — Resumo do sistema (visualizer do shell) | Linux, macOS, Windows | binário fixado (sha256) · pacote do sistema | 2.72.0 | — | — | — |
| `fd` | **fd** — find mais simples e rápido (fd nome, fd -e pdf) | Linux, macOS, Windows | binário fixado (sha256) · pacote do sistema | 10.5.2 | — | — | — |
| `font-caskaydia-cove` | **CaskaydiaCove Nerd Font** — Fonte com ícones (Nerd Font) a Cascadia Code da Microsoft, com ligaduras. Escolha no kitty → Fonte | Linux, macOS | pacote do sistema · binário fixado (sha256) | 3.5.1 | — | — | — |
| `font-fira-code` | **FiraCode Nerd Font** — Fonte com ícones (Nerd Font) com ligaduras (!=, =>, ===). Escolha no kitty → Fonte | Linux, macOS | pacote do sistema · binário fixado (sha256) | 3.5.1 | — | — | — |
| `font-hack` | **Hack Nerd Font** — Fonte com ícones (Nerd Font) clássica de programação, bem legível em tamanhos pequenos. Escolha no kitty → Fonte | Linux, macOS | pacote do sistema · binário fixado (sha256) | 3.5.1 | — | — | — |
| `font-jetbrains-mono` | **JetBrainsMono Nerd Font** — Fonte com ícones (Nerd Font) usada pelo kitty, vim e nvim | Linux, macOS | pacote do sistema · binário fixado (sha256) | 3.5.1 | — | — | — |
| `font-meslo` | **MesloLGS Nerd Font** — Fonte com ícones (Nerd Font) a recomendada pelo Powerlevel10k e por muitos prompts. Escolha no kitty → Fonte | Linux, macOS | pacote do sistema · binário fixado (sha256) | 3.5.1 | — | — | — |
| `fzf` | **fzf** — Busca fuzzy interativa | Linux, macOS, Windows | binário fixado (sha256) · pacote do sistema | 0.76.0 | 4 | — | — |
| `gh` | **GitHub CLI** — PRs, issues e releases do GitHub pelo terminal (gh pr create, gh pr checkout) | Linux, macOS, Windows | binário fixado (sha256) · pacote do sistema | 2.107.0 | — | — | — |
| `glow` | **glow** — Lê arquivos Markdown formatados no terminal (glow README.md) | Linux, macOS, Windows | binário fixado (sha256) · pacote do sistema | 3.1.0 | — | — | — |
| `hyperfine` | **hyperfine** — Mede o tempo de comandos com estatística (hyperfine 'sort a.txt' 'sort -u a.txt') | Linux, macOS, Windows | binário fixado (sha256) · pacote do sistema | 2.0.0 | — | — | — |
| `icaro-themes` | **Temas do Ícaro** — Colorschemes compartilhados pelo vim e pelo nvim (90 arquivos) | Linux, macOS | só configuração | — | — | — | — |
| `jdk` | **JDK 21 (Temurin)** — JDK para Java no vim/nvim (jdtls, javac) | Linux, macOS | binário fixado (sha256) · pacote do sistema | 21.0.13.1_2 | — | — | — |
| `jq` | **jq** — Ler e filtrar JSON no terminal: curl ... \| jq '.items[].name' | Linux, macOS, Windows | binário fixado (sha256) · pacote do sistema | 1.8.2 | — | — | — |
| `kitty` | **kitty** — Terminal com aceleração de GPU, com paleta e transparência configuráveis | Linux, macOS | pacote do sistema · binário fixado (sha256) | 0.51.1 | 21 | 7 | `font-jetbrains-mono`, `font-fira-code`, `font-caskaydia-cove` |
| `lazygit` | **lazygit** — Git em tela cheia: stage, commit, branch e rebase com o teclado | Linux, macOS, Windows | binário fixado (sha256) · pacote do sistema | 0.68.0 | 7 | — | — |
| `lf` | **lf** — Gerenciador de arquivos no terminal, com teclas do Vim e prévia | Linux, macOS, Windows | binário fixado (sha256) · pacote do sistema | r42 | 6 | — | — |
| `node` | **Node.js (LTS)** — Runtime exigido pelo coc.nvim e por servidores de linguagem do nvim | Linux, macOS, Windows | binário fixado (sha256) · pacote do sistema | 24.24.0 | — | — | — |
| `nvim` | **Neovim** — Neovim com lazy.nvim, LSP, temas do Ícaro e autocomplete | Linux, macOS, Windows | binário fixado (sha256) · pacote do sistema | 0.13.0 | 165 | 27 | `icaro-themes`, `font-jetbrains-mono` |
| `ripgrep` | **ripgrep** — Busca rápida (o telescope do nvim usa o rg) | Linux, macOS, Windows | binário fixado (sha256) · pacote do sistema | 16.0.0 | — | — | — |
| `shell` | **Shell (bash/zsh)** — Bloco no .bashrc/.zshrc, aliases (eza/bat/zoxide/fzf), starship e o visualizer de boas-vindas | Linux, macOS | só configuração | — | 9 | — | — |
| `starship` | **starship** — Prompt rápido e configurável | Linux, macOS, Windows | binário fixado (sha256) · pacote do sistema | 1.28.0 | — | — | — |
| `tealdeer` | **tldr (tealdeer)** — Exemplos curtos de qualquer comando: tldr tar, tldr git commit | Linux, macOS | pacote do sistema | da distro | — | — | — |
| `tmux` | **tmux** — Multiplexador de terminal (prefixo Ctrl+A) | Linux, macOS | pacote do sistema · binário fixado (sha256) | 3.8a | 27 | 7 | — |
| `vim` | **Vim** — Vim com tema, plugins (airline, nerdtree, fugitive, coc...) e wrapper que restaura o terminal | Linux, macOS | pacote do sistema · repositório git fixado num commit | da distro (+7 plugins git) | 124 | 26 | `icaro-themes`, `font-jetbrains-mono` |
| `vim-classico` | **Vim clássico (old school)** — O Vim do Ícaro de antes do Neovim e do app, instalado do jeito que era: escolha a versão na linha do tempo. Não roda junto com o Vim moderno (habilitar um desliga o outro) | Linux | só configuração | — | 1 | — | substitui `vim` |
| `zellij` | **zellij** — Multiplexador de terminal com painéis, abas e uma barra que mostra os atalhos (alternativa ao tmux) | Linux, macOS | binário fixado (sha256) · pacote do sistema | 0.46.1 | 7 | — | — |
| `zoxide` | **zoxide** — cd mais esperto (aprende suas pastas) | Linux, macOS, Windows | binário fixado (sha256) · pacote do sistema | 0.11.0 | — | — | — |

## Por designação

O filtro **Para** da página Módulos (e `hiraku modules --para <designação>`). Vem das `tags`
do manifest, do próprio programa e das abas Descobrir em que ele aparece.

| Para | Módulos |
|---|---|
| Vim e Neovim (`vim`) | `bat`, `delta`, `fd`, `fzf`, `icaro-themes`, `lazygit`, `lf`, `nvim`, `ripgrep`, `vim`, `vim-classico` |
| tmux (`tmux`) | `btop`, `fzf`, `icaro-themes`, `lazygit`, `tmux` |
| kitty (`kitty`) | `btop`, `fastfetch`, `font-caskaydia-cove`, `font-fira-code`, `font-hack`, `font-jetbrains-mono`, `font-meslo`, `glow`, `icaro-themes`, `kitty`, `starship`, `zellij` |
| Terminal (`terminal`) | `atuin`, `bat`, `btop`, `delta`, `dust`, `eza`, `fastfetch`, `fd`, `font-caskaydia-cove`, `font-fira-code`, `font-hack`, `font-jetbrains-mono`, `font-meslo`, `fzf`, `gh`, `glow`, `hyperfine`, `jq`, `kitty`, `lazygit`, `lf`, `ripgrep`, `shell`, `starship`, `tealdeer`, `tmux`, `zellij`, `zoxide` |
| Shell (`shell`) | `atuin`, `bat`, `btop`, `delta`, `direnv`, `dust`, `eza`, `fastfetch`, `fd`, `fzf`, `gh`, `glow`, `hyperfine`, `jq`, `lazygit`, `lf`, `ripgrep`, `shell`, `starship`, `tealdeer`, `zoxide` |
| Git (`git`) | `delta`, `gh`, `lazygit` |
| Arquivos (`arquivos`) | `bat`, `dust`, `eza`, `fd`, `lf`, `zoxide` |
| Fontes (`fonte`) | `font-caskaydia-cove`, `font-fira-code`, `font-hack`, `font-jetbrains-mono`, `font-meslo` |
| Temas (`tema`) | `icaro-themes` |
| Desenvolvimento (`dev`) | `dev-prereqs`, `direnv`, `gh`, `hyperfine`, `jdk`, `jq`, `node` |

## Pacotes do sistema que o hiraku instala

Com sudo, estes são os únicos pacotes que o hiraku instala pelo gerenciador da distro. É
também exatamente a lista que a regra do **Lembrar a senha do sudo** libera sem senha, um
comando por pacote, sem curinga (veja `hiraku sudo status`).

| Gerenciador | Pacotes |
|---|---|
| `dnf` | `btop` `gcc` `git` `kitty` `make` `tealdeer` `tmux` `unzip` `vim-enhanced` |
| `apt` | `btop` `gcc` `git` `kitty` `make` `tealdeer` `tmux` `unzip` `vim` |
| `pacman` | `btop` `gcc` `git` `kitty` `make` `tealdeer` `tmux` `unzip` `vim` |
| `zypper` | `btop` `gcc` `git` `kitty` `make` `tealdeer` `tmux` `unzip` `vim` |
