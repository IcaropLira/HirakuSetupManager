# Catálogo de módulos

> Gerado por `scripts/gen-module-catalog.py` a partir de `registry/modules/*/module.toml`.
> Não edite à mão: rode `python3 scripts/gen-module-catalog.py` (o CI confere com `--check`).

O registry tem **25 módulos**.

| Módulo | O que faz | Plataformas | Como instala | Versão fixada | Opções | Estilos | Depende de |
|---|---|---|---|---|---|---|---|
| `bat` | **bat** — Substituto do cat com realce de sintaxe | Linux, macOS, Windows | binário fixado (sha256) · pacote do sistema | 0.27.0 | — | — | — |
| `btop` | **btop** — Monitor de CPU, memória, disco e processos, bonito e com mouse | Linux, macOS | pacote do sistema | da distro | — | — | — |
| `dev-prereqs` | **Pré-requisitos de build** — git, gcc, make e unzip (treesitter e mason do nvim compilam/descompactam) | Linux | pacote do sistema | da distro | — | — | — |
| `eza` | **eza** — Substituto moderno do ls (com ícones) | Linux, macOS, Windows | binário fixado (sha256) · pacote do sistema | 0.23.5 | — | — | — |
| `fastfetch` | **fastfetch** — Resumo do sistema (visualizer do shell) | Linux, macOS, Windows | binário fixado (sha256) · pacote do sistema | 2.72.0 | — | — | — |
| `fd` | **fd** — find mais simples e rápido (fd nome, fd -e pdf) | Linux, macOS, Windows | binário fixado (sha256) · pacote do sistema | 10.5.2 | — | — | — |
| `font-caskaydia-cove` | **CaskaydiaCove Nerd Font** — Fonte com ícones (Nerd Font) a Cascadia Code da Microsoft, com ligaduras. Escolha no kitty → Fonte | Linux, macOS | pacote do sistema · binário fixado (sha256) | 3.5.1 | — | — | — |
| `font-fira-code` | **FiraCode Nerd Font** — Fonte com ícones (Nerd Font) com ligaduras (!=, =>, ===). Escolha no kitty → Fonte | Linux, macOS | pacote do sistema · binário fixado (sha256) | 3.5.1 | — | — | — |
| `font-jetbrains-mono` | **JetBrainsMono Nerd Font** — Fonte com ícones (Nerd Font) usada pelo kitty, vim e nvim | Linux, macOS | pacote do sistema · binário fixado (sha256) | 3.5.1 | — | — | — |
| `fzf` | **fzf** — Busca fuzzy interativa | Linux, macOS, Windows | binário fixado (sha256) · pacote do sistema | 0.75.0 | — | — | — |
| `glow` | **glow** — Lê arquivos Markdown formatados no terminal (glow README.md) | Linux, macOS, Windows | binário fixado (sha256) · pacote do sistema | 3.1.0 | — | — | — |
| `icaro-themes` | **Temas do Ícaro** — Colorschemes compartilhados pelo vim e pelo nvim (90 arquivos) | Linux, macOS | só configuração | — | — | — | — |
| `jdk` | **JDK 21 (Temurin)** — JDK para Java no vim/nvim (jdtls, javac) | Linux, macOS | binário fixado (sha256) · pacote do sistema | 21.0.13.1_2 | — | — | — |
| `kitty` | **kitty** — Terminal com aceleração de GPU, com paleta e transparência configuráveis | Linux, macOS | pacote do sistema · binário fixado (sha256) | 0.51.1 | 21 | — | `font-jetbrains-mono`, `font-fira-code`, `font-caskaydia-cove` |
| `lazygit` | **lazygit** — Git em tela cheia: stage, commit, branch e rebase com o teclado | Linux, macOS, Windows | binário fixado (sha256) · pacote do sistema | 0.67.0 | — | — | — |
| `node` | **Node.js (LTS)** — Runtime exigido pelo coc.nvim e por servidores de linguagem do nvim | Linux, macOS, Windows | binário fixado (sha256) · pacote do sistema | 24.24.0 | — | — | — |
| `nvim` | **Neovim** — Neovim com lazy.nvim, LSP, temas do Ícaro e autocomplete | Linux, macOS, Windows | binário fixado (sha256) · pacote do sistema | 0.13.0 | 165 | 27 | `icaro-themes`, `font-jetbrains-mono` |
| `ripgrep` | **ripgrep** — Busca rápida (o telescope do nvim usa o rg) | Linux, macOS, Windows | binário fixado (sha256) · pacote do sistema | 16.0.0 | — | — | — |
| `shell` | **Shell (bash/zsh)** — Bloco no .bashrc/.zshrc, aliases (eza/bat/zoxide/fzf), starship e o visualizer de boas-vindas | Linux, macOS | só configuração | — | 3 | — | — |
| `starship` | **starship** — Prompt rápido e configurável | Linux, macOS, Windows | binário fixado (sha256) · pacote do sistema | 1.28.0 | — | — | — |
| `tealdeer` | **tldr (tealdeer)** — Exemplos curtos de qualquer comando: tldr tar, tldr git commit | Linux, macOS | pacote do sistema | da distro | — | — | — |
| `tmux` | **tmux** — Multiplexador de terminal (prefixo Ctrl+A) | Linux, macOS | pacote do sistema · binário fixado (sha256) | 3.8a | 23 | — | — |
| `vim` | **Vim** — Vim com tema, plugins (airline, nerdtree, fugitive, coc...) e wrapper que restaura o terminal | Linux, macOS | pacote do sistema · repositório git fixado num commit | da distro (+7 plugins git) | 124 | 26 | `icaro-themes`, `font-jetbrains-mono` |
| `vim-classico` | **Vim clássico (old school)** — O Vim do Ícaro de antes do Neovim e do app, instalado do jeito que era: escolha a versão na linha do tempo. Não roda junto com o Vim moderno (habilitar um desliga o outro) | Linux | só configuração | — | 1 | — | substitui `vim` |
| `zoxide` | **zoxide** — cd mais esperto (aprende suas pastas) | Linux, macOS, Windows | binário fixado (sha256) · pacote do sistema | 0.11.0 | — | — | — |

## Por designação

O filtro **Para** da página Módulos (e `hiraku modules --para <designação>`). Vem das `tags`
do manifest, do próprio programa e das abas Descobrir em que ele aparece.

| Para | Módulos |
|---|---|
| Vim e Neovim (`vim`) | `bat`, `fd`, `fzf`, `icaro-themes`, `lazygit`, `nvim`, `ripgrep`, `vim`, `vim-classico` |
| tmux (`tmux`) | `btop`, `fzf`, `icaro-themes`, `lazygit`, `tmux` |
| kitty (`kitty`) | `btop`, `fastfetch`, `font-caskaydia-cove`, `font-fira-code`, `font-jetbrains-mono`, `glow`, `icaro-themes`, `kitty`, `starship` |
| Terminal (`terminal`) | `bat`, `btop`, `eza`, `fastfetch`, `fd`, `font-caskaydia-cove`, `font-fira-code`, `font-jetbrains-mono`, `fzf`, `glow`, `kitty`, `lazygit`, `ripgrep`, `shell`, `starship`, `tealdeer`, `tmux`, `zoxide` |
| Shell (`shell`) | `bat`, `btop`, `eza`, `fastfetch`, `fd`, `fzf`, `glow`, `lazygit`, `ripgrep`, `shell`, `starship`, `tealdeer`, `zoxide` |
| Git (`git`) | `lazygit` |
| Arquivos (`arquivos`) | `bat`, `eza`, `fd`, `zoxide` |
| Fontes (`fonte`) | `font-caskaydia-cove`, `font-fira-code`, `font-jetbrains-mono` |
| Temas (`tema`) | `icaro-themes` |
| Desenvolvimento (`dev`) | `dev-prereqs`, `jdk`, `node` |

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
