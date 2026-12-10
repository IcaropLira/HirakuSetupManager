#!/usr/bin/env bash
# shellrc.sh — aliases e inicialização de starship / eza / bat / zoxide / fzf / atuin / direnv
# Sourceado a partir do .bashrc / .zshrc pelo install.sh. Funciona em bash e zsh.
# Gerado pelo hiraku: as opções vêm de Personalizar › Shell (hiraku set shell alias_cd=false).

# ---------- detectar o shell atual ----------
if [ -n "${ZSH_VERSION:-}" ]; then
    _dotfiles_shell="zsh"
elif [ -n "${BASH_VERSION:-}" ]; then
    _dotfiles_shell="bash"
else
    _dotfiles_shell=""
fi

# ---------- eza (substituto do ls) ----------
if [ "{{ alias_ls }}" = true ] && command -v eza >/dev/null 2>&1; then
    alias ls='eza --icons --group-directories-first'
    alias ll='eza --icons --group-directories-first -l'
    alias la='eza --icons --group-directories-first -la'
    alias lt='eza --icons --group-directories-first --tree --level=2'
fi

# ---------- bat (substituto do cat) ----------
if [ "{{ alias_cat }}" != true ]; then
    :
elif command -v bat >/dev/null 2>&1; then
    alias cat='bat --paging=never'
elif command -v batcat >/dev/null 2>&1; then
    # No Debian/Ubuntu o binário se chama 'batcat'
    alias cat='batcat --paging=never'
    alias bat='batcat'
fi

# catcode: o 'cat' original, cru — só o texto do arquivo, sem números de linha,
# bordas nem cores (ideal pra copiar e colar). Como 'cat' vira 'bat' logo acima,
# aqui chamamos o cat de verdade com 'command', que ignora o alias.
# Uso: catcode arquivo [outros arquivos...]   (também lê de pipe: ... | catcode)
catcode() {
    command cat "$@"
}

# ---------- zoxide (cd mais esperto) ----------
if command -v zoxide >/dev/null 2>&1 && [ -n "$_dotfiles_shell" ]; then
    eval "$(zoxide init "$_dotfiles_shell")"
    [ "{{ alias_cd }}" = true ] && alias cd='z'
fi

# ---------- fzf (busca fuzzy) ----------
if command -v fzf >/dev/null 2>&1 && [ -n "$_dotfiles_shell" ]; then
    # Layout, altura e prévia vêm do módulo fzf (Personalizar › fzf).
    [ -f "$HOME/.config/fzf/hiraku.sh" ] && . "$HOME/.config/fzf/hiraku.sh"
    eval "$(fzf --"$_dotfiles_shell" 2>/dev/null)"
fi

# ---------- atuin (histórico com busca, Ctrl+R) ----------
# As teclas vêm do módulo atuin (Personalizar › atuin): só Ctrl+R ou também a seta para cima.
if command -v atuin >/dev/null 2>&1 && [ -n "$_dotfiles_shell" ]; then
    HIRAKU_ATUIN_KEYS="ctrl-r"
    [ -f "$HOME/.config/atuin/hiraku.sh" ] && . "$HOME/.config/atuin/hiraku.sh"
    if [ "$HIRAKU_ATUIN_KEYS" = "both" ]; then
        eval "$(atuin init "$_dotfiles_shell")"
    else
        eval "$(atuin init "$_dotfiles_shell" --disable-up-arrow)"
    fi
    unset HIRAKU_ATUIN_KEYS
fi

# ---------- direnv (variáveis por pasta, .envrc) ----------
if command -v direnv >/dev/null 2>&1 && [ -n "$_dotfiles_shell" ]; then
    eval "$(direnv hook "$_dotfiles_shell")"
fi

# ---------- plugins do zsh (aba Descobrir do shell) ----------
# Baixados pelo hiraku em ~/.config/dotfiles-shell/plugins. O syntax-highlighting
# precisa ser o último a carregar.
_hk_plug="$HOME/.config/dotfiles-shell/plugins"
if [ "$_dotfiles_shell" = "zsh" ]; then
    if [ "{{ plugin_autosuggest }}" = true ] && [ -f "$_hk_plug/zsh-autosuggestions/zsh-autosuggestions.zsh" ]; then
        . "$_hk_plug/zsh-autosuggestions/zsh-autosuggestions.zsh"
    fi
    if [ "{{ plugin_history_search }}" = true ] && [ -f "$_hk_plug/zsh-history-substring-search/zsh-history-substring-search.zsh" ]; then
        . "$_hk_plug/zsh-history-substring-search/zsh-history-substring-search.zsh"
        bindkey '^[[A' history-substring-search-up
        bindkey '^[[B' history-substring-search-down
    fi
fi
unset _hk_plug

# ---------- starship (prompt) ----------
if command -v starship >/dev/null 2>&1 && [ -n "$_dotfiles_shell" ]; then
    eval "$(starship init "$_dotfiles_shell")"
fi

# Por último: o realce de comandos do zsh precisa ver todos os widgets já criados.
if [ "$_dotfiles_shell" = "zsh" ] && [ "{{ plugin_syntax }}" = true ] \
    && [ -f "$HOME/.config/dotfiles-shell/plugins/zsh-syntax-highlighting/zsh-syntax-highlighting.zsh" ]; then
    . "$HOME/.config/dotfiles-shell/plugins/zsh-syntax-highlighting/zsh-syntax-highlighting.zsh"
fi

unset _dotfiles_shell
