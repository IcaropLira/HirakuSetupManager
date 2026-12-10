// Estilos (presets) do Vim/Neovim e o mini editor de prévia.
import { previews, reload, render } from "../core/app.js";
import { call } from "../core/backend.js";
import { esc } from "../core/dom.js";
import { PREV, S } from "../core/state.js";
import { runSync } from "../core/sync.js";
import { enabled, fail, modInfo, optValue, row, toast } from "../core/util.js";

// ------------------------------------------------------------------ Estilos (presets)
// Um estilo é um pacote de opções (e às vezes outro módulo, como o Vim clássico).
// Há dois grupos que se combinam: "recursos" (quanto o editor faz) e "aparencia"
// (como ele fica). Aplicar um estilo zera antes o que os outros do mesmo grupo
// mexem — igual ao backend — então ele fica "ativo" quando tudo isso bate.
export const STYLE = "Estilo";
export const PRESET_GROUPS = [
  ["recursos", "Recursos", "quanto o editor faz"],
  ["barras", "Barras", "o que fica em cima e embaixo do código"],
  ["aparencia", "Aparência", "cores e margens — combina com qualquer recurso e barra"],
];
// Nos outros programas (tmux, kitty...) os mesmos grupos, com nomes que não falam de editor.
const OTHER_GROUPS = { recursos: ["Uso", "como você trabalha"], barras: ["Barras", "o que aparece em volta"], aparencia: ["Aparência", "cores — combina com qualquer estilo de uso"] };
const isEditor = m => m.id === "vim" || m.id === "nvim";
export const groupOf = p => p.group || "recursos";
export const groupKeys = (m, g) => new Set((m.presets || []).filter(q => groupOf(q) === g).flatMap(q => Object.keys(q.options || {})));
/** Valor de cada opção se `p` fosse aplicado agora (o resto fica como está). */
export function presetGetter(m, p) {
  const keys = p && !p.module ? groupKeys(m, groupOf(p)) : new Set();
  return k => {
    const spec = m.options.find(o => o.key === k);
    if (!spec) return undefined;
    if (p && !p.module && keys.has(k)) return k in (p.options || {}) ? p.options[k] : spec.default;
    return optValue(spec, S.SNAP.settings);
  };
}
export function presetMatches(m, p) {
  if (p.module) return enabled(p.module);
  const now = presetGetter(m, null), then = presetGetter(m, p);
  return [...groupKeys(m, groupOf(p))].every(k => now(k) === then(k));
}

// Ícones dos cards (traço 1.6, 24×24).
export const P_ICON = {
  cube: '<path d="M12 3 4 7.5v9L12 21l8-4.5v-9L12 3Z"/><path d="M4 7.5 12 12l8-4.5M12 12v9"/>',
  drop: '<path d="M12 3s6 6.4 6 11a6 6 0 0 1-12 0c0-4.6 6-11 6-11Z"/><path d="M9 15a3 3 0 0 0 3 3"/>',
  trophy: '<path d="M8 4h8v5a4 4 0 0 1-8 0V4Z"/><path d="M8 6H5a3 3 0 0 0 3 4M16 6h3a3 3 0 0 1-3 4M12 13v4M8.5 20h7M10 17h4"/>',
  bolt: '<path d="M13 3 5 13.5h6L10 21l8-10.5h-6L13 3Z"/>',
  star: '<path d="m12 3.5 2.6 5.3 5.9.9-4.3 4.1 1 5.8L12 16.9l-5.2 2.7 1-5.8L3.5 9.7l5.9-.9L12 3.5Z"/>',
  cassette: '<rect x="3" y="6" width="18" height="12" rx="2"/><circle cx="8.5" cy="11" r="1.8"/><circle cx="15.5" cy="11" r="1.8"/><path d="M10.3 11h3.4M7 18l1.5-3h7L17 18"/>',
  sparkle: '<path d="M12 3c.6 4.4 2.6 6.4 7 7-4.4.6-6.4 2.6-7 7-.6-4.4-2.6-6.4-7-7 4.4-.6 6.4-2.6 7-7Z"/><path d="M19 16c.2 1.4.8 2 2.2 2.2-1.4.2-2 .8-2.2 2.2-.2-1.4-.8-2-2.2-2.2 1.4-.2 2-.8 2.2-2.2Z"/>',
  heart: '<path d="M12 20s-7.5-4.6-7.5-10A4.3 4.3 0 0 1 12 7.4 4.3 4.3 0 0 1 19.5 10c0 5.4-7.5 10-7.5 10Z"/>',
  moon: '<path d="M19.5 14.5A7.5 7.5 0 0 1 9.5 4.5a7.5 7.5 0 1 0 10 10Z"/><path d="M16 4.5v3M14.5 6h3"/>',
  zap: '<path d="M4 12h3l2-5 3 10 2-6 1.5 3H20"/>',
  terminal: '<rect x="3" y="4.5" width="18" height="15" rx="2"/><path d="m7 9.5 3 2.5-3 2.5M12.5 15h4.5"/>',
  tv: '<rect x="3" y="7" width="18" height="12" rx="2.5"/><path d="m8.5 3 3.5 4 3.5-4M17.5 11v4"/><rect x="6" y="10" width="8.5" height="6" rx="1"/>',
  sun: '<circle cx="12" cy="12" r="4"/><path d="M12 2.5v2M12 19.5v2M2.5 12h2M19.5 12h2M5.3 5.3l1.4 1.4M17.3 17.3l1.4 1.4M5.3 18.7l1.4-1.4M17.3 6.7l1.4-1.4"/>',
  screen: '<rect x="3" y="4" width="18" height="12" rx="1.5"/><path d="M12 16v4M8 20h8M7 8h6M7 11h9"/>',
  glass: '<path d="M6 4h12l-1.5 15a1.5 1.5 0 0 1-1.5 1.3H9a1.5 1.5 0 0 1-1.5-1.3L6 4Z"/><path d="M6.6 10c2-.9 3.6.9 5.4 0s3.4-.9 5.4 0"/>',
  leaf: '<path d="M5 19c0-8 5-13 14-14 0 9-5 14-13 14"/><path d="M5 19c3-4 6-6.5 9.5-8.5"/>',
  feather: '<path d="M19 5c-6 0-11 4-12 12l-2 2"/><path d="M19 5c0 7-4 12-12 12M9 15h5M11 11h6"/>',
  git: '<circle cx="6" cy="6" r="2"/><circle cx="6" cy="18" r="2"/><circle cx="18" cy="9" r="2"/><path d="M6 8v8M18 11c0 4-5 3-10.5 6"/>',
  pen: '<path d="M15 4.5 19.5 9 9 19.5H4.5V15L15 4.5Z"/><path d="M12.5 7 17 11.5"/>',
  cup: '<path d="M5 8h12v5a6 6 0 0 1-12 0V8Z"/><path d="M17 9.5h1.5a2.5 2.5 0 0 1 0 5H17M8 3.5c0 1.2 1 1.2 1 2.5M12 3.5c0 1.2 1 1.2 1 2.5"/>',
  city: '<path d="M3 20h18M5 20V9l4-2v13M9 20V5l6 3v12M15 20v-8l4 2v6"/><path d="M11.5 10v1M11.5 13v1M7 12v1"/>',
  bars: '<rect x="3" y="4" width="18" height="16" rx="2"/><path d="M3 8h18M3 16h18"/><path d="M6 18h4"/>',
  slant: '<rect x="3" y="4" width="18" height="16" rx="2"/><path d="M3 16h18M8 16l-2 4M14 16l-2 4"/>',
  bubbles: '<rect x="3" y="4" width="18" height="16" rx="2"/><rect x="5.5" y="15.5" width="6" height="3" rx="1.5"/><rect x="13" y="15.5" width="5.5" height="3" rx="1.5"/>',
  blocks: '<rect x="3" y="4" width="18" height="16" rx="2"/><path d="M3 16h18M9 16v4M15 16v4"/>',
  minus: '<rect x="3" y="4" width="18" height="16" rx="2"/><path d="M3 17h18"/><path d="M7 9h10M7 12h7"/>',
  split: '<rect x="3" y="4" width="18" height="16" rx="2"/><path d="M12 4v16M3 16h18"/>',
  eyeoff: '<path d="M3 12s3.5-6 9-6c1.6 0 3 .5 4.2 1.2M21 12s-1.3 2.2-3.6 3.9M9.9 17.7c.7.2 1.4.3 2.1.3 5.5 0 9-6 9-6"/><path d="M4 4l16 16"/>',
};
export const pIcon = name => `<svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.6" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">${P_ICON[name] || P_ICON.sparkle}</svg>`;

// Paleta usada quando o tema é "o último escolhido no editor" (não dá para saber qual).
export const AUTO_PAL = { bg0: "#2b1a1e", bg1: "#3a2529", fg0: "#f3e6d8", comment: "#8f7470", red: "#fbf0d6", green: "#ece3a0", amber: "#f0b87a", blue: "#f0dfc4", cyan: "#d9a3a8" };
export const LEVEL = { bruto: 0, dalton: 1, competicao: 2, competicao_ac: 3, completo: 4 };

/** Um editor de mentirinha com o tema, as cores, as barras, a margem e o layout do estilo
 *  (ou das opções atuais, quando `p` é null). */
export function editorPreview(m, p, big) {
  const get = presetGetter(m, p), on = k => get(k) === "true" || get(k) === true;
  const nv = m.id === "nvim";
  if (p && p.module) return `<div class="ep old"><pre>" ~/.vimrc — 07/10/2026
set nocompatible
syntax on
colorscheme <b>icaro</b>
<i>-- o Vim de antes do Neovim --</i></pre></div>`;
  const pals = PREV[m.id + ".colorscheme"] || {};
  const pal = pals[get("colorscheme")] || pals.o_do_lol || AUTO_PAL;
  const pick = (...n) => { for (const x of n) if (pal[x]) return pal[x]; };
  const own = k => { const v = get("color_" + k); return typeof v === "string" && /^#[0-9a-f]{6}$/i.test(v) ? v : null; };
  const bg = own("bg") || pick("bg0", "bg", "background") || "#1d1c24";
  const bg1 = pick("bg1", "bg2") || "rgba(255,255,255,.07)";
  const fg = own("fg") || pick("fg0", "fg", "foreground") || "#ddd";
  const cm = own("comment") || pick("comment", "fg1") || fg;
  const lvl = LEVEL[get("perfil")] ?? 4, syn = lvl >= 1, full = lvl >= 4, icons = on("nerd_font");
  const C = (c, t) => syn ? `<span style="color:${c}">${t}</span>` : t;
  const kw = own("keyword") || pick("red", "purple", "magenta"), st = own("string") || pick("green");
  const fn = own("function") || pick("blue", "cyan"), nu = own("number") || pick("amber", "orange", "yellow");
  const ty = own("type") || kw, op = own("operator");
  const O = t => op && syn ? `<span style="color:${op}">${t}</span>` : t;
  const accent = pick("blue", "cyan") || fn;
  // guias de indentação (e o bloco atual mais forte)
  const guides = (nv ? on("plugin_indent_blankline") : on("plugin_indentline")) && full;
  const gch = get("indent_char") || "│";
  const ind = (n, cur) => Array.from({ length: n }, (_, i) => guides ? `<span class="ig ${cur && i === n - 1 && nv && on("plugin_indent_scope") ? "sc" : ""}" style="color:${cur && i === n - 1 && nv && on("plugin_indent_scope") ? accent : cm}">${gch}</span>   ` : on("list") ? `<span class="ls">→</span>   ` : "    ").join("");
  const rb = ["#e5c07b", "#c678dd", "#61afef"];
  const br = (ch, lv) => on("plugin_rainbow") && full ? `<span style="color:${rb[lv % 3]}">${ch}</span>` : ch;
  const dot = on("list") ? `<span class="ls">·</span>` : " ";
  const writing = on("wrap") && !on("autocomplete_cpp");
  const search = own("search");
  const code = writing ? [
    `${C(kw, "#")} ${C(fn, "Relatório")}`, ``,
    `O algoritmo roda em ${C(nu, "O(n log n)")} e`,
    `usa ${C(st, "\`sort\`")} antes da ${on("spell") ? `<span class="sp">buzca</span>` : "busca"}`,
    `binária para achar a resposta.`,
    `${C(cm, "- [ ] revisar exemplos")}`,
  ] : lvl >= 2 ? [
    `${C(kw, "#include")} ${C(st, "&lt;bits/stdc++.h&gt;")}`,
    `${C(kw, "using")}${dot}${C(kw, "namespace")} std;`,
    `${C(ty, "int")} ${C(fn, "main")}${br("(", 0)}${br(")", 0)} ${br("{", 0)}`,
    `${ind(1, true)}${C(ty, "int")} n; cin ${O("&gt;&gt;")} n;${full && on("inlay") ? ` <span class="ih" style="color:${cm}">n: int</span>` : ""}`,
    `${ind(1, true)}${search ? `<span style="background:${search};color:${bg}">solve</span>` : C(fn, "solve")}${br("(", 1)}n${br(")", 1)};`,
    `${br("}", 0)}`,
  ] : [
    `${C(cm, "// soma.cpp")}`,
    `${C(ty, "int")} ${C(fn, "soma")}(${C(ty, "int")} a, ${C(ty, "int")} b) {`,
    `${ind(1)}${C(kw, "return")} a ${O("+")} b;`,
    `}`, ``,
    `${C(ty, "int")} x ${O("=")} ${C(nu, "42")};`,
  ];
  const cur = 3, num = on("number"), rel = on("relativenumber");
  const nrc = own("linenr") || cm, nrcur = own("linenr_current") || fg;
  const gut = i => !num && !rel ? "" : `<span class="gn" style="color:${i === cur ? nrcur : nrc};${i === cur ? "font-weight:700" : ""}">${rel && i !== cur ? Math.abs(i - cur) : i + 1}</span>`;
  const sign = get("signcolumn") === "yes" && lvl >= 2 ? `<span class="sg"></span>` : "";
  const fold = on("foldcolumn") ? i => `<span class="fd" style="color:${cm}">${i === 2 ? "▾" : " "}</span>` : () => "";
  const git = i => nv && full && on("plugin_gitsigns") && (i === 3 || i === 4) ? `<i class="gs" style="background:${i === 3 ? pick("green") : pick("amber", "orange")}"></i>` : "";
  const clc = own("cursorline") || bg1;
  const cl = i => i === cur && on("cursorline") && lvl >= 1;
  const shape = get("cursor_shape") || "moderno";
  const caret = `<span class="cu ${shape === "barra" ? "bar" : shape === "sublinhado" ? "und" : "blk"}" style="--cc:${fg}"></span>`;
  const rows = code.map((t, i) => `<div class="ln" style="${cl(i) ? `background:${clc}` : ""}">${git(i)}${fold(i)}${sign}${gut(i)}<code>${i === cur ? t.replace(/(\s*)(\S)/, `$1${caret}$2`) : t || " "}</code></div>`).join("");
  // árvore de arquivos
  const layout = get("layout_start") || "nenhum";
  const treeOn = full && on(nv ? "plugin_neo_tree" : "plugin_nerdtree") && !writing && (on("tree_open_start") || layout === "ide");
  const treeRight = get("tree_position") === "right", treeFloat = get("tree_position") === "float";
  const tw = Math.round(Math.min(46, Math.max(24, Number(get("tree_width")) || 32)));
  const tree = treeOn ? `<div class="tr ${treeFloat ? "fl" : ""}" style="${treeFloat ? `background:${bg};border-color:${own("border") || cm}` : `width:${tw}%;border-color:${own("border") || bg1}`};color:${cm}"><b style="color:${fn}">${icons ? "▾ " : ""}contest</b>${on("tree_hidden") ? `<span>${icons ? `<i style="background:${cm}"></i>` : "- "}.git</span>` : ""}<span>${icons ? `<i style="background:${fn}"></i>` : "- "}main.cpp${on("tree_git") ? ` <em style="color:${pick("amber", "orange")}">M</em>` : ""}</span><span>${icons ? `<i style="background:${st}"></i>` : "- "}input.txt</span></div>` : "";
  // em cima: abas (bufferline / tabline do airline) e o header (winbar)
  const header = lvl >= 1 && on("header");
  const tabsOn = full && (nv ? on("plugin_bufferline") : on("plugin_airline") && header);
  const tbg = own("tabline") || bg1;
  const tn = i => ({ ordinal: `${i} `, buffer_id: `${i + 2} ` })[get("tab_numbers")] || "";
  const tclose = on("tab_close") ? " ×" : "";
  const tico = (nv ? on("tab_icons") : true) && icons ? "● " : "";
  const tabs = tabsOn ? `<div class="tb sep-${nv ? get("tab_separator") || "slant" : "thin"}" style="background:${tbg}"><span style="background:${bg};color:${fg}">${tn(1)}${tico}main.cpp${tclose}</span><span style="color:${cm}">${tn(2)}${tico}input.txt${tclose}</span></div>` : "";
  const wc = get("winbar_content") || "tema";
  const win = header && nv ? `<div class="wb" style="color:${cm}">${wc === "tema" ? `<b style="background:${accent};color:${bg}">PKJ</b>` : ""}contest/main.cpp${wc === "simbolos" ? ` <span style="color:${fn}">› main › solve</span>` : ""}<span class="r">Ícaro Lira</span></div>` : "";
  // embaixo: a barra de status com o formato e os pedaços escolhidos
  const style = get("statusline_style") || "powerline";
  const barOn = full && on(nv ? "plugin_lualine" : "plugin_airline");
  const W = k => on("sl_" + k);
  const sbg = own("statusline") || bg1;
  const seg = (t, b, c) => `<b style="background:${b};color:${c}">${t}</b>`;
  const mid = `color-mix(in srgb,${accent} 30%,${bg})`;
  const statusbar = () => {
    if (!barOn) return lvl >= 1 && full ? `<div class="sb plain" style="color:${cm}">-- NORMAL --</div>`
      : lvl >= 1 ? `<div class="sb plain" style="color:${cm}">main.cpp<span class="r">4,12</span></div>` : `<div class="sb plain" style="color:${cm}">"main.cpp" 6L</div>`;
    const left = [], center = [], right = [];
    if (W("mode")) left.push(seg("NORMAL", accent, bg));
    const b = [W("project") && "contest", W("branch") && (icons ? " main" : "git:main"), W("diff") && "+3 ~1"].filter(Boolean);
    if (b.length) left.push(seg(b.join(" "), mid, fg));
    if (!nv && W("theme")) center.push("[PKJ] PKJ Master");
    if (W("file")) center.push("main.cpp");
    if (W("diagnostics")) center.push(`<span style="color:${own("error") || pick("red")}">E:1</span> <span style="color:${own("warn") || pick("amber", "orange")}">W:2</span>`);
    if (W("macro")) center.push(`<span style="color:#e05561;font-weight:700">gravando @q</span>`);
    const x = [W("toggles") && "[AC:ON]", nv && W("lsp") && "clangd", W("encoding") && "utf-8 unix", W("filetype") && "cpp"].filter(Boolean);
    if (x.length) right.push(`<span class="dim">${x.join(" ")}</span>`);
    if (W("progress")) right.push(seg("70%", mid, fg));
    const z = [W("location") && "4:12", W("clock") && "21:07", !nv && "Ícaro Lira"].filter(Boolean);
    if (z.length) right.push(seg(z.join(" ‹ "), accent, bg));
    return `<div class="sb st-${style}" style="background:${sbg};color:${fg}">${left.join("")}<span class="mid">${center.join(" › ")}</span><span class="r">${right.join("")}</span></div>`;
  };
  const pbg = own("popup") || bg1;
  const pop = lvl >= 3 && !writing && layout !== "zen" ? `<div class="pp" style="background:${pbg};color:${fg};${nv && get("float_border") !== "none" ? `outline:1px ${get("float_border") === "double" ? "double" : "solid"} ${own("border") || cm};border-radius:${get("float_border") === "rounded" ? 4 : 0}px` : ""}"><span style="background:${accent};color:${bg}">solve</span><span>sort</span><span>swap</span></div>` : "";
  const cc = Number(get("colorcolumn")) > 0 ? `<i class="cc" style="left:calc(${num || rel ? 18 : 6}px + ${Number(get("colorcolumn")) / 100 * 62}%);background:${clc}"></i>` : "";
  const scroll = nv && full && on("plugin_scrollbar") ? `<div class="scb"><i style="top:30%;background:${cm}"></i>${on("scrollbar_diagnostics") ? `<i style="top:55%;background:${pick("red")}"></i>` : ""}${on("scrollbar_git") ? `<i style="top:70%;background:${pick("green")}"></i>` : ""}</div>` : "";
  const glass = on("transparent");
  const perWin = nv && barOn && get("statusline_global") === false;
  const border = own("border") || bg1;
  // layouts: Estudo põe o enunciado ao lado; IDE e Estudo, um terminal embaixo
  const study = layout === "estudo" && full ? `<div class="en" style="border-color:${border};color:${fg}"><b style="color:${fn}"># Enunciado</b><span>Dado n, imprima</span><span>a soma de 1..n.</span></div>` : "";
  const term = (layout === "ide" || layout === "estudo") && full ? `<div class="tm" style="border-color:${border};color:${cm}">$ g++ main.cpp && ./a.out &lt; input.txt</div>` : "";
  const zen = layout === "zen" && full;
  const editor = perWin
    ? `<div class="ed split"><div>${cc}${rows}${statusbar()}</div><div style="border-color:${border}">${rows}${statusbar()}</div></div>`
    : `<div class="ed ${zen ? "zen" : ""}">${cc}${rows}${pop}${scroll}</div>`;
  const body = `<div class="bd">${treeRight || treeFloat ? "" : tree}${study}${editor}${treeRight || treeFloat ? tree : ""}</div>`;
  return `<div class="ep ${big ? "big" : ""} ${glass ? "glass-bg" : ""}" style="${glass ? "" : `background:${lvl >= 1 ? bg : "#111"};`}color:${lvl >= 1 ? fg : "#ccc"}">${zen ? "" : tabs + win}${body}${term}${perWin || zen ? "" : statusbar()}</div>`;
}

export function presetsHTML(m) {
  const ps = m.presets || [];
  if (!ps.length) return "";
  if (!PREV[m.id + ".colorscheme"] && m.options.some(o => o.key === "colorscheme" && o.has_preview)) previews(m.id, "colorscheme").then(() => { if (S.VIEW === "custom") render(); });
  const oldSchool = ps.some(p => p.module && enabled(p.module));
  const ed = isEditor(m);
  const groups = PRESET_GROUPS.map(([g, title, sub]) => {
    if (!ed) [title, sub] = OTHER_GROUPS[g];
    const list = ps.filter(p => groupOf(p) === g);
    if (!list.length) return "";
    const match = list.map(p => presetMatches(m, p));
    // Old School vale por cima de tudo do grupo de recursos.
    let best = oldSchool && g === "recursos" ? list.findIndex(p => p.module) : -1;
    if (best < 0) match.forEach((ok, i) => { if (ok && (best < 0 || Object.keys(list[i].options || {}).length > Object.keys(list[best].options || {}).length)) best = i; });
    const dim = oldSchool && g !== "recursos";
    const cards = list.map((p, i) => `<button class="ps-card ${i === best && !dim ? "on" : ""}" data-preset="${esc(p.id)}" aria-pressed="${i === best}" ${dim ? "disabled" : ""}>
        ${ed ? editorPreview(m, p) : ""}
        <div class="ps-top"><span class="ps-ic">${pIcon(p.icon)}</span><b>${esc(p.name)}</b>${i === best && !dim ? `<span class="tag ok">ativo</span>` : ""}</div>
        ${p.tag ? `<small class="ps-tag">${esc(p.tag)}</small>` : ""}
        <p>${esc(p.description)}</p>
        ${p.includes && p.includes.length ? `<ul>${p.includes.map(x => `<li>${esc(x)}</li>`).join("")}</ul>` : ""}
      </button>`).join("");
    const note = dim ? `<span class="tag">o Vim clássico usa o visual da época</span>` : best < 0 ? `<span class="tag warn">personalizado</span>` : "";
    return `<div class="ps-group ${dim ? "dim" : ""}"><h4>${esc(title)} <span class="mut">· ${esc(sub)}</span> ${note}</h4><div class="ps-grid">${cards}</div></div>`;
  }).join("");
  const alias = (m.id === "vim" || m.id === "nvim") && S.ALIAS && S.ALIAS.length ? `<div class="ps-alias"><b>Seu <code>vim</code> abre o Neovim.</b> ${S.ALIAS.map(h => `<code>${esc(h.file.replace(/^\/home\/[^/]+/, "~"))}</code> linha ${h.line}: <code>${esc(h.text)}</code>`).join("; ")}. Por isso ${m.id === "vim" ? "os estilos do Vim não valem" : "os estilos do Neovim aparecem também no comando vim"}. <button class="btn sm" data-fixalias>Desativar o apelido</button></div>` : "";
  return `<section class="ps glass" aria-label="Estilos de ${esc(m.name)}">
    ${alias}
    <div class="ps-head"><h3>Estilos</h3><p class="mut">${ed ? `Um clique troca o perfil inteiro. Os plugins continuam instalados, então voltar é instantâneo. Vale ao reabrir o ${esc(m.name)}.` : "Um clique troca várias opções de uma vez; o resto fica como está, e dá para ajustar cada uma logo abaixo. Volta pelo Histórico."}</p></div>
    ${groups}</section>`;
}
export async function fixAlias() {
  let log;
  try { log = await call("fix_vim_alias"); } catch (e) { return fail(e); }
  S.ALIAS = [];
  render();
  toast(log.length ? `Apelido desativado (${log.length} linha${log.length > 1 ? "s" : ""}, com backup). Abra um terminal novo: agora vim é o Vim.` : "Nada para desativar.");
}
export async function applyPreset(modId, presetId) {
  const m = modInfo(modId), p = (m.presets || []).find(x => x.id === presetId);
  let target;
  try { target = await call("apply_preset", { module: modId, preset: presetId }); }
  catch (e) { return fail(e); }
  await reload();
  toast(`Estilo “${p ? p.name : presetId}” aplicado no ${m ? m.name : modId}. Reabra o editor para ver.`);
  if (row(target)?.installed) runSync(target, { quiet: true });
  else toast(`${target}: será instalado na próxima sincronização.`);
}
