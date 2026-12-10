# Gerado pelo hiraku (módulo fzf): lido pelo shell. Mude pelo app: Personalizar › fzf.
export FZF_DEFAULT_OPTS="--layout={{ layout }} --height={{ height }} --border={{ border }} --info=inline"
if [ "{{ preview }}" = true ]; then
    if command -v bat >/dev/null 2>&1; then
        export FZF_CTRL_T_OPTS="--preview 'bat --color=always --style=numbers --line-range=:200 {}'"
    elif command -v batcat >/dev/null 2>&1; then
        export FZF_CTRL_T_OPTS="--preview 'batcat --color=always --style=numbers --line-range=:200 {}'"
    fi
fi
