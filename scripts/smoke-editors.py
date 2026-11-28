#!/usr/bin/env python3
"""Abre o Vim e o Neovim com a configuração do registry e falha se aparecer erro.

    python3 scripts/smoke-editors.py [--nvim CAMINHO] [--so vim|nvim] [--manter]

Monta uma pasta pessoal temporária do jeito que o hiraku instala (plugins nas versões
fixadas do registry, configs, hiraku.json com TODOS os plugins ligados), abre arquivos
C++, Python, Java e Markdown e procura erros e avisos: mensagens do editor, plugins do
lazy.nvim que falharam (ex.: "Failed to run config"), notificações de erro.

Roda no CI e no workflow do registry antes de publicar: uma versão nova de plugin ou
do Neovim que quebre a configuração não chega a ninguém.
Sem --nvim, baixa o Neovim da versão do registry (Linux x86_64).
"""
import argparse, json, os, re, shutil, subprocess, sys, tarfile, tempfile, tomllib, urllib.request

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
MOD = os.path.join(ROOT, "registry", "modules")
FILES = {
    "main.cpp": "#include <bits/stdc++.h>\nusing namespace std;\nint main() {\n    int n; cin >> n;\n    cout << n << endl;\n}\n",
    "main.py": "def soma(a, b):\n    return a + b\n\nprint(soma(1, 2))\n",
    "Main.java": "public class Main {\n    public static void main(String[] args) {\n        System.out.println(1);\n    }\n}\n",
    "README.md": "# Título\n\n- item\n- `código`\n",
}
# Mensagens que não são da configuração (rede do CI, servidores LSP ainda baixando...).
IGNORE = [r"mason", r"Mason", r"tree-sitter", r"nvim-treesitter", r"Downloading", r"Installing", r"spawn: .* failed"]


def manifest(mid):
    with open(os.path.join(MOD, mid, "module.toml"), "rb") as f:
        return tomllib.load(f)


def option_values(m, override):
    """Valores das opções como o editor vê no hiraku.json (padrões + override)."""
    out = {}
    for k, o in m.get("options", {}).items():
        t, d = o["type"], o.get("default")
        if t == "keymaps":
            d = json.loads(d) if isinstance(d, str) and d else []
        elif t == "number" and o.get("divisor", 1) > 1:
            d = d / o["divisor"]
        out[k] = d
    out.update(override)
    return out


def render(text, values):
    def rep(mt):
        name, filt = mt.group(1), mt.group(2)
        v = values[name]
        if filt == "json":
            return json.dumps(v if isinstance(v, str) else str(v), ensure_ascii=False)
        if isinstance(v, bool):
            return "true" if v else "false"
        if isinstance(v, (list, dict)):
            return json.dumps(v, ensure_ascii=False)
        return str(v)
    return re.sub(r"\{\{\s*(\w+)\s*(?:\|\s*(\w+)\s*)?\}\}", rep, text)


def dest_of(c):
    d = c["dest"]
    return d["unix"] if isinstance(d, dict) else d


def install_configs(mid, home, values):
    m = manifest(mid)
    for c in m.get("config", []):
        src = os.path.join(MOD, mid, c["src"])
        if "{{" in c["src"]:
            continue
        dest = dest_of(c).replace("~", home, 1)
        os.makedirs(os.path.dirname(dest), exist_ok=True)
        if os.path.isdir(src):
            shutil.copytree(src, dest, dirs_exist_ok=True)
        elif c.get("template"):
            with open(src) as f:
                text = render(f.read(), values)
            with open(dest, "w") as f:
                f.write(text)
        elif not (c.get("mode") == "seed" and os.path.exists(dest)):
            shutil.copy(src, dest)


def install_git(mid, home):
    for s in manifest(mid).get("install", []):
        if s.get("method") != "git":
            continue
        dest = s["dest"].replace("~", home, 1)
        if os.path.isdir(dest):
            continue
        subprocess.run(["git", "clone", "-q", "--filter=blob:none", s["url"], dest], check=True)
        if s.get("rev"):
            subprocess.run(["git", "-C", dest, "checkout", "-q", s["rev"]], check=True)


def env_for(home):
    e = dict(os.environ)
    e.update(HOME=home, XDG_CONFIG_HOME=f"{home}/.config", XDG_DATA_HOME=f"{home}/.local/share",
             XDG_STATE_HOME=f"{home}/.local/state", XDG_CACHE_HOME=f"{home}/.cache")
    e.pop("NVIM_APPNAME", None)
    return e


def problems(lines):
    out = []
    for l in lines:
        l = l.strip()
        if l and not any(re.search(p, l) for p in IGNORE):
            out.append(l)
    return out


# ---------------------------------------------------------------- Neovim
NVIM_CHECK = r"""
_G.__errs = {}
local orig = vim.notify
vim.notify = function(msg, level, opts)
  if (level or 0) >= vim.log.levels.WARN then table.insert(_G.__errs, tostring(msg)) end
  return orig(msg, level, opts)
end
vim.api.nvim_create_autocmd("VimEnter", { once = true, callback = function()
  vim.defer_fn(function()
    -- sem interface o VeryLazy não dispara sozinho; e carrega TODO plugin (roda cada config)
    vim.api.nvim_exec_autocmds("User", { pattern = "VeryLazy" })
    vim.defer_fn(function()
      pcall(vim.cmd, "Lazy! load all")
      vim.defer_fn(function()
        local out = {}
        for _, e in ipairs(_G.__errs) do out[#out + 1] = (e:gsub("\n", " ")) end
        local okn, notify = pcall(require, "notify")
        if okn and package.loaded["notify"] and notify.history then
          for _, n in ipairs(notify.history()) do
            if n.level == "ERROR" or n.level == "WARN" then out[#out + 1] = table.concat(n.message or {}, " ") end
          end
        end
        for _, l in ipairs(vim.split(vim.fn.execute("messages"), "\n")) do
          if l:match("E%d%d%d?%d?:") or l:match("[Ee]rror") or l:match("[Ff]ailed") or l:match("traceback") then out[#out + 1] = l end
        end
        local f = io.open(vim.env.SMOKE_OUT, "w")
        f:write(table.concat(out, "\n"))
        f:close()
        vim.cmd("qa!")
      end, 2500)
    end, 1500)
  end, 1500)
end })
"""


def get_nvim(tmp):
    m = manifest("nvim")
    step = next(s for s in m["install"] if s.get("method") == "release" and s.get("when", {}).get("arch") == "x86_64"
                and s.get("when", {}).get("os") == "linux")
    url = step["url"].replace("{version}", step["version"])
    path = os.path.join(tmp, "nvim.tar.gz")
    print(f"baixando o Neovim {step['version']}…", flush=True)
    urllib.request.urlretrieve(url, path)
    with tarfile.open(path) as t:
        t.extractall(tmp, filter="data")
    return os.path.join(tmp, "nvim-linux-x86_64", "bin", "nvim")


def smoke_nvim(nvim, tmp):
    home = os.path.join(tmp, "home-nvim")
    m = manifest("nvim")
    # tudo ligado: plugins do Descobrir e da aparência, breadcrumbs, layouts...
    on = {k: True for k, o in m["options"].items() if k.startswith("plugin_") and o["type"] == "bool"}
    values = option_values(m, {**on, "winbar_content": "simbolos"})
    for mid in ("icaro-themes", "nvim"):
        install_configs(mid, home, values)
    env = env_for(home)
    cfg = f"{home}/.config/nvim"
    shutil.copy(f"{cfg}/hiraku-lock.json", f"{cfg}/lazy-lock.json")
    print("instalando os plugins nas versões testadas (Lazy! restore)…", flush=True)
    subprocess.run([nvim, "--headless", "+Lazy! restore", "+qa"], env=env, timeout=900,
                   stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
    check = os.path.join(tmp, "nvim-check.lua")
    with open(check, "w") as f:
        f.write(NVIM_CHECK)
    fails = 0
    for name, body in FILES.items():
        work = os.path.join(tmp, "proj")
        os.makedirs(work, exist_ok=True)
        with open(os.path.join(work, name), "w") as f:
            f.write(body)
        out = os.path.join(tmp, "nvim-out.txt")
        if os.path.exists(out):
            os.remove(out)
        try:
            r = subprocess.run([nvim, "--headless", "--cmd", f"luafile {check}", name], cwd=work,
                               env={**env, "SMOKE_OUT": out}, timeout=240, capture_output=True, text=True)
            tail = f"código {r.returncode}: {r.stderr[-400:]}"
        except subprocess.TimeoutExpired as e:
            tail = f"travou por 240 s (o Neovim não respondeu): {(e.stderr or b'')[-400:]!r}"
        lines = open(out).read().splitlines() if os.path.exists(out) else [f"não terminou ({tail})"]
        bad = problems(lines)
        print(f"  nvim {name}: {'ok' if not bad else 'ERRO'}")
        for b in bad:
            print(f"    {b[:300]}")
        fails += bool(bad)
    return fails


# ---------------------------------------------------------------- Vim
def smoke_vim(tmp):
    vim = shutil.which("vim")
    if not vim:
        print("  vim não encontrado: pulei")
        return 0
    home = os.path.join(tmp, "home-vim")
    m = manifest("vim")
    values = option_values(m, {})
    for mid in ("icaro-themes", "vim"):
        install_configs(mid, home, values)
        install_git(mid, home)
    env = env_for(home)
    fails = 0
    for name, body in FILES.items():
        work = os.path.join(tmp, "proj")
        os.makedirs(work, exist_ok=True)
        with open(os.path.join(work, name), "w") as f:
            f.write(body)
        out = os.path.join(tmp, "vim-out.txt")
        if os.path.exists(out):
            os.remove(out)
        cmd = [vim, "-N", "-u", f"{home}/.vimrc", "-i", "NONE", "-es",
               "-c", "doautocmd VimEnter", "-c", "doautocmd BufEnter",
               "-c", f"redir! > {out}", "-c", "silent messages", "-c", "redir END", "-c", "qa!", name]
        try:
            subprocess.run(cmd, cwd=work, env=env, timeout=120, stdin=subprocess.DEVNULL, capture_output=True)
        except subprocess.TimeoutExpired:
            pass
        lines = open(out, errors="replace").read().splitlines() if os.path.exists(out) else ["não terminou"]
        bad = [l for l in problems(lines) if re.search(r"E\d+:|[Ee]rro|[Ee]rror|[Ff]ailed", l)]
        print(f"  vim {name}: {'ok' if not bad else 'ERRO'}")
        for b in bad:
            print(f"    {b[:300]}")
        fails += bool(bad)
    return fails


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--nvim")
    ap.add_argument("--so", choices=["vim", "nvim"])
    ap.add_argument("--manter", action="store_true", help="não apaga a pasta temporária")
    a = ap.parse_args()
    tmp = tempfile.mkdtemp(prefix="hiraku-smoke-")
    try:
        fails = 0
        if a.so in (None, "nvim"):
            print("Neovim:")
            fails += smoke_nvim(a.nvim or get_nvim(tmp), tmp)
        if a.so in (None, "vim"):
            print("Vim:")
            fails += smoke_vim(tmp)
        print("tudo certo" if not fails else f"{fails} arquivo(s) com erro")
        sys.exit(1 if fails else 0)
    finally:
        if a.manter:
            print("pasta:", tmp)
        else:
            shutil.rmtree(tmp, ignore_errors=True)


if __name__ == "__main__":
    main()
