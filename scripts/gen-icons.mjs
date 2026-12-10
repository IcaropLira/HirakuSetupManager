#!/usr/bin/env node
// Gera crates/hiraku-gui/ui/js/core/icons-data.js: os logos dos apps e módulos e os
// ícones da interface, tirados dos pacotes Iconify (instalados como devDependencies).
// Só entram os usados aqui, então o app continua funcionando sem internet.
//
//   node scripts/gen-icons.mjs          (gera)
//   node scripts/gen-icons.mjs --check  (falha se o arquivo gerado estiver desatualizado)
//
// Licenças: logos (svg-logos, CC0), simple-icons (CC0), devicon (MIT), lucide (ISC).
// Os logos são marcas dos respectivos donos e aparecem só para identificar cada programa.
import fs from "node:fs";
import { createRequire } from "node:module";

const require = createRequire(import.meta.url);
const OUT = "crates/hiraku-gui/ui/js/core/icons-data.js";
const SETS = Object.fromEntries(["logos", "simple-icons", "devicon", "lucide"].map(s => [s, require(`@iconify-json/${s}/icons.json`)]));

// Logos monocromáticos (simple-icons) ganham a cor da marca; os outros já são coloridos.
// Sem logo oficial, um ícone de linha que diga o que o programa faz (nunca uma letra).
const APPS = {
  firefox: "logos:firefox", chrome: "logos:chrome", brave: "logos:brave", chromium: "lucide:globe",
  vscode: "logos:visual-studio-code", vscodium: "devicon:vscodium", zed: "logos:zed-icon", postman: "logos:postman-icon",
  dbeaver: "devicon:dbeaver", "github-desktop": "logos:github-icon", obsidian: "logos:obsidian-icon",
  libreoffice: ["simple-icons:libreoffice", "#18a303"], thunderbird: ["simple-icons:thunderbird", "#0a84ff"],
  zotero: ["simple-icons:zotero", "#cc2936"], joplin: ["simple-icons:joplin", "#1071d3"],
  gimp: "devicon:gimp", inkscape: "devicon:inkscape", krita: ["simple-icons:krita", "#3babff"], blender: "logos:blender",
  vlc: ["simple-icons:vlcmediaplayer", "#ff8800"], mpv: ["simple-icons:mpv", "#8d45a8"], spotify: "logos:spotify-icon",
  obs: "simple-icons:obsstudio", audacity: ["simple-icons:audacity", "#2f62e8"], kdenlive: "devicon:kdenlive",
  discord: "logos:discord-icon", telegram: "logos:telegram", slack: "logos:slack-icon", signal: "logos:signal", zoom: "logos:zoom-icon",
  steam: "logos:steam", lutris: ["simple-icons:lutris", "#ff9900"], heroic: ["simple-icons:heroicgameslauncher", "#4ba3d6"], prismlauncher: "lucide:box",
  bitwarden: ["simple-icons:bitwarden", "#175ddc"], keepassxc: ["simple-icons:keepassxc", "#6cac4d"], qbittorrent: ["simple-icons:qbittorrent", "#2f67ba"],
  flatseal: "lucide:shield-check", bottles: "lucide:wine", piper: "lucide:mouse", openrgb: "lucide:lightbulb",
};
// Categoria -> ícone (app do Flathub fora do catálogo, ou sem logo)
const CATEGORY = {
  Navegadores: "lucide:globe", Produtividade: "lucide:file-text", Desenvolvimento: "lucide:code", Design: "lucide:palette",
  "Multimídia": "lucide:music", "Comunicação": "lucide:message-circle", Jogos: "lucide:gamepad-2", "Utilitários": "lucide:wrench",
};
const MODULES = {
  kitty: "simple-icons:kitty", tmux: "devicon:tmux", nvim: "devicon:neovim", vim: "logos:vim", "vim-classico": "logos:vim",
  shell: "logos:bash-icon", starship: ["simple-icons:starship", "#dd0b78"], node: "logos:nodejs-icon", jdk: "logos:java",
  bat: "lucide:file-code-2", btop: "lucide:activity", "dev-prereqs": "lucide:wrench", eza: "lucide:folder-tree",
  fastfetch: "lucide:monitor-cog", fd: "lucide:folder-search", fzf: "lucide:list-filter", glow: "lucide:book-text",
  "icaro-themes": "lucide:swatch-book", lazygit: "lucide:git-branch", ripgrep: "lucide:file-search", tealdeer: "lucide:book-open",
  zoxide: "lucide:compass", "font-jetbrains-mono": "lucide:type", "font-fira-code": "lucide:type", "font-caskaydia-cove": "lucide:type",
  "font-hack": "lucide:type", "font-meslo": "lucide:type", delta: "lucide:file-diff", atuin: "lucide:rotate-ccw-clock",
  zellij: "lucide:panels-top-left", jq: "lucide:braces", gh: "logos:github-icon", dust: "lucide:hard-drive", hyperfine: "lucide:timer",
  direnv: "lucide:folder-cog", lf: "lucide:folder-kanban",
};
// Sistemas, desktops e fontes de apps
const OS = {
  ubuntu: "logos:ubuntu", debian: "logos:debian", fedora: "logos:fedora", arch: "logos:archlinux", opensuse: ["simple-icons:opensuse", "#73ba25"],
  macos: "logos:apple", windows: "logos:microsoft-windows-icon", linux: "logos:linux-tux", gnome: "logos:gnome-icon", kde: "logos:kde",
  nvidia: "logos:nvidia", amd: ["simple-icons:amd", "#ed1c24"], intel: ["simple-icons:intel", "#0071c5"],
  flathub: "simple-icons:flathub", flatpak: ["simple-icons:flatpak", "#4a90d9"], homebrew: ["simple-icons:homebrew", "#fbb040"],
};
// Interface (Lucide: traço, cor do texto)
const UI = [
  "house", "boxes", "layout-grid", "sparkles", "git-compare-arrows", "refresh-cw", "user-round", "settings", "history", "search",
  "palette", "droplet", "square-pen", "terminal", "monitor", "layers", "star", "swords", "command", "pen-line", "circle",
  "diamond", "coffee", "music", "zap", "moon", "sliders-horizontal", "undo-2", "file", "file-text", "cog", "rocket", "server-cog",
  "check", "arrow-up", "info", "play", "square", "rotate-cw", "ellipsis", "download", "trash-2", "pin", "pin-off", "external-link",
  "x", "plus", "shield-check", "triangle-alert", "circle-x", "circle-check", "skip-forward", "minus", "package", "eye",
  "folder-open", "wand-sparkles", "app-window", "power", "lock", "chevron-right", "clock", "upload", "copy", "scale", "type",
  "keyboard", "mic-off", "wrench", "code", "folder", "puzzle", "shield-off", "image", "badge-check", "hard-drive",
  "mouse", "lightbulb", "volume-2", "volume-x", "mic", "sun", "plug", "touchpad", "monitor-cog",
  "cpu", "memory-stick", "battery", "battery-charging", "network", "thermometer", "fan", "usb", "gauge", "wifi", "activity",
];

function resolve(ref) {
  const [set, name] = ref.split(":");
  const j = SETS[set];
  if (!j) throw new Error(`conjunto desconhecido: ${set}`);
  let n = name, extra = {};
  while (!j.icons[n] && j.aliases?.[n]) { extra = { ...j.aliases[n], ...extra }; n = j.aliases[n].parent; }
  const ic = j.icons[n];
  if (!ic) return null;
  const w = extra.width ?? ic.width ?? j.width ?? 16, h = extra.height ?? ic.height ?? j.height ?? 16;
  const l = ic.left ?? 0, t = ic.top ?? 0;
  return [`${l} ${t} ${w} ${h}`, ic.body.replace(/\s+/g, " ").trim()];
}

const out = {}, missing = [];
const put = (key, spec) => {
  const [ref, color] = Array.isArray(spec) ? spec : [spec, null];
  const r = resolve(ref);
  if (!r) { missing.push(`${key} (${ref})`); return; }
  // ids de gradiente/clip repetidos entre logos colidiriam na página: prefixa por chave
  const pre = key.replace(/[^a-z0-9]/gi, "_");
  r[1] = r[1].replace(/id="([^"]+)"/g, `id="${pre}-$1"`).replace(/url\(#([^)]+)\)/g, `url(#${pre}-$1)`).replace(/href="#([^"]+)"/g, `href="#${pre}-$1"`);
  out[key] = color ? [...r, color] : r;
};
for (const [k, v] of Object.entries(APPS)) put(`app:${k}`, v);
for (const [k, v] of Object.entries(CATEGORY)) put(`cat:${k}`, v);
for (const [k, v] of Object.entries(MODULES)) put(`mod:${k}`, v);
for (const [k, v] of Object.entries(OS)) put(`os:${k}`, v);
for (const n of UI) put(`ui:${n}`, `lucide:${n}`);
if (missing.length) { console.error("faltando:\n  " + missing.join("\n  ")); process.exit(1); }

const text = `// GERADO por scripts/gen-icons.mjs — não edite à mão.
// Logos: svg-logos (CC0), simple-icons (CC0), devicon (MIT); ícones: lucide (ISC).
// Os logos são marcas dos respectivos donos e aparecem só para identificar cada programa.
// chave -> [viewBox, conteúdo do svg, cor da marca (logos de uma cor só)?]
export const ICONS = ${JSON.stringify(out, null, 0).replace(/\],"/g, '],\n"')};
`;
if (process.argv.includes("--check")) {
  const cur = fs.existsSync(OUT) ? fs.readFileSync(OUT, "utf8") : "";
  if (cur !== text) { console.error(`${OUT} está desatualizado: rode node scripts/gen-icons.mjs`); process.exit(1); }
  console.log("ícones em dia");
} else {
  fs.writeFileSync(OUT, text);
  console.log(`${Object.keys(out).length} ícones -> ${OUT} (${Math.round(text.length / 1024)} KiB)`);
}
