#!/bin/sh
# Instala o Hiraku Setup Manager SEM sudo e SEM FUSE (ex.: PC de laboratório).
#
#   curl -fsSL https://github.com/IcaropLira/HirakuSetupManager/releases/latest/download/instalar-sem-sudo.sh | sh
#
# O que faz, tudo dentro da sua pasta pessoal:
#   - o comando `hiraku` (terminal) em ~/.local/bin;
#   - o app (AppImage) em ~/.local/share/hiraku-setup-manager, com o lançador
#     ~/.local/bin/hiraku-setup-manager e um atalho no menu de aplicativos.
# Sem FUSE, o lançador roda o AppImage no modo "extrair e rodar" (o AppImage se
# descompacta na sua pasta e abre; não precisa de FUSE nem de sudo).
#
# Opções (depois de `sh -s --`):  --so-terminal   só o comando hiraku, sem o app gráfico
# Espelho/teste: HIRAKU_BASE (pasta com hiraku-linux-x86_64) e HIRAKU_APPIMAGE_URL.
set -eu

REPO="IcaropLira/HirakuSetupManager"
LATEST="${HIRAKU_BASE:-https://github.com/$REPO/releases/latest/download}"
APPDIR="$HOME/.local/share/hiraku-setup-manager"
BIN="$HOME/.local/bin"
SO_TERMINAL=0
for a in "$@"; do
    case "$a" in
        --so-terminal|--cli) SO_TERMINAL=1 ;;
        *) echo "opção desconhecida: $a" >&2; exit 2 ;;
    esac
done

say() { printf '\033[1;35m•\033[0m %s\n' "$*"; }
die() { printf '\033[1;31m✗\033[0m %s\n' "$*" >&2; exit 1; }

baixar() { # url destino
    if command -v curl >/dev/null 2>&1; then
        curl -fL --retry 3 --progress-bar -o "$2" "$1"
    elif command -v wget >/dev/null 2>&1; then
        wget -q --show-progress -O "$2" "$1"
    else
        die "preciso do curl ou do wget para baixar"
    fi
}
ler() { # url -> stdout
    if command -v curl >/dev/null 2>&1; then curl -fsSL "$1"; else wget -qO- "$1"; fi
}

[ "$(uname -s)" = "Linux" ] || die "este instalador é para Linux (no macOS/Windows use o instalador da página de downloads)"
ARCH="$(uname -m)"
mkdir -p "$BIN" "$APPDIR"

# ------------------------------------------------------------ comando hiraku
case "$ARCH" in
    x86_64|amd64)
        say "Baixando o comando hiraku…"
        baixar "$LATEST/hiraku-linux-x86_64" "$BIN/hiraku.novo"
        chmod +x "$BIN/hiraku.novo"
        mv -f "$BIN/hiraku.novo" "$BIN/hiraku"
        ;;
    *)
        say "O comando hiraku pronto só existe para x86_64 (este PC é $ARCH): pulei."
        ;;
esac

# ------------------------------------------------------------ app gráfico
if [ "$SO_TERMINAL" = 0 ]; then
    case "$ARCH" in
        x86_64|amd64) ;;
        *) die "o app gráfico (AppImage) só existe para x86_64; use --so-terminal" ;;
    esac
    say "Procurando a versão mais nova do app…"
    URL="${HIRAKU_APPIMAGE_URL:-}"
    [ -n "$URL" ] || URL="$(ler "https://api.github.com/repos/$REPO/releases/latest" \
        | grep -o '"browser_download_url": *"[^"]*_amd64\.AppImage"' \
        | head -n 1 | sed 's/.*"\(https[^"]*\)"$/\1/')"
    [ -n "$URL" ] || die "não achei o AppImage na última versão (sem internet? limite da API do GitHub?)"
    say "Baixando $(basename "$URL")…"
    baixar "$URL" "$APPDIR/Hiraku.AppImage.novo"
    chmod +x "$APPDIR/Hiraku.AppImage.novo"
    mv -f "$APPDIR/Hiraku.AppImage.novo" "$APPDIR/Hiraku.AppImage"

    # Lançador: com FUSE abre normal; sem FUSE, extrai e roda (na pasta pessoal,
    # porque em laboratório o /tmp às vezes não deixa executar nada).
    cat > "$BIN/hiraku-setup-manager" <<'LAUNCHER'
#!/bin/sh
# Abre o Hiraku Setup Manager (instalado pelo instalar-sem-sudo.sh).
APP="$HOME/.local/share/hiraku-setup-manager/Hiraku.AppImage"
fuse_ok() {
    [ -r /dev/fuse ] && [ -w /dev/fuse ] || return 1
    command -v fusermount3 >/dev/null 2>&1 || command -v fusermount >/dev/null 2>&1
}
if [ "${HIRAKU_FUSE:-auto}" = "nao" ] || ! fuse_ok; then
    export APPIMAGE_EXTRACT_AND_RUN=1
    export TMPDIR="${XDG_CACHE_HOME:-$HOME/.cache}/hiraku-setup-manager"
    mkdir -p "$TMPDIR"
fi
exec "$APP" "$@"
LAUNCHER
    chmod +x "$BIN/hiraku-setup-manager"

    # Ícone e atalho no menu de aplicativos.
    TMPX="$(mktemp -d "${XDG_CACHE_HOME:-$HOME/.cache}/hiraku-icone.XXXXXX" 2>/dev/null || mktemp -d)"
    (cd "$TMPX" && "$APPDIR/Hiraku.AppImage" --appimage-extract '*.png' >/dev/null 2>&1 \
        && "$APPDIR/Hiraku.AppImage" --appimage-extract 'usr/share/icons/*' >/dev/null 2>&1) || true
    ICON="$(find "$TMPX" -name '*.png' -exec ls -S {} + 2>/dev/null | head -n 1 || true)"
    ICONDIR="$HOME/.local/share/icons/hicolor/256x256/apps"
    if [ -n "$ICON" ]; then
        mkdir -p "$ICONDIR"
        cp -f "$ICON" "$ICONDIR/hiraku-setup-manager.png"
    fi
    rm -rf "$TMPX"
    mkdir -p "$HOME/.local/share/applications"
    cat > "$HOME/.local/share/applications/hiraku-setup-manager.desktop" <<DESKTOP
[Desktop Entry]
Type=Application
Name=Hiraku Setup Manager
Comment=Instala e configura Vim, Neovim, tmux, kitty e o shell
Exec=$BIN/hiraku-setup-manager
Icon=hiraku-setup-manager
Terminal=false
Categories=Development;System;Settings;
DESKTOP
    if command -v update-desktop-database >/dev/null 2>&1; then
        update-desktop-database "$HOME/.local/share/applications" >/dev/null 2>&1 || true
    fi
fi

# ------------------------------------------------------------ PATH
case ":$PATH:" in
    *":$BIN:"*) ;;
    *)
        for rc in "$HOME/.bashrc" "$HOME/.zshrc"; do
            [ -f "$rc" ] || [ "$rc" = "$HOME/.bashrc" ] || continue
            grep -q 'hiraku: ~/.local/bin no PATH' "$rc" 2>/dev/null && continue
            # shellcheck disable=SC2016  # o $HOME/$PATH ficam literais no rc, de propósito
            printf '\nexport PATH="$HOME/.local/bin:$PATH"  # hiraku: ~/.local/bin no PATH\n' >> "$rc"
        done
        say "Adicionei ~/.local/bin ao PATH (vale num terminal novo)."
        ;;
esac

echo
say "Pronto, sem sudo."
if [ "$SO_TERMINAL" = 0 ]; then
    echo "  App:      procure \"Hiraku Setup Manager\" no menu, ou rode: hiraku-setup-manager"
fi
if [ -x "$BIN/hiraku" ]; then
    echo "  Terminal: hiraku sync     (instala e configura o que estiver habilitado)"
    echo "            hiraku --help"
fi
