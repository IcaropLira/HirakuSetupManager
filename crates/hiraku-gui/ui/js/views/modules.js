// Página Módulos.
import { STATUS, tile } from "../core/consts.js";
import { esc } from "../core/dom.js";
import { S } from "../core/state.js";
import { catalog, enabled, modInfo, row } from "../core/util.js";
import { icon, logo } from "../core/icons.js";
import { extensionsHTML } from "./extensions.js";

// Designações do filtro "Para" (vêm prontas do catálogo: as `tags` do manifest, mais o
// que se deduz do próprio programa e das abas Descobrir em que ele aparece).
export const TAGS = {
  vim: ["Vim e Neovim", "mod:nvim"], tmux: ["tmux", "mod:tmux"], kitty: ["kitty", "mod:kitty"], terminal: ["Terminal", "ui:terminal"],
  shell: ["Shell", "mod:shell"], git: ["Git", "mod:lazygit"], arquivos: ["Arquivos", "ui:folder"], fonte: ["Fontes", "ui:type"],
  tema: ["Temas", "ui:palette"], dev: ["Desenvolvimento", "ui:code"],
};
export const tagsOf = m => new Set(m.tags || []);
const norm = s => String(s || "").normalize("NFD").replace(/[\u0300-\u036f]/g, "").toLowerCase();

export function viewModules() {
  const mods = catalog().filter(m => m.supported || enabled(m.id));
  const st = { all: () => true, on: m => enabled(m.id), off: m => !enabled(m.id), inst: m => !!row(m.id)?.installed }[S.MOD_FILTER];
  const q = norm(S.MOD_Q).trim();
  const byTag = m => !S.MOD_TAG || tagsOf(m).has(S.MOD_TAG);
  const byQ = m => !q || norm(`${m.id} ${m.name} ${m.description} ${[...tagsOf(m)].map(t => TAGS[t]?.[0] || t).join(" ")}`).includes(q);
  const filt = m => st(m) && byTag(m) && byQ(m);
  const rep = S.SNAP.report ? Object.fromEntries(S.SNAP.report.modules.map(m => [m.id, m])) : {};
  const name = id => modInfo(id)?.name || id;
  const cards = mods.filter(filt).map(m => {
    const r = row(m.id) || {}, on = enabled(m.id), last = rep[m.id];
    const st = last ? STATUS[last.status] : null;
    const sub = m.requires.length ? `usa ${m.requires.map(name).join(", ")}` : "";
    const tags = [
      r.installed ? `<span class="tag ok">${icon("check")} ${r.installed === "configs" ? "configs aplicadas" : esc(r.installed)}</span>` : `<span class="tag">não instalado</span>`,
      r.pin ? `<span class="tag acc">${icon("pin")} fixado ${esc(r.pin)}</span>` : "",
      m.local ? `<span class="tag" title="Não é do registry oficial: veja Extensões locais, no fim da página">${icon("puzzle")} extensão local</span>` : "",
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
      <div class="pj-for">${[...tagsOf(m)].filter(t => TAGS[t]).map(t => `<button class="pj-ft ${S.MOD_TAG === t ? "on" : ""}" data-modtag="${t}" title="Ver tudo de ${esc(TAGS[t][0])}">${esc(TAGS[t][0])}</button>`).join("")}</div>
      <div class="pj-tags">${tags}</div>
      <div class="pj-foot">${main ? `<div class="pj-act">${main}</div>` : ""}<div class="lnk-row">${more}</div></div></article>`;
  }).join("");
  const chip = (k, t) => `<button class="chip ${S.MOD_FILTER === k ? "on" : ""}" data-filter="${k}">${t}</button>`;
  const n = t => mods.filter(m => st(m) && tagsOf(m).has(t)).length;
  const tagChips = Object.entries(TAGS).filter(([t]) => n(t) || S.MOD_TAG === t).map(([t, [lab, lg]]) =>
    `<button class="chip md-tag ${S.MOD_TAG === t ? "on" : ""}" data-modtag="${S.MOD_TAG === t ? "" : t}" aria-pressed="${S.MOD_TAG === t}">${logo(lg, "ui:package")}${esc(lab)} <span class="n">${n(t)}</span></button>`).join("");
  const shown = mods.filter(filt).length, filtered = S.MOD_TAG || q || S.MOD_FILTER !== "all";
  return `<div class="hx-wrap one"><div class="hx-main">
    <section class="hx-hero sm"><div class="hx-hmain"><h2>Módulos</h2><p class="mut">Ligue o que o hiraku deve instalar e manter em dia. Desligar só para de manter em dia; para tirar de vez, use Desinstalar.</p></div></section>
    <div class="hx-sec">Seus módulos <span class="n">${S.SNAP.settings.modules.length}/${mods.length}</span></div>
    <div class="md-filters">
      <div class="md-search">${icon("search")}<input id="modq" class="txt" type="search" placeholder="Buscar por nome ou para que serve (ex.: git, fonte, vim)…" value="${esc(S.MOD_Q)}" aria-label="Buscar módulos"></div>
      <div class="bar">${chip("all", "Todos")}${chip("on", "Habilitados")}${chip("off", "Desligados")}${chip("inst", "Instalados")}</div>
      <div class="bar md-tags" role="group" aria-label="Filtrar por para que serve"><span class="md-lbl">Para</span><button class="chip ${S.MOD_TAG ? "" : "on"}" data-modtag="">Tudo</button>${tagChips}</div>
      ${filtered ? `<div class="md-count mut">${shown} de ${mods.length} módulos${S.MOD_TAG ? ` · para ${esc(TAGS[S.MOD_TAG]?.[0] || S.MOD_TAG)}` : ""}${q ? ` · com “${esc(S.MOD_Q.trim())}”` : ""} <button class="lnk" data-modclear>Limpar filtros</button></div>` : ""}
    </div>
    <div class="pj-grid md-grid">${cards || `<div class="hx-panel mut">Nenhum módulo com esses filtros. <button class="lnk" data-modclear>Limpar filtros</button></div>`}</div>
    <section class="ex-sec" aria-label="Extensões locais">${extensionsHTML()}</section></div></div>`;
}
