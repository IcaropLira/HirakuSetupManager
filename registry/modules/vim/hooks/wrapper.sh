#!/bin/sh
# Cria ~/.local/bin/vim: um wrapper que guarda o estado do TTY e, depois do Vim,
# restaura as cores do terminal e limpa a tela (evita o "retângulo preto").
# Guarda sempre o Vim REAL, nunca o próprio wrapper (senão a 2ª execução recursa).
set -u
BIN="$HIRAKU_BIN_DIR"
WRAPPER="$BIN/vim"
STATE="$HIRAKU_HOME/.local/share/icaro-vim/real-vim"
mkdir -p "$BIN" "$(dirname "$STATE")"

# É o Vim de verdade? (não o wrapper, não o Neovim: no Debian/Ubuntu o /usr/bin/vim pode
# ser um link do update-alternatives para o nvim; um vim que abre o Neovim faz as opções
# do Vim nunca valerem e as do Neovim aparecerem nos dois comandos)
is_vim() {
    [ -x "$1" ] && [ "$1" != "$WRAPPER" ] || return 1
    first="$("$1" --version 2>/dev/null </dev/null | head -n 1)"
    case "$first" in
        "VIM - Vi IMproved"*) return 0 ;;
        *) return 1 ;;
    esac
}

real=""
if [ -f "$STATE" ]; then
    c="$(cat "$STATE" 2>/dev/null)"
    if is_vim "$c"; then real="$c"; fi
fi
if [ -z "$real" ]; then
    # os binários reais primeiro (vim.basic/vim.nox/vim.gtk3 não passam pelo alternatives)
    for c in /usr/bin/vim.basic /usr/bin/vim.nox /usr/bin/vim.gtk3 /usr/bin/vim.gtk /usr/bin/vim /usr/local/bin/vim /opt/homebrew/bin/vim; do
        if is_vim "$c"; then real="$c"; break; fi
    done
fi
if [ -z "$real" ]; then
    OLDIFS="$IFS"; IFS=:
    for d in $PATH; do
        c="$d/vim"
        if is_vim "$c"; then real="$c"; break; fi
    done
    IFS="$OLDIFS"
fi
if [ -z "$real" ]; then
    # sem Vim de verdade: um wrapper apontando para o nvim seria pior que nenhum
    if [ -f "$WRAPPER" ] && grep -q ICARO_VIM_WRAPPER "$WRAPPER" 2>/dev/null; then rm -f "$WRAPPER"; fi
    echo "Vim não encontrado (só o Neovim): instale o vim (Fedora: vim-enhanced; Ubuntu: vim) e rode o sync de novo"; exit 0
fi
printf '%s\n' "$real" > "$STATE"

{
    printf '#!/bin/sh\n# ICARO_VIM_WRAPPER\nREAL_VIM="%s"\n' "$real"
    cat <<'EOF'
TTY_STATE=""
if [ -t 0 ]; then
    TTY_STATE="$(stty -g 2>/dev/null || true)"
fi
"$REAL_VIM" "$@"
status=$?
if [ -n "$TTY_STATE" ]; then
    stty "$TTY_STATE" 2>/dev/null || true
fi
printf '\033]110\a\033]111\a\033[0m\033[?25h\033[2J\033[H' 2>/dev/null || true
exit $status
EOF
} > "$WRAPPER"
chmod +x "$WRAPPER"
echo "wrapper instalado: $WRAPPER (vim real: $real)"
