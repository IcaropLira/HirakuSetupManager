// Página Personalizar: categorias, seções e um programa por vez.
import { DISC, discoverHTML, discoverMods } from "../components/discover.js";
import { GLOBAL, globalHTML } from "../components/global-look.js";
import { DESKTOP, desktopHTML } from "../components/desktop-look.js";
import { icon } from "../core/icons.js";
import { changedCount, customMods, optionRow, sectionsOf, specLabel } from "../components/options.js";
import { editorPreview, pIcon, presetsHTML, STYLE } from "../components/presets.js";
import { tile } from "../core/consts.js";
import { esc } from "../core/dom.js";
import { S, UI } from "../core/state.js";
import { enabled, optValue, sortedSpecs } from "../core/util.js";
import { TAGS, tagsOf } from "./modules.js";

// ------------------------------------------------------------------ áreas do Personalizar
// Seções agrupadas por categoria: primeiro escolhe "o quê" (Visual, Layout, Edição...),
// depois a parte da tela/comportamento. Seção sem categoria fica em "Outros".
export const SEC_CAT = {
  "Tema e cores": "Visual", "Criador de tema": "Visual", "Barra de status": "Visual", "Abas e topo": "Visual",
  "Margem": "Visual", "Cursor e rolagem": "Visual", "Indentação": "Visual", "Janelas e popups": "Visual", "Extras visuais": "Visual",
  "Layouts": "Layout", "Explorador": "Layout",
  "Edição": "Edição", "Copiar, recortar e colar": "Edição", "Busca": "Edição", "Templates": "Edição",
  "Atalhos": "Atalhos", "Teclas de função": "Atalhos",
  "Central": "Recursos", "Plugins": "Recursos", [DISC]: "Recursos",
  "Avançado": "Avançado",
  "Cores e fundo": "Visual", "Fonte": "Visual", "Janela": "Visual", "Cursor": "Visual", "Abas": "Visual",
  "Visual": "Visual", "Boas-vindas": "Visual", "Aparência": "Visual", "Uso": "Recursos", "Geral": "Recursos",
};
export const CAT_ORDER = ["Visual", "Layout", "Edição", "Atalhos", "Recursos", "Avançado", "Outros"];
export const CAT_ICON = { Visual: "drop", Layout: "split", "Edição": "pen", Atalhos: "bolt", Recursos: "cube", "Avançado": "terminal", Outros: "sparkle" };
export const SEC_INFO = {
  "Tema e cores": "O colorscheme, o fundo e os ícones.",
  "Criador de tema": "Troque cores específicas por cima do tema escolhido. Vazio = a cor do próprio tema; vale também quando você troca de tema com F1.",
  "Barra de status": "A barra de baixo: o formato e cada pedaço (widget) que aparece nela.",
  "Abas e topo": "O que fica em cima do código: o header e as abas dos arquivos abertos.",
  "Margem": "A coluna da esquerda: números, sinais (erros e git) e dobras.",
  "Cursor e rolagem": "Como o cursor aparece e como a tela rola.",
  "Indentação": "Guias de indentação, parênteses coloridos e caracteres invisíveis.",
  "Janelas e popups": "Bordas das janelas flutuantes, a linha de comando e as notificações.",
  "Extras visuais": "Destaques pequenos no código.",
  "Layouts": "Como as janelas se organizam ao abrir. Com o editor aberto, :Layout ide | estudo | zen | normal troca na hora.",
  "Explorador": "A árvore de arquivos (F2 abre e fecha).",
  "Cores e fundo": "Paleta, transparência e imagem de fundo do terminal.",
  "Fonte": "A fonte, o tamanho e as ligaduras.",
  "Janela": "Espaçamento, barra de título e bordas entre painéis.",
  "Cursor": "O cursor do terminal (fora do Vim/Neovim).",
  "Abas": "A barra de abas do kitty.",
};
export const catOf = sec => SEC_CAT[sec] || "Outros";

// Filtro "Para" do rail (mesmas designações da página Módulos).
function railFilter(mods) {
  const tags = Object.keys(TAGS).filter(t => mods.some(m => tagsOf(m).has(t)));
  if (mods.length < 8 || !tags.length) return "";
  return `<label class="cz-for"><span>Para</span><select class="txt" id="czfor" aria-label="Mostrar só os programas de">
    <option value="">Todos (${mods.length})</option>${tags.map(t => `<option value="${t}" ${S.CZ_TAG === t ? "selected" : ""}>${esc(TAGS[t][0])} (${mods.filter(m => tagsOf(m).has(t)).length})</option>`).join("")}</select></label>`;
}
const railMods = mods => S.CZ_TAG ? mods.filter(m => tagsOf(m).has(S.CZ_TAG)) : mods;

function railHTML(mods) {
  return railFilter(mods) + railMods(mods).map(x => {
    const n = changedCount(x);
    return `<button class="cz-item ${x.id === S.CZ_MOD ? "on" : ""}" data-czmod="${x.id}">${tile(x, "sm")}<span><b>${esc(x.name)}</b><small>${x.options.length} opções${n ? ` · <em>${n} alterada${n > 1 ? "s" : ""}</em>` : ""}</small></span></button>`;
  }).join("");
}

export function viewCustom() {
  const mods = customMods();
  if (!mods.length) return `<div class="hx-wrap one"><div class="hx-panel mut">Nenhum módulo com opções.</div></div>`;
  if (S.CZ_TAG && !railMods(mods).length) S.CZ_TAG = "";
  if (S.CZ_MOD !== GLOBAL && S.CZ_MOD !== DESKTOP && !railMods(mods).some(m => m.id === S.CZ_MOD)) S.CZ_MOD = railMods(mods)[0].id;
  const globalItem = `<button class="cz-item gl-item ${S.CZ_MOD === GLOBAL ? "on" : ""}" data-czmod="${GLOBAL}"><span class="ic-tile sm">${icon("layers")}</span><span><b>Tudo junto</b><small>tema, fonte e ícones</small></span></button>`
    + `<button class="cz-item gl-item ${S.CZ_MOD === DESKTOP ? "on" : ""}" data-czmod="${DESKTOP}"><span class="ic-tile sm">${icon("monitor")}</span><span><b>Área de trabalho</b><small>tema do sistema, papel de parede</small></span></button>`;
  if (S.CZ_MOD === GLOBAL || S.CZ_MOD === DESKTOP) {
    return `<div class="hx-wrap one"><div class="cz"><aside class="cz-rail glass" aria-label="Programas">
      <div class="cz-live"><label class="sw"><input type="checkbox" id="live" ${UI.live ? "checked" : ""}><i></i></label><span>Aplicar ao vivo</span></div>
      ${globalItem}${railHTML(mods)}</aside>${S.CZ_MOD === GLOBAL ? globalHTML() : desktopHTML()}</div></div>`;
  }
  const m = mods.find(x => x.id === S.CZ_MOD);
  const rail = globalItem + railHTML(mods);
  const specs = sortedSpecs([m]);
  const dmods = discoverMods(m.id);
  const dopts = specs.filter(s => s.section === DISC);
  const hasPresets = (m.presets || []).length > 0;
  const secs = sectionsOf(specs).filter(x => x !== DISC && !(hasPresets && x === STYLE));
  if (dmods.length || dopts.length) secs.push(DISC);
  if (!secs.includes(S.CZ_SEC[m.id])) S.CZ_SEC[m.id] = secs[0];
  const q = S.CZ_Q.trim().toLowerCase();
  const shown = q
    ? specs.filter(s => (specLabel(s) + " " + s.key + " " + (s.description || "")).toLowerCase().includes(q))
    : specs.filter(s => (s.section || "") === S.CZ_SEC[m.id]);
  const presets = q ? "" : presetsHTML(m);
  const changedIn = sec => specs.filter(s => (s.section || "") === sec && optValue(s, S.SNAP.settings) !== s.default).length
    + (sec === DISC ? dmods.filter(x => enabled(x.id)).length : 0);
  // com seções de 2+ categorias: primeiro a categoria, depois as seções dela
  const cats = CAT_ORDER.filter(c => secs.some(x => catOf(x) === c));
  const twoLevel = cats.length > 1;
  S.CZ_CAT[m.id] = catOf(S.CZ_SEC[m.id]);
  const shownSecs = twoLevel ? secs.filter(x => catOf(x) === S.CZ_CAT[m.id]) : secs;
  const catBar = twoLevel && !q ? `<div class="cz-cats" role="tablist" aria-label="Áreas">${cats.map(c => {
    const n = secs.filter(x => catOf(x) === c).reduce((a, x) => a + changedIn(x), 0);
    return `<button role="tab" class="${c === S.CZ_CAT[m.id] ? "on" : ""}" data-czcat="${esc(c)}">${pIcon(CAT_ICON[c])}<span>${esc(c)}</span>${n ? `<i>${n}</i>` : ""}</button>`;
  }).join("")}</div>` : "";
  const tabs = shownSecs.length > 1 && !q ? `<div class="cz-tabs" role="tablist">${shownSecs.map(sec => {
    const n = changedIn(sec);
    return `<button role="tab" class="${sec === S.CZ_SEC[m.id] ? "on" : ""} ${sec === DISC ? "disc" : ""}" data-czsec="${esc(sec)}">${sec === DISC ? icon("sparkles") + " " : ""}${esc(sec || "Geral")}${n ? `<i>${n}</i>` : ""}</button>`;
  }).join("")}</div>` : "";
  const info = !q && SEC_INFO[S.CZ_SEC[m.id]] ? `<p class="cz-info mut">${esc(SEC_INFO[S.CZ_SEC[m.id]])}</p>` : "";
  // Vim/Neovim: prévia ao vivo nas áreas visuais (muda junto com as opções)
  const live = (m.id === "vim" || m.id === "nvim") && !q && ["Visual", "Layout"].includes(catOf(S.CZ_SEC[m.id]))
    ? `<div class="ed-live"><div data-edprev="${m.id}">${editorPreview(m, null, true)}</div><small class="mut">Prévia com as suas opções agora.</small></div>` : "";
  const hasTerm = m.options.some(o => o.key === "palette") && m.options.some(o => o.key === "opacity");
  const liveTag = ["vim", "nvim", "tmux", "kitty"].includes(m.id) ? `<span class="tag acc" title="O programa aberto percebe a mudança e reaplica sozinho">aplica com ele aberto</span>` : "";
  const off = !enabled(m.id) ? `<span class="tag">desabilitado no sync</span>` : "";
  const body = !q && S.CZ_SEC[m.id] === DISC ? discoverHTML(m, dopts, dmods)
    : shown.length ? shown.map(s => optionRow(s, S.SNAP.settings)).join("")
    : `<div class="mut" style="padding:18px 0">Nenhuma opção com “${esc(S.CZ_Q)}”.</div>`;
  return `<div class="hx-wrap one"><div class="cz">
    <aside class="cz-rail glass" aria-label="Programas">
      <div class="cz-live"><label class="sw"><input type="checkbox" id="live" ${UI.live ? "checked" : ""}><i></i></label><span>Aplicar ao vivo</span></div>
      ${!UI.live && enabled(m.id) ? `<button class="hx-btn sm cz-review" data-review="${m.id}">Revisar e aplicar</button>` : ""}
      ${rail}</aside>
    <section class="cz-page">
      <header class="cz-head glass">${tile(m, "lg")}<div class="cz-title"><h2>${esc(m.name)}</h2><p class="mut">${esc(m.description)}</p><div class="cz-tags">${liveTag}${off}</div></div>
        <input class="txt cz-search" id="czq" type="search" placeholder="Buscar em ${esc(m.name)}…" value="${esc(S.CZ_Q)}"></header>
      ${presets}
      ${catBar}
      ${tabs}
      <div class="cz-sec glass" id="cz-${m.id}">
        ${info}${live}
        ${hasTerm && (!q && (S.CZ_SEC[m.id] || "") === secs[0]) ? `<div class="termwrap"><div class="term" data-term="${m.id}"></div></div>` : ""}
        ${q ? `<div class="st-sec">Resultados em ${esc(m.name)}</div>` : ""}${body}
      </div>
    </section></div></div>`;
}
