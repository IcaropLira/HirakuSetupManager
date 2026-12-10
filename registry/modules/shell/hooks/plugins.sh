#!/bin/sh
# Baixa (git clone) os plugins do zsh ligados na aba Descobrir do shell.
# Desligar não apaga: o shellrc.sh só deixa de carregar.
set -u
DIR="$HIRAKU_HOME/.config/dotfiles-shell/plugins"
want() { [ "$1" = "true" ]; }
get() {
    name="$1"; url="$2"
    if [ -d "$DIR/$name/.git" ]; then
        return 0
    fi
    mkdir -p "$DIR"
    rm -rf "$DIR/$name"
    if git clone --depth 1 --quiet "$url" "$DIR/$name"; then
        echo "shell: $name baixado"
    else
        echo "shell: não consegui baixar $name (internet?)" >&2
        return 1
    fi
}
st=0
if want "${HIRAKU_OPT_PLUGIN_AUTOSUGGEST:-false}"; then
    get zsh-autosuggestions https://github.com/zsh-users/zsh-autosuggestions || st=1
fi
if want "${HIRAKU_OPT_PLUGIN_SYNTAX:-false}"; then
    get zsh-syntax-highlighting https://github.com/zsh-users/zsh-syntax-highlighting || st=1
fi
if want "${HIRAKU_OPT_PLUGIN_HISTORY_SEARCH:-false}"; then
    get zsh-history-substring-search https://github.com/zsh-users/zsh-history-substring-search || st=1
fi
exit $st
