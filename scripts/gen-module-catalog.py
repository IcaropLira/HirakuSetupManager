#!/usr/bin/env python3
"""Gera docs/MODULOS.md a partir dos manifests em registry/modules/*/module.toml.

    python3 scripts/gen-module-catalog.py           # reescreve o catálogo
    python3 scripts/gen-module-catalog.py --check   # falha se estiver desatualizado (CI)

Assim a contagem de módulos, as plataformas, as versões fixadas e a lista de pacotes que a
regra do "lembrar o sudo" libera nunca ficam diferentes do registry.
"""

import re
import sys
import tomllib
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
MODULES = ROOT / "registry" / "modules"
OUT = ROOT / "docs" / "MODULOS.md"

OS_NAMES = {"linux": "Linux", "macos": "macOS", "windows": "Windows"}
ROOT_PMS = ["dnf", "apt", "pacman", "zypper"]  # os que exigem root (entram na regra do sudo)
METHOD = {
    "pkg": "pacote do sistema",
    "release": "binário fixado (sha256)",
    "git": "repositório git fixado num commit",
    "script": "script (sha256)",
}


# Mesma ordem e regra de `Manifest::designations` (crates/hiraku-core/src/manifest.rs).
TAGS = {
    "vim": "Vim e Neovim", "tmux": "tmux", "kitty": "kitty", "terminal": "Terminal", "shell": "Shell",
    "git": "Git", "arquivos": "Arquivos", "fonte": "Fontes", "tema": "Temas", "dev": "Desenvolvimento",
}
SELF = {"vim": "vim", "nvim": "vim", "vim-classico": "vim", "tmux": "tmux", "kitty": "kitty", "shell": "shell"}


def designations(m):
    got = set(m.get("tags", []))
    got.update(SELF[x] for x in [m["id"], *m.get("discover", [])] if x in SELF)
    return [t for t in TAGS if t in got]


def cell(text: str) -> str:
    return str(text).replace("|", "\\|").replace("\n", " ").strip() or "—"


def load():
    mods = []
    for f in sorted(MODULES.glob("*/module.toml")):
        with f.open("rb") as fh:
            mods.append(tomllib.load(fh))
    return mods


def short_version(v: str) -> str:
    """Alguns passos guardam o nome do arquivo (ex.: o tarball do JDK): fica só o número."""
    if re.fullmatch(r"[\w.+-]+\.(tar\.gz|tgz|zip|tar\.xz)", v):
        nums = re.findall(r"\d+(?:[._]\d+)+", v)
        return nums[-1] if nums else v
    return v


def install_summary(m):
    steps = m.get("install", [])
    methods = []
    for s in steps:
        name = METHOD.get(s.get("method"), s.get("method"))
        if name not in methods:
            methods.append(name)
    if not methods:
        methods = ["só configuração"]
    versions = sorted({short_version(s["version"]) for s in steps if s.get("method") == "release" and s.get("version")})
    gits = sum(1 for s in steps if s.get("method") == "git")
    ver = ", ".join(versions) if versions else ("da distro" if any(s.get("method") == "pkg" for s in steps) else "—")
    if gits:
        ver += f" (+{gits} plugin{'s' if gits > 1 else ''} git)" if ver != "—" else f"{gits} plugin{'s' if gits > 1 else ''} git"
    return " · ".join(methods), ver


def render(mods) -> str:
    out = [
        "# Catálogo de módulos",
        "",
        "> Gerado por `scripts/gen-module-catalog.py` a partir de `registry/modules/*/module.toml`.",
        "> Não edite à mão: rode `python3 scripts/gen-module-catalog.py` (o CI confere com `--check`).",
        "",
        f"O registry tem **{len(mods)} módulos**.",
        "",
        "| Módulo | O que faz | Plataformas | Como instala | Versão fixada | Opções | Estilos | Depende de |",
        "|---|---|---|---|---|---|---|---|",
    ]
    for m in mods:
        how, ver = install_summary(m)
        plats = ", ".join(OS_NAMES.get(p, p) for p in m.get("platforms", [])) or "todas"
        name = m.get("name", m["id"])
        desc = m.get("description", "")
        what = f"**{name}** — {desc}" if desc else f"**{name}**"
        extra = []
        if m.get("conflicts"):
            extra.append("substitui " + ", ".join(f"`{c}`" for c in m["conflicts"]))
        deps = ", ".join(f"`{r}`" for r in m.get("requires", []))
        if extra:
            deps = "; ".join(filter(None, [deps] + extra))
        out.append(
            f"| `{m['id']}` | {cell(what)} | {plats} | {cell(how)} | {cell(ver)} | "
            f"{len(m.get('options', {})) or '—'} | {len(m.get('preset', [])) or '—'} | {cell(deps)} |"
        )

    out += [
        "",
        "## Por designação",
        "",
        "O filtro **Para** da página Módulos (e `hiraku modules --para <designação>`). Vem das `tags`",
        "do manifest, do próprio programa e das abas Descobrir em que ele aparece.",
        "",
        "| Para | Módulos |",
        "|---|---|",
    ]
    for t, label in TAGS.items():
        ids = [m["id"] for m in mods if t in designations(m)]
        if ids:
            out.append(f"| {label} (`{t}`) | {', '.join(f'`{i}`' for i in ids)} |")
    out += [
        "",
        "## Pacotes do sistema que o hiraku instala",
        "",
        "Com sudo, estes são os únicos pacotes que o hiraku instala pelo gerenciador da distro. É",
        "também exatamente a lista que a regra do **Lembrar a senha do sudo** libera sem senha, um",
        "comando por pacote, sem curinga (veja `hiraku sudo status`).",
        "",
        "| Gerenciador | Pacotes |",
        "|---|---|",
    ]
    for pm in ROOT_PMS:
        pkgs = sorted({s["names"][pm] for m in mods for s in m.get("install", []) if s.get("method") == "pkg" and pm in s.get("names", {})})
        out.append(f"| `{pm}` | {' '.join(f'`{p}`' for p in pkgs) or '—'} |")
    out.append("")
    return "\n".join(out)


def main() -> int:
    text = render(load())
    if "--check" in sys.argv[1:]:
        current = OUT.read_text(encoding="utf-8") if OUT.exists() else ""
        if current != text:
            print(f"{OUT.relative_to(ROOT)} está desatualizado: rode python3 scripts/gen-module-catalog.py", file=sys.stderr)
            return 1
        print(f"{OUT.relative_to(ROOT)} em dia")
        return 0
    OUT.write_text(text, encoding="utf-8")
    print(f"escrevi {OUT.relative_to(ROOT)}")
    return 0


if __name__ == "__main__":
    sys.exit(main())
