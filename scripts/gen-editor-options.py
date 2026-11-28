"""Uso: python3 scripts/gen-editor-options.py .

Gera as [options] do vim e do nvim (mesmo conjunto, padrões de cada editor) e o
template files/hiraku.json que cada editor lê. Rodar da raiz do repo."""
import json, re, sys

ROOT = sys.argv[1]
MOD = f"{ROOT}/registry/modules"

# id -> título dos temas do Ícaro (o catálogo do nvim é gerado a partir do vim).
cat = open(f"{MOD}/nvim/files/config/lua/icaro/catalog.lua").read()
icaro = re.findall(r'id = "([^"]+)", title = "([^"]+)"', cat)
plug = re.findall(r'\{ id = "([^"]+)",\s*title = "([^"]+)"', open(f"{MOD}/nvim/files/config/lua/icaro/themes.lua").read())
files = {f[:-4] for f in __import__("os").listdir(f"{MOD}/icaro-themes/files/icaro-theme/colors")}
icaro = [(i, t) for i, t in icaro if i in files]

def q(s):
    return json.dumps(s, ensure_ascii=False)

# (ação, nome, padrão no Vim, padrão no Neovim). None = não existe naquele editor.
FKEYS = [
    ("theme_next", "Próximo tema (:Th)", "<F1>", "<F1>"),
    ("theme_prev", "Tema anterior (:Pv)", "<S-F1>", "<S-F1>"),
    ("explorer", "Árvore de arquivos (:Nt)", "<F2>", "<F2>"),
    ("inlay", "Dicas de parâmetro no código (:Ih)", "<F3>", "<F3>"),
    ("hints", "Dicas de método (:Dc)", None, "<S-F3>"),
    ("autocomplete", "Autocomplete da linguagem (:Ac)", "<F4>", "<F4>"),
    ("diagnostics", "Avisos e erros (:Dg)", None, "<S-F4>"),
    ("compile", "Compilar (:Cp)", "<F5>", "<F5>"),
    ("run", "Executar (:Rn)", "<F6>", "<F6>"),
    ("build_run", "Compilar e executar (:Br)", "<F7>", "<F7>"),
    ("test", "Testar com input.txt (:Ti)", "<F8>", "<F8>"),
    ("terminal", "Terminal (:Te)", "<F9>", "<F9>"),
    ("autopairs", "Fechar pares e aspas (:Pa)", "<F10>", "<F10>"),
    ("matchparen", "Destaque do par de parênteses (:Mh)", "<S-F10>", "<S-F10>"),
    ("quiet", "Modo silencioso (:Of)", "<S-F11>", "<S-F11>"),
    ("cheatsheet", "Folha de atalhos (:Cs)", "<F12>", "<F12>"),
    ("header", "Mostrar/esconder o header (:Hd)", "<S-F12>", ""),
    ("central", "Central de configurações (:RF)", None, "<S-F12>"),
]

# (chave, nome, extensão, observação)
TEMPLATES = [
    ("cpp", "C++", ".cpp", ""),
    ("c", "C", ".c", ""),
    ("python", "Python", ".py", ""),
    ("java_cp", "Java (programação competitiva)", ".java terminado em _cp", "; __CLASSNAME__ vira o nome do arquivo"),
    ("java_main", "Java (classe comum)", ".java", "; __CLASSNAME__ vira o nome do arquivo"),
]

def template_default(k):
    f = {"cpp": "cpp.cpp", "java_cp": "java_cp.java", "java_main": "java_main.java"}.get(k)
    return open(f"{MOD}/vim/files/templates/{f}").read() if f else ""

def opt(key, kind, default=None, label="", section="", description="", **extra):
    return dict(key=key, kind=kind, default=default, label=label, section=section, description=description, **extra)

def editor(name):
    nvim = name == "nvim"
    themes = icaro + (plug if nvim else [])
    values = ["auto"] + [i for i, _ in themes]
    labels = {"auto": "O último escolhido no editor"} | {i: t for i, t in themes}
    O = []
    E, C, B, T, P, X = "Edição", "Copiar, recortar e colar", "Busca", "Atalhos", "Plugins", "Avançado"
    # Áreas visuais, cada uma com o seu pedaço da tela.
    TM, CR, SL, TB, MG, CU, IN, EX, PO, LY, VX = ("Tema e cores", "Criador de tema", "Barra de status", "Abas e topo",
        "Margem", "Cursor e rolagem", "Indentação", "Explorador", "Janelas e popups", "Layouts", "Extras visuais")
    ed = "Neovim" if nvim else "Vim"
    reopen = f" Vale ao reabrir o {ed}."
    O += [
        opt("colorscheme", "choice", "auto", "Tema", TM,
            "Colorscheme do editor. \"O último escolhido no editor\" deixa a troca com F1/:Th.",
            values=values, labels=labels, preview="../icaro-themes/files/icaro-theme/colors/{value}.vim"),
        opt("transparent", "bool", False, "Fundo transparente", TM,
            "Usa o fundo do terminal no lugar do fundo do tema (combina com a opacidade do kitty)."),
        opt("nerd_font", "bool", True, "Ícones (Nerd Font)", TM, "Ícones na árvore de arquivos, abas e barra de status. Precisa de uma Nerd Font no terminal (o kitty já vem com uma)."),
    ]
    # Criador de tema: por cima do tema escolhido. Vazio = a cor do próprio tema.
    for k, label, d in [
        ("bg", "Fundo do editor", ""), ("fg", "Texto", ""),
        ("statusline", "Fundo da barra de status", "A barra de baixo (" + ("lualine" if nvim else "airline") + " pega as cores a partir daqui)."),
        ("tabline", "Fundo das abas", "A faixa de abas no topo."),
        ("cursorline", "Linha do cursor", "Fundo da linha onde o cursor está."),
        ("linenr", "Números das linhas", ""), ("linenr_current", "Número da linha atual", ""),
        ("comment", "Comentários", ""), ("string", "Textos entre aspas (strings)", ""),
        ("function", "Funções", ""), ("type", "Tipos e classes", ""),
        ("keyword", "Palavras-chave (if, for, return...)", ""), ("operator", "Operadores (+ - = <<...)", ""),
        ("number", "Números e constantes", ""),
        ("visual", "Seleção (modo visual)", ""), ("search", "Resultado da busca", ""),
        ("error", "Erros", ""), ("warn", "Avisos", ""), ("info", "Informações e dicas", ""),
        ("border", "Bordas das janelas", "Linha entre janelas divididas e bordas de popups."),
        ("popup", "Fundo de menus e popups", "Autocomplete, documentação, janelas flutuantes."),
    ]:
        O.append(opt(f"color_{k}", "color", "", label, CR, (d + " " if d else "") + "Vazio = a cor do tema."))
    # Barra de status: formato e cada pedaço (widget).
    O += [
        opt("plugin_lualine" if nvim else "plugin_airline", "bool", True, "Mostrar a barra de status (" + ("lualine" if nvim else "airline") + ")", SL,
            "Desligado, fica a linha simples do " + ed + "." + reopen),
        opt("statusline_style", "choice", "powerline", "Formato", SL, "Os separadores entre as partes da barra." + reopen,
            values=["powerline", "slant", "bubbles", "blocks"],
            labels={"powerline": "Setas (powerline)", "slant": "Inclinado", "bubbles": "Bolhas", "blocks": "Blocos retos"}),
    ]
    if nvim:
        O.append(opt("statusline_global", "bool", True, "Uma barra só, embaixo de tudo", SL,
                     "Desligado: cada janela dividida ganha a própria barra." + reopen))
    widgets = [
        ("mode", "Modo (NORMAL, INSERT, VISUAL)", True, ""),
        ("file", "Nome do arquivo e ícone", not nvim, "No Neovim o caminho já aparece no topo; ligue se esconder o topo."),
        ("branch", "Branch do git", True, ""),
        ("diff", "Alterações do git (+12 ~3 -1)", True, "" if nvim else "Precisa do gitgutter (Descobrir)."),
        ("diagnostics", "Erros e avisos", True, ""),
        ("filetype", "Linguagem (cpp, python, markdown)", True, ""),
        ("encoding", "Codificação (UTF-8) e fim de linha", False, ""),
        ("progress", "Quanto do arquivo já passou (%)", True, ""),
        ("location", "Linha e coluna", True, ""),
        ("macro", "Gravando macro (@q)", True, ""),
        ("project", "Nome da pasta do projeto", False, ""),
        ("clock", "Hora", True, ""),
        ("toggles", "Indicadores da Central (AC, IH, PA)", True, "Mostram se autocomplete, dicas e fecha-pares estão ligados."),
    ]
    if nvim:
        widgets.insert(6, ("lsp", "Servidores de linguagem ativos (LSP)", True, ""))
    else:
        widgets.insert(2, ("theme", "Tema atual ([SIGLA] Nome)", True, ""))
    for k, label, dflt, d in widgets:
        O.append(opt(f"sl_{k}", "bool", dflt, label, SL, d))
    # Topo: header (winbar) e abas.
    O += [opt("header", "bool", True, "Header no topo" if nvim else "Faixa do topo (abas)", TB,
              "Shift+F12 liga e desliga com o editor aberto." if nvim else "A faixa de abas do airline. Shift+F12 liga e desliga com o editor aberto.")]
    if nvim:
        O += [
            opt("winbar_content", "choice", "tema", "O que o header mostra", TB,
                "Símbolos: a trilha (breadcrumbs) da função/classe onde o cursor está, via LSP (nvim-navic)." + reopen,
                values=["tema", "caminho", "simbolos"],
                labels={"tema": "Tema, caminho e crédito", "caminho": "Só o caminho do arquivo", "simbolos": "Caminho + símbolos (breadcrumbs)"}),
            opt("plugin_bufferline", "bool", True, "Abas dos arquivos abertos (bufferline)", TB, reopen.strip()),
            opt("tab_separator", "choice", "slant", "Separador entre as abas", TB, "Sem Nerd Font, vira um traço fino." + reopen,
                values=["slant", "padded_slant", "slope", "thick", "thin"],
                labels={"slant": "Inclinado", "padded_slant": "Inclinado com espaço", "slope": "Rampa", "thick": "Barra grossa", "thin": "Barra fina"}),
            opt("tab_icons", "bool", True, "Ícone de cada arquivo", TB),
            opt("tab_close", "bool", False, "Botão de fechar (×)", TB),
            opt("tab_numbers", "choice", "none", "Números nas abas", TB, "Ordem: 1, 2, 3...; Buffer: o número do buffer (:b 7).",
                values=["none", "ordinal", "buffer_id"], labels={"none": "Sem número", "ordinal": "Ordem", "buffer_id": "Número do buffer"}),
            opt("tab_diagnostics", "bool", True, "Erros e avisos nas abas", TB),
            opt("tab_always", "bool", True, "Mostrar mesmo com um arquivo só", TB),
        ]
    else:
        O += [
            opt("tab_numbers", "choice", "none", "Números nas abas", TB, "Com números, <leader>1..9 pula para a aba.",
                values=["none", "ordinal", "buffer_id"], labels={"none": "Sem número", "ordinal": "Ordem", "buffer_id": "Número do buffer"}),
            opt("tab_close", "bool", False, "Botão de fechar (×)", TB),
        ]
    # Margem (números e sinais).
    O += [
        opt("number", "bool", True, "Numeração das linhas", MG),
        opt("relativenumber", "bool", True, "Numeração relativa", MG, "Mostra a distância até o cursor (bom para 5j, 3dd...)."),
        opt("numbers_by_mode", "bool", False, "Número atual muda de cor com o modo", MG, "Verde no insert, roxo no visual, vermelho no replace."),
        opt("signcolumn", "choice", "yes", "Coluna de sinais", MG, "Espaço à esquerda para erros, git e marcas.",
            values=["yes", "auto", "no", "number"], labels={"yes": "Sempre", "auto": "Quando houver", "no": "Nunca", "number": "Junto da numeração"}),
        opt("foldcolumn", "bool", False, "Coluna de dobras (folds)", MG, "Setinhas para abrir e fechar blocos dobrados."),
    ]
    if nvim:
        O.append(opt("plugin_gitsigns", "bool", True, "Marcas de git na margem (gitsigns)", MG, "Linhas adicionadas, mudadas e apagadas." + reopen))
    # Cursor e rolagem.
    O += [
        opt("cursorline", "bool", True, "Realçar a linha do cursor", CU),
        opt("cursorcolumn", "bool", False, "Realçar a coluna do cursor", CU),
        opt("cursor_shape", "choice", "moderno", "Formato do cursor", CU, "No terminal: bloco, barra vertical ou sublinhado conforme o modo.",
            values=["moderno", "bloco", "barra", "sublinhado"],
            labels={"moderno": "Bloco no normal, barra no insert, sublinhado no replace", "bloco": "Sempre bloco", "barra": "Sempre barra", "sublinhado": "Sempre sublinhado"}),
        opt("cursor_blink", "bool", False, "Cursor piscando", CU),
        opt("scrolloff", "number", 10 if nvim else 5, "Linhas de contexto ao rolar", CU, "Quantas linhas ficam visíveis acima/abaixo do cursor.", min=0, max=30),
        opt("colorcolumn", "choice", "0", "Linha-guia vertical", CU, "Uma coluna marcada para limitar o comprimento das linhas.",
            values=["0", "80", "100", "120"], labels={"0": "Nenhuma", "80": "80", "100": "100", "120": "120"}),
    ]
    if nvim:
        O += [
            opt("plugin_smear", "bool", False, "Rastro do cursor (smear-cursor)", CU, "O cursor deixa um rastro curto ao pular." + reopen, link="https://github.com/sphamba/smear-cursor.nvim"),
            opt("plugin_neoscroll", "bool", False, "Rolagem suave (neoscroll)", CU, "Ctrl+d/u/f/b rolam animados." + reopen, link="https://github.com/karb94/neoscroll.nvim"),
            opt("plugin_scrollbar", "bool", True, "Barra de rolagem com marcas", CU, "Uma faixa fina à direita com a posição e as marcas abaixo." + reopen),
            opt("scrollbar_diagnostics", "bool", True, "Marcas de erros e avisos na barra", CU),
            opt("scrollbar_git", "bool", True, "Marcas do git na barra", CU),
        ]
    # Indentação e escopo.
    O += [
        opt("list", "bool", nvim, "Mostrar tabs e espaços no fim", IN),
        opt("wrap", "bool", False, "Quebrar linhas longas", IN),
        opt("linebreak", "bool", True, "Quebrar entre palavras", IN, "Só vale com a quebra de linhas ligada."),
    ]
    if nvim:
        O.append(opt("plugin_indent_blankline", "bool", True, "Guias de indentação", IN, "Uma linha fina em cada nível." + reopen))
    else:
        O.append(opt("plugin_indentline", "bool", False, "Guias de indentação (indentLine)", IN,
                     "Uma linha fina em cada nível. Baixa na hora, com o Vim aberto.", link="https://github.com/Yggdroot/indentLine"))
    O.append(opt("indent_char", "choice", "│", "Símbolo da guia", IN, values=["│", "┆", "┊", "▏", "¦"],
                 labels={"│": "│ contínua", "┆": "┆ tracejada", "┊": "┊ pontilhada", "▏": "▏ fina à esquerda", "¦": "¦ partida"}))
    if nvim:
        O.append(opt("plugin_indent_scope", "bool", True, "Destacar o bloco atual (mini.indentscope)", IN, "A guia do bloco onde o cursor está fica em destaque." + reopen))
    O.append(opt("plugin_rainbow", "bool", False, "Parênteses coloridos por nível (rainbow)", IN,
                 "( [ { de cada nível com uma cor." + (reopen if nvim else " Baixa na hora, com o Vim aberto."),
                 link="https://github.com/HiPhish/rainbow-delimiters.nvim" if nvim else "https://github.com/luochen1990/rainbow"))
    # Explorador de arquivos.
    O += [
        opt("plugin_neo_tree" if nvim else "plugin_nerdtree", "bool", True, "Árvore de arquivos (" + ("Neo-tree" if nvim else "NERDTree") + ", F2)", EX, reopen.strip()),
        opt("tree_position", "choice", "left", "Onde abre", EX, values=["left", "right", "float"] if nvim else ["left", "right"],
            labels={"left": "À esquerda", "right": "À direita", "float": "Janela flutuante"}),
        opt("tree_width", "number", 32 if nvim else 30, "Largura", EX, "Em colunas.", min=20, max=70),
        opt("tree_hidden", "bool", True, "Mostrar arquivos ocultos (.algo)", EX),
        opt("tree_git", "bool", True, "Mostrar o estado do git", EX),
        opt("tree_open_start", "bool", False, "Abrir junto com o editor", EX, "Fechado por padrão é melhor para contest: F2 abre quando precisar."),
    ]
    # Janelas, popups e mensagens (Neovim).
    if nvim:
        O += [
            opt("float_border", "choice", "rounded", "Borda das janelas flutuantes", PO, "Documentação, diagnósticos, Telescope e afins.",
                values=["rounded", "single", "double", "solid", "shadow", "none"],
                labels={"rounded": "Arredondada", "single": "Simples", "double": "Dupla", "solid": "Sólida", "shadow": "Sombra", "none": "Sem borda"}),
            opt("plugin_noice", "bool", True, "Linha de comando e mensagens flutuantes (noice)", PO, reopen.strip()),
            opt("cmdline_style", "choice", "centro", "Onde aparece o ':'", PO, "Com o noice ligado." + reopen,
                values=["centro", "topo", "embaixo"], labels={"centro": "No centro, como uma busca", "topo": "No topo", "embaixo": "Embaixo (clássico)"}),
            opt("plugin_notify", "bool", True, "Notificações animadas (nvim-notify)", PO, reopen.strip()),
            opt("notify_style", "choice", "compact", "Estilo das notificações", PO,
                values=["compact", "default", "minimal", "simple", "wrapped-compact"],
                labels={"compact": "Compacta", "default": "Com título e ícone", "minimal": "Mínima", "simple": "Simples", "wrapped-compact": "Compacta, quebrando linha"}),
        ]
    # Layouts de janelas.
    O += [
        opt("layout_start", "choice", "nenhum", "Layout ao abrir", LY,
            "IDE: árvore à esquerda e terminal embaixo. Estudo: enunciado à esquerda (enunciado.md/.txt da pasta), código à direita e terminal embaixo. "
            "Zen: só o código, centralizado. Com o editor aberto: :Layout ide | estudo | zen | normal.",
            values=["nenhum", "ide", "estudo", "zen"], labels={"nenhum": "Só o código", "ide": "IDE", "estudo": "Estudo", "zen": "Zen"}),
        opt("layout_terminal", "number", 10, "Altura do terminal (linhas)", LY, min=4, max=30),
        opt("zen_width", "number", 100, "Largura do texto no Zen", LY, "Em colunas.", min=60, max=160),
    ]
    if nvim:
        O += [
            opt("plugin_illuminate", "bool", True, "Destacar outras ocorrências da palavra", VX, reopen.strip()),
            opt("plugin_cursorword", "bool", True, "Sublinhar a palavra sob o cursor", VX, reopen.strip()),
            opt("plugin_todo_comments", "bool", True, "Destacar TODO / FIXME / NOTE", VX, reopen.strip()),
        ]
    O += [
        opt("leader", "choice", "space" if nvim else "backslash", "Tecla líder (<leader>)", E,
            "A tecla que começa os atalhos <leader>... Trocar muda todos esses atalhos.",
            values=["space", "comma", "backslash"], labels={"space": "Espaço", "comma": "Vírgula", "backslash": "Barra invertida"}),
        opt("tabsize", "number", 4, "Tamanho da indentação", E, "Colunas por nível (tabstop, shiftwidth e softtabstop).", min=1, max=8),
        opt("expandtab", "bool", True, "Indentar com espaços", E, "Desligado, usa o caractere TAB."),
        opt("autopairs", "bool", True, "Fechar parênteses e aspas sozinho", E),
        opt("mouse", "choice", "a", "Mouse", E, values=["a", "nv", "off"],
            labels={"a": "Em todos os modos", "nv": "Só normal e visual", "off": "Desligado"}),
        opt("undofile", "bool", True, "Desfazer mesmo depois de fechar", E, "Guarda o histórico de undo em disco."),
        opt("swapfile", "bool", False, "Arquivo de recuperação (swap)", E),
        opt("confirm", "bool", True, "Perguntar antes de perder alterações", E, "Ao sair com :q de um arquivo não salvo."),
        opt("splitright", "bool", True, "Divisões verticais abrem à direita", E),
        opt("splitbelow", "bool", True, "Divisões horizontais abrem embaixo", E),
    ]
    O += [
        opt("clipboard", "choice", "system", "Área de transferência", C,
            "Integrada: y, d e p usam a área de transferência do sistema (Ctrl+V cola fora do editor). Separada: só \"+y copia para o sistema.",
            values=["system", "separate"], labels={"system": "Integrada ao sistema", "separate": "Separada"}),
        opt("delete_mode", "choice", "copy", "O que acontece ao apagar (dd, x, c...)", C,
            "\"Apagar não copia\": d, c, x e s jogam o texto fora sem mexer no que você copiou; para recortar, use <leader>d. "
            "\"Só x e c\": d continua recortando, x/c/s não copiam.",
            values=["copy", "blackhole", "x_only"],
            labels={"copy": "Apagar também copia (padrão do Vim)", "blackhole": "Apagar não copia", "x_only": "Só x e c não copiam"}),
        opt("paste_keeps", "bool", True, "Colar por cima não perde o que foi copiado", C,
            "No modo visual, p substitui a seleção sem trocar o conteúdo copiado."),
    ]
    if nvim:
        O.append(opt("yank_highlight", "bool", True, "Piscar o texto copiado", C))
    O += [
        opt("ignorecase", "bool", True, "Ignorar maiúsculas na busca", B),
        opt("smartcase", "bool", True, "...a não ser que a busca tenha maiúscula", B),
        opt("hlsearch", "bool", True, "Destacar os resultados", B),
        opt("incsearch", "bool", True, "Buscar enquanto digita", B),
    ]
    O += [
        opt("timeoutlen", "number", 400 if nvim else 700, "Tempo para completar um atalho (ms)", T,
            "Quanto o editor espera pela próxima tecla de um atalho com várias teclas.", min=100, max=2000),
        opt("keymaps", "keymaps", None, "Meus atalhos", T,
            "Valem por cima dos atalhos do Ícaro. Para desativar um atalho existente, use <Nop> como ação."),
    ]
    # Estilo (perfil): até onde a configuração vai. Os presets abaixo escolhem um.
    O.insert(0, opt("perfil", "choice", "completo", "Nível de recursos", "Estilo",
        "Até onde a configuração vai: do editor de fábrica ao completo. Os estilos prontos (no topo) escolhem isto por você. Vale ao reabrir o editor.",
        values=["bruto", "dalton", "competicao", "competicao_ac", "completo"],
        labels={"bruto": "Bruto (de fábrica)", "dalton": "Dalton (sintaxe)", "competicao": "Competição",
                "competicao_ac": "Competição + AC", "completo": "Full (tudo)"}))
    # Teclas de função: cada ação do Ícaro com a tecla que a dispara (F1, Shift+F1...).
    FK = "Teclas de função"
    first = True
    for k, label, dv, dn in FKEYS:
        d = dn if nvim else dv
        if d is None:
            continue
        desc = f"Padrão: {d or 'nenhuma'}."
        if first:
            desc += " Vale qualquer tecla do Vim: <F5>, <S-F5> (Shift+F5), <C-t>, <leader>t. Vazio = sem tecla. A folha de atalhos mostra as teclas atuais."
            first = False
        O.append(opt(f"key_{k}", "string", d, label, FK, desc))
    # Central: o que a Central / as teclas ligam e desligam, e com que valor o editor abre.
    CE = "Central"
    O += [
        opt("autocomplete_cpp", "bool", True, "Autocomplete em C++", CE, "O mesmo que a tecla de autocomplete (F4) num arquivo C++."),
        opt("autocomplete_java", "bool", True, "Autocomplete em Java", CE),
        opt("autocomplete_python", "bool", True, "Autocomplete em Python", CE),
    ]
    if nvim:
        O.append(opt("autocomplete_outros", "bool", True, "Autocomplete nas outras linguagens", CE))
    O += [
        opt("inlay", "bool", True, "Dicas de parâmetro no código (inlay hints)", CE, "Texto fantasma tipo nome: valor ao chamar funções."),
        opt("matchparen", "bool", True, "Destacar o par de parênteses", CE),
    ]
    if nvim:
        O += [
            opt("hints", "bool", False, "Dicas de método (assinatura e documentação)", CE, "Popups com a assinatura do método e a documentação ao lado das sugestões."),
            opt("diagnostics", "bool", True, "Avisos e erros no código", CE, "Texto, sublinhado e sinais de erro/aviso do LSP."),
            opt("lsp_progress", "bool", False, "Mensagens de progresso do LSP", CE, "Ex.: \"Validate documents jdtls\" no canto."),
            opt("spell", "bool", False, "Correção ortográfica", CE),
            opt("showmode", "bool", False, "Mostrar o modo na linha de comando", CE, "A barra de status já mostra o modo."),
            opt("smartindent", "bool", True, "Indentação inteligente", CE),
            opt("autoindent", "bool", True, "Manter a indentação da linha anterior", CE),
            opt("backup", "bool", False, "Criar backups automáticos", CE),
            opt("writebackup", "bool", True, "Backup antes de sobrescrever", CE),
        ]
    # Templates: texto de todo arquivo novo de cada linguagem.
    TP = "Templates"
    tdesc = "Texto de todo arquivo {ext} novo. __CURSOR__ marca onde o cursor começa{extra}. Vazio = arquivo em branco."
    for k, label, ext, extra in TEMPLATES:
        O.append(opt(f"template_{k}", "lines", template_default(k), label, TP, tdesc.format(ext=ext, extra=extra)))
    if nvim:
        plugins = [
            ("telescope", "Busca de arquivos e texto (Telescope)"), ("which_key", "Ajuda de atalhos ao digitar (which-key)"),
            ("dashboard", "Tela inicial (dashboard)"), ("trouble", "Lista de erros (trouble)"),
        ]
        desc = "Desligar não apaga o plugin; ele só deixa de carregar (reabra o Neovim)."
    else:
        plugins = [("fugitive", "Comandos de git (fugitive)"), ("coc", "Autocomplete e LSP (coc.nvim)")]
        desc = "Desligar não apaga o plugin; ele só deixa de carregar (reabra o Vim)."
    for k, label in plugins:
        O.append(opt(f"plugin_{k}", "bool", True, label, P, desc))
    # Descobrir: extras que começam desligados; ligar baixa o plugin.
    D = "Descobrir"
    if nvim:
        found = [
            ("flash", "Pular para qualquer lugar (flash)", "<leader>j + duas letras leva o cursor a qualquer ponto visível da tela.", "https://github.com/folke/flash.nvim"),
            ("surround", "Trocar o que está em volta (surround)", "cs\"' troca aspas por apóstrofos, ds( tira parênteses, ysiw] cerca a palavra.", "https://github.com/kylechui/nvim-surround"),
            ("oil", "Editar pastas como texto (oil)", "\"-\" abre a pasta do arquivo: renomeie, mova e apague editando as linhas e salve com :w.", "https://github.com/stevearc/oil.nvim"),
            ("toggleterm", "Terminal flutuante (toggleterm)", "Ctrl+\\ abre e fecha um terminal por cima do código.", "https://github.com/akinsho/toggleterm.nvim"),
            ("zen_mode", "Modo foco (zen-mode)", "<leader>z centraliza o texto e esconde números, barras e abas.", "https://github.com/folke/zen-mode.nvim"),
            ("tmux_navigator", "Navegar junto com o tmux", "Ctrl+h/j/k/l anda entre janelas do Neovim e painéis do tmux. Ligue também no Descobrir do tmux.", "https://github.com/christoomey/vim-tmux-navigator"),
            ("lazygit", "lazygit dentro do editor", "<leader>gg abre o lazygit numa janela flutuante. Precisa do módulo lazygit.", "https://github.com/kdheepak/lazygit.nvim"),
            ("persistence", "Lembrar os arquivos abertos (sessões)", "<leader>ps reabre os arquivos que estavam abertos nesta pasta; <leader>pl, a última sessão.", "https://github.com/folke/persistence.nvim"),
            ("render_markdown", "Markdown desenhado no editor", "Títulos, listas, tabelas e caixas de código aparecem formatados nos arquivos .md.", "https://github.com/MeanderingProgrammer/render-markdown.nvim"),
            ("colorizer", "Mostrar cores no código", "Pinta #rrggbb, rgb() e hsl() com a própria cor (CSS, configs de tema...).", "https://github.com/catgoose/nvim-colorizer.lua"),
        ]
        tail = " Baixa ao reabrir o Neovim."
    else:
        found = [
            ("surround", "Trocar o que está em volta (surround)", "cs\"' troca aspas por apóstrofos, ds( tira parênteses, ysiw] cerca a palavra.", "https://github.com/tpope/vim-surround"),
            ("commentary", "Comentar com gcc (commentary)", "gcc comenta a linha; gc no modo visual comenta a seleção, em qualquer linguagem.", "https://github.com/tpope/vim-commentary"),
            ("fzf", "Buscar arquivos e texto (fzf.vim)", "<leader>ff arquivos, <leader>fg texto (ripgrep), <leader>fb buffers. Precisa dos módulos fzf e ripgrep.", "https://github.com/junegunn/fzf.vim"),
            ("gitgutter", "Marcas de git na margem (gitgutter)", "Mostra linhas adicionadas, mudadas e apagadas ao lado da numeração.", "https://github.com/airblade/vim-gitgutter"),
            ("tmux_navigator", "Navegar junto com o tmux", "Ctrl+h/j/k/l anda entre janelas do Vim e painéis do tmux. Ligue também no Descobrir do tmux.", "https://github.com/christoomey/vim-tmux-navigator"),
            ("startify", "Tela inicial com arquivos recentes (startify)", "Abrir o Vim sem arquivo mostra os recentes e as sessões salvas.", "https://github.com/mhinz/vim-startify"),
            ("goyo", "Modo foco (goyo)", "<leader>z centraliza o texto e esconde o resto da interface.", "https://github.com/junegunn/goyo.vim"),
        ]
        tail = " Baixa na hora, com o Vim aberto."
    for k, label, d, link in found:
        O.append(opt(f"plugin_{k}", "bool", False, label, D, d + tail, link=link))
    O.append(opt("extra", "lines", "", "Configuração extra", X,
                 ("Código Lua" if nvim else "Vimscript") + " executado por último, a cada vez que as opções são aplicadas. Para o que não tem botão aqui."))
    return O

def toml_value(v):
    if isinstance(v, bool):
        return "true" if v else "false"
    if isinstance(v, int):
        return str(v)
    return q(v)

def presets(name):
    """Estilos prontos do Vim/Neovim em três eixos que se combinam: recursos (quanto o
    editor faz), barras (como ficam as barras de cima e de baixo) e aparência (cores e
    margens). Aplicar um estilo só zera as opções do próprio grupo."""
    nvim = name == "nvim"
    ed = "Neovim" if nvim else "Vim"
    ac = {"autocomplete_cpp": "true", "autocomplete_java": "true", "autocomplete_python": "true"}
    no_ac = {k: "false" for k in ac}
    if nvim:
        ac["autocomplete_outros"] = "true"
        no_ac["autocomplete_outros"] = "false"
    quiet_lsp = {"hints": "false", "lsp_progress": "false"} if nvim else {}
    full = {"perfil": "completo", "inlay": "true", "autopairs": "true", "matchparen": "true", **ac,
            **({"diagnostics": "true", "hints": "false", "lsp_progress": "false"} if nvim else {})}
    R = [
        dict(id="bruto", name="Bruto", tag="de fábrica", icon="cube",
             description=f"O {ed} sem nada: sem tema, sem destaque de sintaxe, sem atalhos nem plugins. Para treinar do jeito que vem na máquina da prova.",
             includes=[f"{ed} puro, como vem instalado", "Nenhum plugin, abre na hora", "Suas configurações continuam guardadas para voltar"],
             options={"perfil": "bruto"}),
        dict(id="dalton", name="Dalton", tag="só destaque de sintaxe", icon="drop",
             description="Cores no código e nada mais: tema, destaque de sintaxe, número das linhas e as opções básicas do app.",
             includes=["Destaque de sintaxe e tema"] + (["Treesitter (sintaxe mais precisa)"] if nvim else []) + ["Número das linhas, busca e indentação do app", "Sem atalhos de compilar, sem autocomplete"],
             options={"perfil": "dalton"}),
        dict(id="competicao", name="Competição", tag="maratona e contest", icon="trophy",
             description="O kit de maratona: template pronto ao criar o arquivo e F5–F8 para compilar, executar e testar com o input.txt. Sem autocomplete, como na prova.",
             includes=["Template ao criar .cpp, .java e .py", "F5 compila · F6 executa · F7 compila e executa · F8 testa com input.txt",
                       "Fecha-pares e folha de atalhos (F12)", "Sem autocomplete, sem árvore de arquivos"],
             options={"perfil": "competicao", "autopairs": "true", "inlay": "false", "matchparen": "true"}),
        dict(id="competicao-ac", name="Competição + AC", tag="contest com autocomplete", icon="bolt",
             description="O kit de maratona com autocomplete: sugestões enquanto digita em C++, Java e Python, sem o resto da interface.",
             includes=["Tudo da Competição", "Autocomplete em C++, Java e Python" + (" (LSP)" if nvim else " (coc)"),
                       "Sem dicas inline, sem árvore de arquivos"],
             options={"perfil": "competicao_ac", "autopairs": "true", "inlay": "false", "matchparen": "true", **ac, **quiet_lsp}),
        dict(id="leve", name="Leve", tag="PC fraco", icon="feather",
             description=("Tudo que ajuda a programar, sem os enfeites que pesam: sem notificações animadas, barra de rolagem, destaque de palavra nem tela inicial." if nvim
                          else "O Vim completo sem o coc (que roda em Node): abre e responde rápido em PC fraco."),
             includes=(["LSP, autocomplete, árvore e barras", "Sem noice, notify, scrollbar, which-key e dashboard", "Sem dicas inline"] if nvim
                       else ["Airline, NERDTree, templates e atalhos", "Sem coc: sem autocomplete nem Node", "Sem fugitive"]),
             options={**full, "inlay": "false", **({"plugin_noice": "false", "plugin_notify": "false", "plugin_scrollbar": "false", "plugin_illuminate": "false",
                       "plugin_cursorword": "false", "plugin_dashboard": "false", "plugin_which_key": "false", "plugin_indent_scope": "false"} if nvim
                       else {"plugin_coc": "false", "plugin_fugitive": "false", **no_ac})}),
        dict(id="projeto", name="Projeto", tag="git e muitos arquivos", icon="git",
             description="Para projeto grande com git: tudo do Full e os extras de navegar entre arquivos e ver o que mudou.",
             includes=(["Tudo do Full", "lazygit, trouble, TODOs e sessões salvas", "Terminal embutido, flash e surround"] if nvim
                       else ["Tudo do Full", "fzf (busca de arquivos) e gitgutter (o que mudou)", "Startify, surround, commentary e tmux-navigator"]),
             options={**full, **({"plugin_lazygit": "true", "plugin_trouble": "true", "plugin_todo_comments": "true", "plugin_persistence": "true",
                                  "plugin_toggleterm": "true", "plugin_flash": "true", "plugin_surround": "true"} if nvim
                                 else {"plugin_fzf": "true", "plugin_gitgutter": "true", "plugin_startify": "true", "plugin_surround": "true",
                                       "plugin_commentary": "true", "plugin_tmux_navigator": "true"})}),
        dict(id="escrita", name="Escrita", tag="texto e markdown", icon="pen",
             description="Para escrever README, relatório e anotação: quebra de linha suave" + (", corretor ortográfico, markdown renderizado" if nvim else "") + " e modo foco, sem autocomplete de código.",
             includes=["Quebra as linhas longas na tela"] + (["Corretor ortográfico e markdown renderizado", "Modo zen (foco)"] if nvim else ["Goyo (modo foco)"]) + ["Sem autocomplete nem dicas"],
             options={**full, **no_ac, "inlay": "false", "wrap": "true", "linebreak": "true",
                      **({"spell": "true", "plugin_render_markdown": "true", "plugin_zen_mode": "true", "diagnostics": "false"} if nvim else {"plugin_goyo": "true"})}),
        dict(id="full", name="Full", tag="tudo", icon="star",
             description=f"O {ed} completo do Ícaro: todos os plugins, autocomplete, dicas, árvore de arquivos e barras.",
             includes=(["lazy.nvim com todos os plugins, LSP e autocomplete (blink)", "neo-tree, telescope, lualine, bufferline, gitsigns...", "Dicas inline e avisos do LSP"] if nvim
                       else ["coc com autocomplete, airline, NERDTree, fugitive", "Dicas inline", "Extras do Descobrir que você ligar"]),
             options=full),
    ]
    if not nvim:
        R.append(dict(id="old-school", name="Old School", tag="o Vim antes do Neovim", icon="cassette",
             description="O Vim do Ícaro como era antes de existir o Neovim e o app, instalado pelo install.sh original da época. Escolha a data na linha do tempo do Vim clássico.",
             includes=["v2.0 de 07/10/2026 (o último antes do Neovim)", "Ou qualquer versão desde 09/09/2026", "Substitui o Vim moderno enquanto estiver ativo (com o visual da época)"],
             module="vim-classico", options={}))
    for p in R:
        p["group"] = "recursos"

    bar = "plugin_lualine" if nvim else "plugin_airline"
    # Barra essencial: modo, arquivo, macro e posição; o resto desligado.
    lean = {"sl_file": "true", "sl_branch": "false", "sl_diff": "false", "sl_diagnostics": "false", "sl_filetype": "false",
            "sl_progress": "false", "sl_clock": "false", "sl_toggles": "false", **({"sl_lsp": "false"} if nvim else {"sl_theme": "false"})}
    tabs = {"plugin_bufferline": "false"} if nvim else {}
    B = [
        dict(id="classico", name="Clássico", tag="setas powerline", icon="bars",
             description="Abas e caminho do arquivo em cima; embaixo a barra completa com setas: modo, git, avisos, autocomplete, posição e hora.",
             includes=["Header no topo" + (" e abas dos arquivos" if nvim else " (abas do airline)"), "Barra completa embaixo", "Separadores em seta"],
             options={}),
        dict(id="inclinado", name="Inclinado", tag="cortes diagonais", icon="slant",
             description="O mesmo layout do Clássico com as partes da barra cortadas na diagonal.",
             includes=["Separadores inclinados", "Barra completa", "Header no topo"],
             options={"statusline_style": "slant"}),
        dict(id="bolhas", name="Bolhas", tag="cantos redondos", icon="bubbles",
             description="Partes da barra em pílulas arredondadas, com o conteúdo essencial: fica leve sem perder o modo e a posição.",
             includes=["Separadores redondos", "Barra essencial: modo, arquivo e posição", "Header no topo"],
             options={"statusline_style": "bubbles", **lean}),
        dict(id="blocos", name="Blocos", tag="retos, sem setas", icon="blocks",
             description="Blocos retos lado a lado, sem setas nem glifos especiais: funciona em qualquer fonte e terminal.",
             includes=["Sem separadores especiais", "Barra completa", "Header no topo"],
             options={"statusline_style": "blocks"}),
        dict(id="enxuto", name="Enxuto", tag="só embaixo", icon="minus",
             description="Nada em cima; embaixo uma barra fina com modo, arquivo e posição. Mais linhas de código na tela.",
             includes=["Sem header" + (" nem abas" if nvim else ""), "Barra essencial embaixo", "Separadores em seta"],
             options={**lean, "header": "false", **tabs}),
    ]
    if nvim:
        B.append(dict(id="por-janela", name="Por janela", tag="splits com barra própria", icon="split",
             description="Cada janela dividida ganha a própria barra, para saber de longe qual arquivo está em cada lado.",
             includes=["Uma barra por janela", "Separadores redondos", "Header e abas no topo"],
             options={"statusline_global": "false", "statusline_style": "bubbles"}))
    B.append(dict(id="sem-barras", name="Sem barras", tag="tela inteira", icon="eyeoff",
             description="Nenhuma barra: nem header, nem abas, nem barra de status. Só o código (o modo aparece na linha de comando).",
             includes=["Sem header" + (" e sem abas" if nvim else ""), "Sem barra de status", "Volta com um clique"],
             options={bar: "false", "header": "false", **tabs}))
    for p in B:
        p["group"] = "barras"

    guides = {"plugin_indent_blankline": "false"} if nvim else {}
    A = [
        dict(id="padrao", name="Padrão", tag="como vem no app", icon="sparkle",
             description="O visual de sempre: o tema que você escolheu no editor (F1/:Th), números relativos, linha do cursor e ícones.",
             includes=["Tema: o último escolhido no editor", "Números relativos e linha do cursor", "Ícones (Nerd Font)"],
             options={}),
        dict(id="assinatura", name="O do LOL", tag="o tema do Ícaro", icon="heart",
             description="O tema próprio, em vinho e creme, com tudo do visual padrão.",
             includes=["Tema O do LOL", "Linha do cursor e ícones", "Combina com o kitty no mesmo tema"],
             options={"colorscheme": "o_do_lol"}),
        dict(id="iogurte", name="Iogurte", tag="um dos mais usados", icon="cup",
             description="Lilás, verde-menta e azul sobre um azul bem escuro: macio de olhar e com bom contraste.",
             includes=["Tema Iogurte", "Linha do cursor e ícones", "Números relativos"],
             options={"colorscheme": "sassa"}),
        dict(id="meia-noite", name="Meia-noite", tag="azul-marinho", icon="moon",
             description="Azul-marinho profundo com rosa e azul, contraste baixo para horas de código à noite.",
             includes=["Tema Paz (azul-marinho)", "Coluna marcada em 100", "Sem caracteres invisíveis"],
             options={"colorscheme": "sofia", "colorcolumn": "100", "list": "false"}),
    ]
    if nvim:
        A.append(dict(id="toquio", name="Tóquio", tag="tokyonight", icon="city",
             description="O tokyonight noturno: azul e roxo neon, o tema de plugin mais popular do Neovim.",
             includes=["Tema tokyonight-night", "Linha do cursor e ícones", "Combina com a barra Bolhas"],
             options={"colorscheme": "tokyonight-night"}))
    A += [
        dict(id="neon", name="Neon", tag="cyberpunk", icon="zap",
             description="Preto com magenta, verde-limão e azul elétrico. Para quando o código tem que brilhar.",
             includes=["Tema neocybervim", "Coluna marcada em 80", "Linha do cursor"],
             options={"colorscheme": "neocybervim", "colorcolumn": "80"}),
        dict(id="matrix", name="Matrix", tag="verde no preto", icon="terminal",
             description="Fósforo verde no preto, como um terminal dos anos 80.",
             includes=["Tema Do Mal (verde sobre preto)", "Sem linha do cursor", "Sem ícones, só texto"],
             options={"colorscheme": "do_mal", "cursorline": "false", "nerd_font": "false"}),
        dict(id="retro", name="Retrô", tag="gruvbox, sem ícones", icon="tv",
             description="Cores quentes de gruvbox, régua em 80 colunas e espaços e tabs à mostra, sem depender de Nerd Font.",
             includes=["Tema Ever Dream This Man (gruvbox)", "Régua em 80 e caracteres invisíveis", "Funciona em qualquer fonte"],
             options={"colorscheme": "ever_dream_this_man", "colorcolumn": "80", "list": "true", "nerd_font": "false"}),
        dict(id="papel", name="Papel", tag="claro e quente", icon="sun",
             description="Fundo creme de papel, bom de dia e com o sol batendo na tela.",
             includes=["Tema GVSL (creme e marrom)", "Linha do cursor", "Sem caracteres invisíveis"],
             options={"colorscheme": "gvsl", "list": "false"}),
        dict(id="apresentacao", name="Apresentação", tag="projetor e call", icon="screen",
             description="Claro e com contraste alto para mostrar código num projetor ou numa call: números absolutos (fácil falar \"linha 12\") e nada piscando na margem.",
             includes=["Tema Belchior (claro, azul forte)", "Números absolutos", "Sem coluna de sinais nem caracteres invisíveis"],
             options={"colorscheme": "belchior", "relativenumber": "false", "signcolumn": "no", "list": "false"}),
        dict(id="vidro", name="Vidro", tag="fundo transparente", icon="glass",
             description="Usa o fundo do terminal: com a opacidade e o desfoque do kitty, o código flutua sobre o papel de parede.",
             includes=["Fundo transparente (o do terminal)", "Tema Cookie (lilás e verde)", "Combina com kitty translúcido"],
             options={"colorscheme": "cookie", "transparent": "true"}),
        dict(id="zen", name="Zen", tag="foco total", icon="leaf",
             description="Só o texto: sem números, sem margem e sem linha do cursor. Combine com a barra Sem barras para tela inteira.",
             includes=["Sem números nem coluna de sinais", "Sem linha do cursor" + (" e guias de indentação" if nvim else ""), "Tema Dijkstra (azul acinzentado calmo)"],
             options={"colorscheme": "dijkstra", "number": "false", "relativenumber": "false", "signcolumn": "no", "cursorline": "false", "list": "false", **guides}),
    ]
    for p in A:
        p["group"] = "aparencia"
    return R + B + A

def presets_toml(name):
    out = ["", "# ---------------------------------------------------------------- estilos",
           "# Gerados por scripts/gen-editor-options.py: um clique no app troca estas opções.",
           "# Três grupos que se combinam: recursos (quanto faz), barras e aparência (como fica)."]
    for p in presets(name):
        out.append("\n[[preset]]")
        for k in ("id", "name", "group", "icon", "tag", "description"):
            out.append(f"{k} = {q(p[k])}")
        if p.get("module"):
            out.append(f"module = {q(p['module'])}")
        out.append("includes = [" + ", ".join(q(i) for i in p["includes"]) + "]")
        if p["options"]:
            out.append("[preset.options]")
            for k, v in p["options"].items():
                out.append(f"{k} = {q(v)}")
    return "\n".join(out) + "\n"

def options_toml(O):
    out = ["", "# ---------------------------------------------------------------- opções",
           "# Geradas por scripts/gen-editor-options.py; o app mostra na ordem abaixo,",
           "# agrupadas por seção. Vão para files/hiraku.json, que o editor lê e reaplica ao vivo."]
    for o in O:
        out.append(f"\n[options.{o['key']}]")
        out.append(f"type = {q(o['kind'])}")
        if o["default"] is not None:
            out.append(f"default = {toml_value(o['default'])}")
        for k in ("min", "max"):
            if k in o:
                out.append(f"{k} = {o[k]}")
        if "values" in o:
            out.append("values = [" + ", ".join(q(v) for v in o["values"]) + "]")
        out.append(f"label = {q(o['label'])}")
        out.append(f"section = {q(o['section'])}")
        if o["description"]:
            out.append(f"description = {q(o['description'])}")
        if "preview" in o:
            out.append(f"preview = {q(o['preview'])}")
        if "link" in o:
            out.append(f"link = {q(o['link'])}")
        if "labels" in o:
            out.append(f"[options.{o['key']}.labels]")
            for k, v in o["labels"].items():
                out.append(f"{q(k)} = {q(v)}")
    return "\n".join(out) + "\n"

def json_template(O, editor_name):
    lines = ["{", f'  "_aviso": "Gerado pelo Hiraku Setup Manager. Mude pelo app ou com: hiraku set {editor_name} chave=valor",']
    for i, o in enumerate(O):
        raw = o["kind"] in ("bool", "number", "keymaps")
        val = "{{ %s }}" % o["key"] if raw else "{{ %s | json }}" % o["key"]
        comma = "," if i < len(O) - 1 else ""
        lines.append(f'  "{o["key"]}": {val}{comma}')
    lines.append("}")
    return "\n".join(lines) + "\n"

MARK = "\n# ---------------------------------------------------------------- opções"
for name in ("vim", "nvim"):
    O = editor(name)
    p = f"{MOD}/{name}/module.toml"
    s = open(p).read()
    s = s.split(MARK)[0].rstrip("\n") + "\n"
    open(p, "w").write(s + options_toml(O) + presets_toml(name))
    open(f"{MOD}/{name}/files/hiraku.json", "w").write(json_template(O, name))
    print(name, len(O), "opções")
