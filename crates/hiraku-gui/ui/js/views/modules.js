// Página Módulos.
import { STATUS, tile } from "../core/consts.js";
import { esc } from "../core/dom.js";
import { S } from "../core/state.js";
import { catalog, enabled, modInfo, row } from "../core/util.js";
import { icon } from "../core/icons.js";

export function viewModules() {
  const mods = catalog().filter(m => m.supported || enabled(m.id));
  const filt = { all: () => true, on: m => enabled(m.id), off: m => !enabled(m.id), inst: m => !!row(m.id)?.installed }[S.MOD_FILTER];
  const rep = S.SNAP.report ? Object.fromEntries(S.SNAP.report.modules.map(m => [m.id, m])) : {};
  const name = id => modInfo(id)?.name || id;
  const cards = mods.filter(filt).map(m => {
    const r = row(m.id) || {}, on = enabled(m.id), last = rep[m.id];
    const st = last ? STATUS[last.status] : null;
    const sub = m.requires.length ? `usa ${m.requires.map(name).join(", ")}` : "";
    const tags = [
      r.installed ? `<span class="tag ok">${icon("check")} ${r.installed === "configs" ? "configs aplicadas" : esc(r.installed)}</span>` : `<span class="tag">não instalado</span>`,
      r.pin ? `<span class="tag acc">${icon("pin")} fixado ${esc(r.pin)}</span>` : "",
      st && last.status === "failed" ? `<span class="tag warn" title="${esc(last.error || "")}">${icon("triangle-alert")} falhou no último sync</span>` : "",
    ].join("");
    const main = [
      m.options.length ? `<button class="hx-btn ghost sm" data-goto="${m.id}">${icon("sliders-horizontal")} Opções</button>` : "",
      on && r.installed ? `<button class="hx-btn ghost sm" data-apply="${m.id}">${icon("refresh-cw")} Aplicar agora</button>` : "",
    ].join("");
    const more = [
      on ? `<button data-review="${m.id}">${icon("eye")} O que muda?</button>` : "",
      `<button data-pin="${m.id}">${icon("pin")} ${r.pin ? "Mudar versão fixada" : "Fixar versão"}</button>`,
      r.installed ? `<button class="danger" data-uninstall="${m.id}">${icon("trash-2")} Desinstalar</button>` : "",
    ].join("");
    return `<article class="pj-card ${on ? "on" : ""} ${m.supported ? "" : "off"}">
      <label class="sw pj-sw" title="${on ? "Desabilitar" : "Habilitar"} no sync"><input type="checkbox" data-toggle="${m.id}" ${on ? "checked" : ""} ${m.supported ? "" : "disabled"} aria-label="${on ? "Desabilitar" : "Habilitar"} ${esc(m.name)}"><i></i></label>
      <div class="pj-top">${tile(m)}<div class="pj-main"><b>${esc(m.name)}</b>${sub ? `<small>${esc(sub)}</small>` : ""}</div></div>
      <div class="pj-desc">${esc(m.description)}</div>
      <div class="pj-tags">${tags}</div>
      <div class="pj-foot">${main ? `<div class="pj-act">${main}</div>` : ""}<div class="lnk-row">${more}</div></div></article>`;
  }).join("");
  const chip = (k, t) => `<button class="chip ${S.MOD_FILTER === k ? "on" : ""}" data-filter="${k}">${t}</button>`;
  return `<div class="hx-wrap one"><div class="hx-main">
    <section class="hx-hero sm"><div class="hx-hmain"><h2>Módulos</h2><p class="mut">Ligue o que o hiraku deve instalar e manter em dia. Desligar só para de manter em dia; para tirar de vez, use Desinstalar.</p></div></section>
    <div class="hx-sec">Seus módulos <span class="n">${S.SNAP.settings.modules.length}/${mods.length}</span></div>
    <div class="bar">${chip("all", "Todos")}${chip("on", "Habilitados")}${chip("off", "Desligados")}${chip("inst", "Instalados")}</div>
    <div class="pj-grid">${cards || '<div class="hx-panel mut">Nada aqui com esse filtro.</div>'}</div></div></div>`;
}
