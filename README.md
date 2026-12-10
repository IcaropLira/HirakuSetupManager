# Hiraku Setup Manager

Instala e mantém o setup do Ícaro — **kitty, tmux, Vim/Neovim, o shell e utilitários**
(starship, eza, bat, zoxide, fzf, fastfetch, ripgrep, fd, lazygit, delta, gh, atuin, direnv, zellij, lf, jq, dust,
hyperfine, glow, btop, tldr, Node, JDK, Nerd Fonts) — num app
desktop que depois vira o hub de configuração.

![Início](docs/img/inicio.png)

## Instalar

Baixe o instalador do seu sistema na [última release](https://github.com/IcaropLira/HirakuSetupManager/releases/latest):

| Sistema | Arquivo |
|---|---|
| Ubuntu / Debian | `.deb` |
| Fedora | `.rpm` |
| Qualquer Linux | `.AppImage` |
| Linux sem sudo / sem FUSE (laboratório) | o instalador abaixo |
| Só o terminal, qualquer Linux x86_64 | `hiraku-linux-x86_64` |
| macOS | `.dmg` |
| Windows | `.msi` ou `-setup.exe` |

### Sem sudo e sem FUSE (PC de laboratório)

```sh
curl -fsSL https://github.com/IcaropLira/HirakuSetupManager/releases/latest/download/instalar-sem-sudo.sh | sh
```

Tudo fica na sua pasta pessoal: o comando `hiraku` e o app em `~/.local`, com atalho no menu
(abre também com `hiraku-setup-manager`). Sem FUSE, o app roda no modo "extrair e rodar" do
AppImage, descompactando em `~/.cache` (o `/tmp` de laboratório às vezes não deixa executar).
Só o terminal: `... | sh -s -- --so-terminal`.

Já baixou o `.AppImage` e o PC não tem FUSE? Dá para abrir direto:

```sh
chmod +x Hiraku*.AppImage
./Hiraku*.AppImage --appimage-extract-and-run
```

Os programas que o app instala também vão para a pasta pessoal quando não há sudo (o
assistente pergunta).

### Fedora pelo dnf

```sh
sudo curl -fsSL -o /etc/yum.repos.d/hiraku.repo https://icaroplira.github.io/HirakuSetupManager/rpm/hiraku.repo
sudo dnf install hiraku-setup-manager
```

Depois, `sudo dnf upgrade` traz as versões novas junto com o resto do sistema.

Na primeira vez o app abre um assistente: se você tem sudo, qual editor, o que instalar,
paleta/transparência do terminal e se quer atualização automática. Nada é gravado até o
último passo.

![Assistente](docs/img/assistente.png)

## Depois de instalado

- **Estilos do Vim e do Neovim**: no topo da página de cada editor, um clique troca o perfil
  inteiro, com uma prévia de como o editor fica. São três grupos que se combinam (ex.:
  Competição + Bolhas + Papel):

  | Recursos (quanto faz) | |
  |---|---|
  | **Bruto** | o editor puro: sem tema, sem destaque de sintaxe, sem plugins |
  | **Dalton** | só destaque de sintaxe, tema e as opções básicas |
  | **Competição** | template ao criar `.cpp/.java/.py`, teclas de compilar/executar/testar, fecha-pares, folha de atalhos; sem autocomplete |
  | **Competição + AC** | Competição + autocomplete em C++, Java e Python |
  | **Leve** | tudo que ajuda a programar, sem os enfeites que pesam (no Vim: sem o coc) |
  | **Projeto** | Full + extras de git e de navegar entre arquivos |
  | **Escrita** | quebra de linha, corretor (Neovim), markdown e modo foco, sem autocomplete |
  | **Full** | tudo |
  | **Old School** (só Vim) | o Vim de antes do Neovim (o módulo Vim clássico, com o visual da época) |

  | Barras (em cima e embaixo) | |
  |---|---|
  | **Clássico** | header e abas em cima, barra completa com setas embaixo |
  | **Inclinado** / **Bolhas** / **Blocos** | o mesmo com cortes diagonais, pílulas redondas ou blocos retos |
  | **Enxuto** | nada em cima, barra fina embaixo |
  | **Por janela** (só Neovim) | cada split com a própria barra |
  | **Sem barras** | só o código |

  | Aparência (cores e margens) | |
  |---|---|
  | **Padrão** | o tema escolhido no editor, números relativos, ícones |
  | **O do LOL** · **Iogurte** · **Meia-noite** · **Tóquio** (Neovim) | temas escuros |
  | **Neon** · **Matrix** · **Retrô** | cyberpunk, verde no preto, gruvbox sem ícones |
  | **Papel** · **Apresentação** | claros (o segundo com números absolutos, para projetor) |
  | **Vidro** | fundo transparente (o do terminal) |
  | **Zen** | sem números nem margem |

  Os plugins continuam instalados em todos os estilos, então voltar é instantâneo; vale ao
  reabrir o editor. Mexer numa opção depois deixa o grupo como "personalizado".
  No terminal (máquina de prova sem interface): `hiraku style vim` lista e
  `hiraku style vim competicao && hiraku sync` troca.
- **Personalizar por área**: cada programa separa as opções em categorias (Visual, Layout,
  Edição, Atalhos, Recursos, Avançado) e, dentro delas, por parte da tela. No Vim e no Neovim,
  as áreas visuais mostram uma prévia do editor que muda junto com as opções:
  - **Tema e cores** e **Criador de tema**: o colorscheme e cores próprias por cima dele (fundo,
    texto, barra, abas, linha do cursor, números, comentários, strings, funções, tipos,
    palavras-chave, operadores, seleção, busca, erros/avisos, bordas e popups);
  - **Barra de status**: formato (setas, inclinado, bolhas, blocos) e cada pedaço: modo,
    arquivo, branch, alterações do git, erros, linguagem, LSP, codificação, %, linha:coluna,
    macro gravando, projeto, hora e indicadores da Central;
  - **Abas e topo**: header (tema e caminho, só o caminho ou caminho + símbolos/breadcrumbs),
    abas com ícone, botão de fechar, números, separador e erros;
  - **Margem**, **Cursor e rolagem** (formato por modo, piscar, rastro, rolagem suave, barra de
    rolagem com marcas), **Indentação** (guias, símbolo, bloco atual, parênteses coloridos),
    **Janelas e popups** (bordas, onde aparece o `:`, notificações) e **Extras visuais**;
  - **Explorador** (lado, largura, ocultos, git, abrir junto) e **Layouts** (IDE, Estudo com o
    enunciado ao lado, Zen; `:Layout ide|estudo|zen|normal` com o editor aberto).
- **kitty**: paleta, opacidade, desfoque, imagem de fundo, fonte (JetBrains Mono, Fira Code,
  Caskaydia Cove, todas Nerd Font), tamanho, altura da linha, ligaduras, padding, barra de
  título, bordas entre painéis, cursor e abas.
- **`vim` é o Vim, `nvim` é o Neovim**: com qualquer um dos dois habilitado, todo sync procura
  apelidos que trocam um pelo outro (`alias vim=nvim`, `alias nvim=vim`, funções), em qualquer
  arquivo que o shell carregue (o app rastreia a inicialização do bash/zsh), e comenta a linha
  com backup; se vier de um arquivo do sistema, um `unalias vim nvim` vai para o fim do
  ~/.bashrc. O wrapper ~/.local/bin/vim nunca aponta para o Neovim (nem quando o /usr/bin/vim
  do sistema é um link para o nvim), e o Verificar integridade avisa se algo ainda trocar.
- **Personalizar**: tudo do kitty, tmux, Vim e Neovim, aplicado na hora — inclusive com o
  editor/terminal aberto:
  - **kitty**: paleta, opacidade, desfoque;
  - **tmux**: prefixo, mouse, cores e posição da barra, relógio, teclas de divisão, atalhos extras;
  - **Vim e Neovim**: tema (com prévia de código), numeração, indentação, mouse, área de
    transferência, *o que o `dd`/`x`/`c` fazem* (copiam ou não), colar sem perder o copiado,
    busca, tecla líder, **seus atalhos** (com prontos como `jk` para sair do insert), plugins
    liga/desliga e um campo de configuração extra;
  - **Teclas de função**: qual tecla faz cada ação (tema, explorer, compilar, executar,
    testar, terminal, fecha-pares, modo silencioso, folha de atalhos, Central...). A folha
    de atalhos (F12) mostra as teclas atuais;
  - **Central**: o que liga e desliga (autocomplete por linguagem, inlay hints, destaque de
    parênteses, header, dicas e avisos do LSP...), sincronizado com as teclas e com a
    Central de dentro do Neovim;
  - **Templates**: o texto de todo arquivo novo `.cpp`, `.c`, `.py` e `.java`
    (`__CURSOR__` marca onde o cursor começa).
  A Central de configurações dentro do Neovim (`:RF`) mostra e altera os mesmos valores.
- **Módulos** com busca e filtro **Para**: só os do Vim e Neovim, do tmux, do kitty, do
  terminal, do shell, de Git, fontes, temas ou desenvolvimento (cada card mostra para que
  serve; clicar filtra). No terminal: `hiraku modules --para vim`.
- **Estilos prontos** também no tmux (Do Ícaro, Clássico, Sessões que voltam; barras Ciano,
  Rosa, Nord, Sem barra) e no kitty (Do Ícaro, Foco, Programação; Vidro, Sólido, OLED, Claro).
- **Personalizar** cada ferramenta: tema e estilo do bat, layout e prévia do fzf, ícones e
  bordas do lazygit, lado a lado e tema do delta, busca do atuin, tema do zellij, colunas
  do lf, e no shell os atalhos (ls/cat/cd) que dá para desligar. O menu de programas tem o
  mesmo filtro **Para** da página Módulos.
- **Extensões locais**: módulos seus, no mesmo formato dos oficiais, em
  `~/.config/hiraku/extensions/<id>/`. Nenhuma roda antes de você ver o que ela pode fazer
  (pacotes, downloads, scripts, arquivos) e permitir; se algum arquivo mudar, a permissão
  cai até você rever. Em Módulos › Extensões locais, ou `hiraku ext new|show|allow|revoke`.
  Guia: [docs/EXTENSOES.md](docs/EXTENSOES.md).
- **Descobrir** (uma aba em cada programa): plugins e programas que combinam com ele,
  desligados até você ligar — sessões que sobrevivem ao reboot no tmux (resurrect/continuum),
  sessões rápidas (sessionist), menu com busca (tmux-fzf), abrir seleção (tmux-open) e salvar
  o painel em arquivo (logging); no zsh, sugestões e cores enquanto digita;
  `Ctrl+h/j/k/l` entre tmux e editor, flash/oil/surround/lazygit no Neovim, fzf/commentary/
  gitgutter no Vim, e ferramentas como lazygit, delta, gh, fd, glow, btop e tldr; no kitty, as
  fontes Hack e Meslo e o zellij.
- **Senha do sudo**: em Configurações → Sistema dá para lembrar a autorização, com uma janela
  de consentimento que mostra exatamente o que é liberado. A senha não é guardada: o hiraku
  cria uma regra em `/etc/sudoers.d` que deixa instalar sem senha **só os pacotes que ele usa**
  (lista em [docs/MODULOS.md](docs/MODULOS.md)), um por um, sem curinga — qualquer outro
  pacote ou arquivo `.deb`/`.rpm` continua pedindo senha. Desfaz desligando ali ou com
  `hiraku sudo forget`; `hiraku sudo log` mostra tudo o que foi feito com root. Sem sudo na
  máquina, use o modo "Só no meu usuário".
- **Verificar integridade** (Início, menu Ajuda ou Ctrl+I): confere arquivo por arquivo
  se o que o app manda está mesmo no disco (arquivo antigo no lugar, editado à mão,
  desatualizado, faltando), se o último sync deu erro, se os comandos existem num terminal
  novo, se o `vim` é o completo (o vim-minimal ignora a configuração) e se o Neovim é 0.10+.
  **Reparar** grava tudo de novo como esperado, com backup (`hiraku sync --repair` no terminal).
- **Buscar** (Ctrl+K, ou o campo no topo): acha qualquer coisa pelo nome, com ou sem acento —
  uma opção de qualquer programa (leva até ela em Personalizar e destaca), um tema ou paleta
  (Enter já aplica), um estilo, um módulo para ligar/desligar, uma ação (sincronizar,
  simular, verificar integridade, desfazer…) ou uma mudança recente para desfazer.
- **Sync com acompanhamento**: barra por módulo, o que está fazendo agora e o tempo; no fim,
  um resumo (instalados, atualizados, em dia, falhas, conflitos) e, para cada problema, o que
  provavelmente aconteceu e um botão para resolver (tentar de novo, usar a senha do sudo,
  trocar para "só no meu usuário", resolver conflitos, fixar a versão, ver o log…).
- **Ver o que vai mudar** (Ctrl+Shift+S): simula o sync sem fazer nada. Mostra o que seria
  instalado ou atualizado, cada arquivo que mudaria (com o diff, e se mesclaria com uma
  edição sua ou viraria conflito) e os hooks. Daí é só "Aplicar agora". Dá para deixar
  isso sempre antes de sincronizar (Configurações › Sistema). No terminal: `hiraku sync --dry-run`.
- **Tudo junto** (Personalizar): um tema que deixa kitty, Neovim, Vim e tmux com as mesmas
  cores de uma vez (28, com filtro claros/escuros; o Iogurte vem em destaque), a Nerd Font do terminal (mostra se está
  instalada e instala no sync) e os ícones nos editores. No terminal: `hiraku theme`,
  `hiraku font`, `hiraku icons`.
- **Apps** (Ctrl+8): uma central de aplicativos recomendados por categoria (navegadores,
  produtividade, desenvolvimento, design, multimídia, comunicação, jogos, utilitários), só de
  fontes oficiais: o **Flathub** (isolado, permissões à vista, sem senha) ou o repositório da
  distro. Cada app mostra de onde vem; marque vários e instale de uma vez. Mostra versão,
  tamanho, atualizações (com "Atualizar tudo"), duplicados (Flatpak e pacote da distro ao
  mesmo tempo), as permissões antes de instalar, e fixa a versão. Busca no Flathub inteiro,
  e sem Flatpak oferece instalá-lo. No terminal: `hiraku apps`.
- **Área de trabalho** (Personalizar): estilo claro/escuro, cor de destaque, tema dos apps,
  ícones, cursor, papel de parede, fontes, suavização e animações do GNOME ou do KDE Plasma.
  Muda na hora e fica no Histórico, com Desfazer. No terminal: `hiraku desktop`.
- **Sistema** (Ctrl+9): a **visão geral** do computador (processador por núcleo, memória,
  vídeo, bateria com saúde e tempo restante, rede, discos, temperaturas, ventoinhas e quem
  mais gasta agora, com alertas em frases e gráficos dos últimos 2 minutos; `hiraku hw`); a
  **manutenção** (diagnóstico de problemas comuns com conserto, limpeza escolhida item por
  item dizendo o que apaga, o risco e se volta, arquivos grandes para a lixeira com desfazer,
  apps sem uso; `hiraku doctor`, `hiraku clean`, `hiraku bigfiles`); os **dispositivos**
  (telas — resolução, atualização, rotação e escala, voltando sozinho em 15 s se você não
  confirmar —, perfil de energia, quando apagar a tela e suspender, saída e entrada de áudio,
  mouse, touchpad e layouts do teclado, DPI de mouses de jogo pelo Piper e iluminação RGB
  pelo OpenRGB, inclusive na cor do tema; `hiraku devices`, `hiraku display`,
  `hiraku power`, `hiraku audio`, `hiraku rgb`); os apps que abrem no login (ligar,
  desligar, pôr um app, tirar) e os serviços do seu usuário (iniciar, parar, ligar no
  login); os do sistema aparecem só para ver. Cada ação explica o que muda, o risco e como
  volta; o que pede senha avisa antes. No terminal: `hiraku startup`, `hiraku service`.
- **Perfis** (Ctrl+7): o setup inteiro com nome — programas, opções, estilos e versões
  fixadas — para trocar de uma vez. Vêm prontos Programação competitiva, Desenvolvimento,
  Escrita e Minimalista; salve os seus, duplique, compare, pegue **só uma parte** ("só o
  Neovim desse perfil"), exporte para um arquivo e importe o de outra pessoa. Trocar de
  perfil fica no Histórico (dá para desfazer). No terminal: `hiraku profile …`.
- **Histórico** (Ctrl+6): tudo o que o hiraku mudou — preferências, arquivos de config que o
  sync gravou (com o diff) e programas instalados. **Desfazer** volta só aquela mudança;
  **Voltar a este ponto** deixa as preferências como estavam ali; um arquivo pode voltar ao
  conteúdo de antes do sync. O Início mostra as mudanças recentes. No terminal:
  `hiraku history`, `hiraku undo`, `hiraku restore <n>`.
- **Desinstalar**: em cada módulo (aba Módulos) ou tudo de uma vez (Configurações → Sistema).
  As configurações saem e os arquivos de antes do hiraku voltam; os editados à mão saem com
  cópia no backup; plugins e programas baixados são apagados; pacotes do sistema ficam (o
  resumo mostra o comando). "Desinstalar o app" faz tudo isso, apaga os dados do app e
  remove o próprio app. No terminal: `hiraku uninstall <módulo>... | --all`.
- **kitty × terminal normal**: o kitty abre o shell em modo de login, então pode achar outro
  `vim`/`nvim` no PATH. O bloco do Shell agora põe `~/.local/bin` sempre na frente, o sync
  remove as sobras do install.sh antigo (Neovim velho em `~/.local/nvim-icaro`, wrapper do
  vim quebrado, links quebrados) e a verificação de integridade compara os dois terminais.
- **Vim clássico (old school)**: o Vim de antes do Neovim, instalado pelo instalador original
  da época. Uma linha do tempo com 8 versões (09/09 a 07/10/2026) no Personalizar; trocar de
  versão reinstala. Não roda junto com o Vim moderno (habilitar um desliga o outro).
- **Módulos**: liga/desliga o que o hiraku mantém, fixa versões.
- **Conflitos**: se você editou um arquivo que o hiraku também quer mudar, nada é
  sobrescrito — você vê o diff e escolhe.
- **Atualizações**: tudo se atualiza sozinho:
  - **programas e configs**: um sync agendado (6 h ou diário) baixa o registry assinado
    publicado neste repositório e instala as versões novas;
  - **o próprio app**: procura versão nova ao abrir e a cada 6 h, baixa em segundo plano
    e só pede para reiniciar.

![Personalizar](docs/img/personalizar.png)

No terminal, o mesmo programa responde como `hiraku` (`.deb`/`.rpm`): `hiraku` abre a
versão de terminal (TUI), `hiraku sync`, `hiraku set kitty palette=nord`, `hiraku --help`.

## Como as atualizações chegam

```
GitHub Actions                                   seu computador
──────────────                                   ──────────────
registry.yml (toda segunda)                      sync agendado (systemd/launchd/schtasks)
  hiraku registry bump → versões novas             baixa registry.tar.gz + .minisig
  commit no main                                   confere a assinatura (keys/registry.pub)
  assina (minisign) → release "registry"   ───►    instala o que mudou

  antes: scripts/smoke-editors.py abre o Vim e
  o Neovim com tudo ligado; erro = não publica

tag v* → release.yml                             app aberto
  instaladores + latest.json assinado      ───►    tauri-plugin-updater baixa e instala
  dnf.yml: .rpm assinado no GitHub Pages   ───►    sudo dnf upgrade
```

## Desenvolvimento

Veja [docs/DESENVOLVIMENTO.md](docs/DESENVOLVIMENTO.md) (arquitetura, CLI, registry,
como rodar e publicar) e [docs/MODULOS.md](docs/MODULOS.md) (catálogo dos módulos, gerado
dos manifests). Resumo:

```sh
cargo test --workspace --exclude hiraku-gui
npm install && npm run test:ui     # testes de interface (Playwright)
cargo run -p hiraku-gui            # app (Linux: libwebkit2gtk-4.1-dev)
cargo run -p hiraku-cli -- tui     # versão de terminal
```

Publicar uma versão do app: `git tag v0.2.0 && git push origin v0.2.0`.

Plugins do Neovim: o hiraku instala só as versões testadas, as de
`registry/modules/nvim/files/seed/lazy-lock.json` (vai para `~/.config/nvim/hiraku-lock.json`;
o bootstrap aplica por cima do `lazy-lock.json` e roda `Lazy! restore`, nunca `Lazy sync`).
Para atualizar: `:Lazy update` numa pasta pessoal de teste, copie o `lazy-lock.json` para o
registry e rode `python3 scripts/smoke-editors.py` (o CI roda também): ele abre o Vim e o Neovim
com todos os plugins ligados e falha em qualquer erro.

## Instalador antigo

O `install.sh` em shell continua em [`legacy/`](legacy/) e funciona como antes
(`legacy/install.sh`). Os arquivos de configuração foram migrados para `registry/modules/`.

---

Criado por Ícaro Pinto Lira. Licença [MIT](LICENSE).
