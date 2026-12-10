// Página Módulos.
import { applogo, STATUS, tile } from "../core/consts.js";
import { esc } from "../core/dom.js";
import { S } from "../core/state.js";
import { catalog, enabled, row } from "../core/util.js";

export function viewModules() {
  const mods = catalog().filter(m => m.supported || enabled(m.id));
  const filt = { all: () => true, on: m => enabled(m.id), off: m => !enabled(m.id), inst: m => !!row(m.id)?.installed }[S.MOD_FILTER];
  const rep = S.SNAP.report ? Object.fromEntries(S.SNAP.report.modules.map(m => [m.id, m])) : {};
  const cards = mods.filter(filt).map(m => {
    const r = row(m.id) || {}, on = enabled(m.id), last = rep[m.id];
    const st = last ? STATUS[last.status] : null;
    const opts = m.options.length ? `<button class="hx-btn ghost sm" data-goto="${m.id}">Opções</button>` : "";
    return `<article class="pj-card ${on ? "on" : ""} ${m.supported ? "" : "off"}">
      <label class="sw pj-sw" title="${on ? "Desabilitar" : "Habilitar"} no sync"><input type="checkbox" data-toggle="${m.id}" ${on ? "checked" : ""} ${m.supported ? "" : "disabled"}><i></i></label>
      <div class="pj-top">${tile(m)}<div class="pj-main"><b>${esc(m.name)}</b><small>${m.requires.length ? "usa " + esc(m.requires.join(", ")) : esc(m.id)}</small></div></div>
      <div class="pj-desc">${esc(m.description)}</div>
      <div class="pj-path">${r.installed ? `<b>${esc(r.installed)}</b>` : "não instalado"}${r.pin ? ` · <span class="tag acc">fixado ${esc(r.pin)}</span>` : ""}${st ? ` · <span title="${esc(last.error || last.detail || "")}">${st[0]} ${st[2]}</span>` : ""}</div>
      <div class="pj-act">${opts}<button class="hx-btn ghost sm" data-pin="${m.id}">${r.pin ? "Mudar versão fixada" : "Fixar versão"}</button>${on ? `<button class="hx-btn ghost sm" data-review="${m.id}">O que muda?</button>` : ""}${on && r.installed ? `<button class="hx-btn ghost sm" data-apply="${m.id}">Aplicar agora</button>` : ""}${r.installed ? `<button class="hx-btn ghost sm danger" data-uninstall="${m.id}">Desinstalar</button>` : ""}</div></article>`;
  }).join("");
  const chip = (k, t) => `<button class="chip ${S.MOD_FILTER === k ? "on" : ""}" data-filter="${k}">${t}</button>`;
  return `<div class="hx-wrap one"><div class="hx-main">
    <section class="hx-hero sm"><div class="hx-logo">${applogo()}</div><div class="hx-hmain"><h2>Módulos</h2><p class="mut">Ligue o que o hiraku deve instalar e manter em dia. Desligar só para de manter em dia; para tirar de vez, use Desinstalar.</p></div></section>
    <div class="hx-sec">Seus módulos <span class="n">${S.SNAP.settings.modules.length}/${mods.length}</span></div>
    <div class="bar">${chip("all", "Todos")}${chip("on", "Habilitados")}${chip("off", "Desligados")}${chip("inst", "Instalados")}</div>
    <div class="pj-grid">${cards || '<div class="hx-panel mut">Nada aqui com esse filtro.</div>'}</div></div></div>`;
}
