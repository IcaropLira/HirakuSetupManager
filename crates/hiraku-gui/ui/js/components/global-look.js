// "Tudo junto" (Personalizar): tema global (kitty, Neovim, Vim e tmux combinando de uma
// vez), a fonte com ícones do terminal e os ícones nos editores.
import { call } from "../core/backend.js";
import { $, esc } from "../core/dom.js";
import { S } from "../core/state.js";
import { icon, logo } from "../core/icons.js";
import { fail } from "../core/util.js";

export const GLOBAL = "__tudo";
let THEMES = null, FONTS = null, FILTER = "todos";

export async function loadGlobal(force = false) {
  if (THEMES && !force) return;
  try { [THEMES, FONTS] = await Promise.all([call("global_themes"), call("fonts")]); } catch (e) { THEMES = []; FONTS = []; fail(e); }
}

const sample = "fn main() { let x = 42; } //  ";

export function globalHTML() {
  if (!THEMES) {
    loadGlobal().then(() => { if (S.VIEW === "custom" && S.CZ_MOD === GLOBAL) { const el = $("#cz-global"); if (el) el.outerHTML = globalHTML(); } });
    return `<section class="cz-page" id="cz-global"><div class="cz-sec glass"><p class="mut">Carregando os temas…</p></div></section>`;
  }
  const opt = (m, k, d) => S.SNAP.settings.options?.[m]?.[k] ?? d;
  const icons = opt("nvim", "nerd_font", "true") !== "false" && opt("vim", "nerd_font", "true") !== "false";
  const list = THEMES.filter(t => FILTER === "todos" || (FILTER === "claros" ? t.light : !t.light));
  const card = t => `<button class="gl-th ${t.current ? "on" : ""} ${t.tag ? "hot" : ""}" data-glth="${esc(t.id)}" style="--bg:${t.swatches[0]};--fg:${t.swatches[1]};--hl:${t.tmux[0]}">
      <span class="gl-prev"><span class="gl-line"><i style="color:${t.swatches[5]}">fn</i> <i style="color:${t.swatches[3]}">main</i>() {</span><span class="gl-line">&nbsp; <i style="color:${t.swatches[6]}">let</i> ${t.id === "indigo" ? "sassa" : "x"} = <i style="color:${t.swatches[4]}">42</i>;</span>
      <span class="gl-sw">${t.swatches.slice(2).map(c => `<i style="background:${c}"></i>`).join("")}</span><span class="gl-bar" style="background:${t.tmux[1]};color:${t.tmux[2]}"><b style="background:${t.tmux[0]}"></b>tmux</span></span>
      <span class="gl-name"><b>${esc(t.name)}</b>${t.tag ? `<span class="tag hot">★ ${esc(t.tag)}</span>` : ""}${t.current ? '<span class="tag ok">em uso</span>' : ""}</span>
      <small class="mut gl-eds"><span title="Neovim">${logo("mod:nvim")}${esc(t.nvim_name || "—")}</span><span title="Vim">${logo("mod:vim")}${esc(t.vim_name || "—")}</span></small></button>`;
  const fonts = (FONTS || []).map(f => `<div class="gl-font ${f.active ? "on" : ""}">
      <div class="gl-ftop"><b>${esc(f.family)}</b>${f.active ? '<span class="tag ok">no kitty</span>' : ""}<span class="tag ${f.installed ? "" : "warn"}">${f.installed ? "instalada" : f.enabled ? "instala no próximo sync" : "não instalada"}</span></div>
      <code class="gl-sample" style="font-family:'${esc(f.family)}',monospace">${esc(sample)}</code>
      <small class="mut">${esc(f.description)}</small>
      ${f.active ? "" : `<button class="hx-btn ghost sm" data-glfont="${esc(f.family)}">Usar no terminal</button>`}</div>`).join("");
  return `<section class="cz-page" id="cz-global">
    <header class="cz-head glass"><span class="ic-tile lg">${icon("layers")}</span><div class="cz-title"><h2>Tudo junto</h2><p class="mut">Um clique deixa o kitty, o Neovim, o Vim e o tmux com as mesmas cores, e escolhe a fonte com ícones. Cada coisa continua ajustável no programa dela; tudo isso fica no Histórico.</p></div></header>
    <div class="cz-sec glass">
      <div class="gl-head"><div class="st-sec">Tema global</div><div class="seg">${[["todos", "Todos"], ["escuros", "Escuros"], ["claros", "Claros"]].map(([k, t]) => `<button class="${FILTER === k ? "on" : ""}" data-glfilter="${k}">${t}</button>`).join("")}</div></div>
      <p class="cz-info mut">Parte da paleta do kitty; para o Neovim e o Vim escolhe o tema de cores mais parecidas, e o tmux pega o destaque e o fundo da paleta.</p>
      <div class="gl-grid">${list.map(card).join("")}</div>
    </div>
    <div class="cz-sec glass">
      <div class="st-sec">Fonte com ícones (Nerd Font)</div>
      <p class="cz-info mut">Os ícones de arquivos, git e da barra dos editores precisam de uma Nerd Font no terminal. A fonte escolhida é instalada no sync se ainda não estiver.</p>
      <div class="gl-fonts">${fonts || '<p class="mut">Nenhuma Nerd Font no registry.</p>'}</div>
      <div class="st-row"><div class="st-lbl"><b>Ícones nos editores</b><small>Ícones de arquivo, git e da barra no Neovim e no Vim. Desligue se o terminal não tiver uma Nerd Font (aparecem quadradinhos).</small></div><label class="sw"><input type="checkbox" id="glicons" ${icons ? "checked" : ""}><i></i></label></div>
    </div></section>`;
}

async function applied(r) {
  const { afterRestore } = await import("../views/history.js");
  await loadGlobal(true);
  await afterRestore(r);
}

/** Cliques e mudanças da área. Devolve true se tratou. */
export async function globalClick(t) {
  const d = t.dataset;
  try {
    if (d.glfilter) { FILTER = d.glfilter; const el = $("#cz-global"); if (el) el.outerHTML = globalHTML(); return true; }
    if (d.glth) { t.disabled = true; await applied(await call("apply_global_theme", { id: d.glth })); return true; }
    if (d.glfont) { t.disabled = true; await applied(await call("apply_font", { family: d.glfont })); return true; }
  } catch (e) { fail(e); t.disabled = false; return true; }
  return false;
}
export async function globalIcons(on) {
  try { await applied(await call("set_icons", { on })); } catch (e) { fail(e); }
}
