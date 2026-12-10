// Constantes: temas do app, modos, editores, ícones e rótulos.
import { esc } from "./dom.js";

export const THEMES = [["auto", "Automático", "linear-gradient(135deg,#f3f1ee 50%,#15141a 50%)", "#7a6db0", "#a498cf"], ["light", "Claro", "#f3f1ee", "#fff", "#7a6db0"], ["dark", "Escuro", "#15141a", "#1d1c24", "#a498cf"], ["sepia", "Sépia", "#f1e8d6", "#faf3e3", "#9a5b2e"], ["sakura", "Sakura", "#f8f0f2", "#fffafb", "#c2577f"], ["midnight", "Meia-noite", "#000", "#0b0b0f", "#b3a7ff"], ["ocean", "Oceano", "#0e1a24", "#13232f", "#5cb8d6"], ["forest", "Floresta", "#111a15", "#17231c", "#7cc08f"], ["nord", "Nord", "#2e3440", "#3b4252", "#88c0d0"], ["dracula", "Drácula", "#282a36", "#343746", "#bd93f9"], ["mocha", "Mocha", "#1e1e2e", "#272739", "#f5c2e7"], ["sunset", "Pôr do sol", "#1c1419", "#271b22", "#ff8a5b"], ["solar", "Solar", "#fdf6e3", "#fffaf0", "#268bd2"], ["lavender", "Lavanda", "#f1eefb", "#fbfaff", "#7c5cd6"], ["mint", "Menta", "#eef6f1", "#fafffc", "#2f9e6e"]];
export const THEME_ACC = Object.fromEntries(THEMES.map(t => [t[0], t[4]]));
export const ACCS = ["", "#7a6db0", "#c2577f", "#d9822b", "#3f9d77", "#3a86c8", "#c0504d"];
export const FONTS = { serif: 'Georgia,"Times New Roman",serif', book: '"Iowan Old Style","Palatino Linotype",Palatino,Georgia,serif', sans: '"Segoe UI",system-ui,-apple-system,sans-serif', mono: 'ui-monospace,"Cascadia Code",Consolas,monospace' };

// Mesmas escolhas do assistente da TUI (hiraku-hub/presets.rs).
export const RECOMMENDED = ["font-jetbrains-mono", "kitty", "tmux", "vim", "nvim", "node", "jdk", "ripgrep", "shell", "starship", "eza", "bat", "zoxide", "fzf", "fastfetch"];
export const MODES = [
  [null, "Automático", "Usa os pacotes da distro se houver sudo; senão, tudo em ~/.local.", "✦"],
  ["user", "Só no meu usuário", "Sem sudo: tudo em ~/.local. Ideal para PC de laboratório.", "⌂"],
  ["system", "Sistema, com sudo", "dnf/apt/pacman/brew quando possível. A senha é pedida uma vez.", "⚿"],
];
export const EDITORS = [["Vim e Neovim", ["vim", "nvim"], "Os dois, com os mesmos atalhos e temas.", "⇄"], ["Só Neovim", ["nvim"], "LSP nativo, Treesitter e lazy.nvim.", "N"], ["Só Vim", ["vim"], "Clássico, com coc.nvim e plugins.", "V"], ["Nenhum editor", [], "Só terminal, shell e utilitários.", "∅"]];
export const UPDATES = [[21600, "A cada 6 horas", "Fica sempre em dia sem você lembrar."], [86400, "Uma vez por dia", "Recomendado: atualiza em segundo plano."], [null, "Só quando eu mandar", "Nada roda sozinho; use Sincronizar."]];
export const GLYPH = { kitty: "K", tmux: "T", vim: "V", nvim: "N", node: "⬢", jdk: "J", shell: "$", starship: "✦", eza: "≡", bat: "B", zoxide: "Z", fzf: "F", fastfetch: "ℹ", ripgrep: "R", "font-jetbrains-mono": "Aa", "font-fira-code": "Fi", "font-caskaydia-cove": "Ca", "icaro-themes": "❖", "dev-prereqs": "⚙" };

export const applogo = () => '<svg class="applogo" viewBox="0 0 100 100" aria-hidden="true"><path fill="url(#lgA)" fill-rule="evenodd" d="M50 3C74 3 93 24 93 50S74 97 50 97 7 76 7 50 26 3 50 3ZM50 10C64 10 73 28 73 50S64 90 50 90 27 72 27 50 36 10 50 10Z"/><path fill="none" style="stroke:color-mix(in srgb,var(--acc) 70%,#fff)" stroke-width="5.5" stroke-linecap="round" stroke-linejoin="round" d="M40 38 50 48 40 58"/><path style="stroke:color-mix(in srgb,var(--acc) 70%,#fff)" stroke-width="5.5" stroke-linecap="round" d="M53 59H62"/></svg>';
// Logos do projeto IcaroPintoLira (public/assets): uma por programa configurado.
export const LOGO = { kitty: "terminal", shell: "terminal", tmux: "tmux", nvim: "neovim", vim: "vim", "vim-classico": "vim" };
export const tile = (m, cls = "") => LOGO[m.id]
  ? `<span class="pj-tile logo ${cls}"><img src="logos/${LOGO[m.id]}.svg" alt="" draggable="false"></span>`
  : `<span class="pj-tile ${cls}">${esc(GLYPH[m.id] || m.name[0].toUpperCase())}</span>`;

export const prettyKey = k => ({ palette: "Paleta de cores", opacity: "Opacidade", blur: "Desfoque", visualizer: "Ao abrir o terminal", fastfetch_color: "Cor do fastfetch", neofetch_color: "Cor do neofetch" })[k] || (k.charAt(0).toUpperCase() + k.slice(1)).replace(/_/g, " ");
export const STATUS = { installed: ["✓", "ok", "instalado"], updated: ["↑", "ok", "atualizado"], unchanged: ["✓", "ok", "em dia"], config_only: ["✓", "ok", "configs aplicadas"], skipped: ["↷", "warn", "pulado"], unsupported: ["–", "", "não suportado"], failed: ["✗", "err", "falhou"] };
