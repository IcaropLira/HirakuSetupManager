// Aba Descobrir de cada programa.
import { specLabel } from "./options.js";
import { tile } from "../core/consts.js";
import { esc } from "../core/dom.js";
import { S } from "../core/state.js";
import { catalog, enabled, optValue, row } from "../core/util.js";

// ------------------------------------------------------------------ Descobrir
// Cada programa tem uma aba com extras: plugins (opções da seção "Descobrir", que
// começam desligadas) e programas do registry marcados com `discover = [<id>]`.
export const DISC = "Descobrir";
export const discoverMods = id => catalog().filter(x => x.supported && (x.discover || []).includes(id));
export const linkBtn = url => url ? `<button class="dc-link" data-link="${esc(url)}" title="${esc(url)}">${esc(url.replace(/^https:\/\/(github\.com\/)?/, "").replace(/\/$/, ""))} ↗</button>` : "";
export function discoverHTML(m, dopts, dmods) {
  const card = (on, head, desc, foot) => `<article class="dc-card ${on ? "on" : ""}">${head}<p>${esc(desc)}</p><div class="dc-foot">${foot}</div></article>`;
  const plugins = dopts.map(s => {
    const on = optValue(s, S.SNAP.settings) === "true";
    return card(on, `<div class="dc-top"><b>${esc(specLabel(s))}</b><label class="sw"><input type="checkbox" data-bool="${s.module}.${s.key}" ${on ? "checked" : ""}><i></i></label></div>`,
      s.description || "", linkBtn(s.link));
  }).join("");
  const tools = dmods.map(x => {
    const on = enabled(x.id), r = row(x.id), inst = r && r.installed;
    const st = inst ? `<span class="tag ok">instalado</span>` : on ? `<button class="hx-btn sm" data-install="${x.id}">Instalar agora</button>` : "";
    return card(on, `<div class="dc-top">${tile(x, "sm")}<b>${esc(x.name)}</b><label class="sw" title="${on ? "Desabilitar" : "Habilitar"} no sync"><input type="checkbox" data-toggle="${x.id}" ${on ? "checked" : ""}><i></i></label></div>`,
      x.description, `${st}${linkBtn(x.homepage)}`);
  }).join("");
  return `<p class="dc-intro mut">Extras que combinam com o ${esc(m.name)}. Ligue e o hiraku baixa e configura; desligar não apaga nada.</p>
    ${plugins ? `<div class="dc-sub">Plugins</div><div class="dc-grid">${plugins}</div>` : ""}
    ${tools ? `<div class="dc-sub">Programas</div><div class="dc-grid">${tools}</div>` : ""}`;
}
