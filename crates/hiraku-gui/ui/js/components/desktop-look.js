// Personalizar › "Área de trabalho": tema, cor de destaque, ícones, cursor, papel de
// parede, fontes e animações do GNOME ou do KDE Plasma. Muda na hora, direto no
// sistema; cada mudança vai para o Histórico com Desfazer.
import { reload } from "../core/app.js";
import { call } from "../core/backend.js";
import { $, esc } from "../core/dom.js";
import { S } from "../core/state.js";
import { icon, logo } from "../core/icons.js";
import { fail, toast } from "../core/util.js";

export const DESKTOP = "__desktop";
let OV = null;

/** Lê de novo na próxima vez (depois de um Desfazer no Histórico). */
export function forgetDesktop() { OV = null; }

export async function loadDesktop(force = false) {
  if (OV && !force) return;
  try { OV = await call("desktop_overview"); } catch (e) { OV = { settings: [], fonts: [], label: "?", note: String(e) }; }
}

const ACCENT = { blue: "#3584e4", teal: "#2190a4", green: "#3a944a", yellow: "#c88800", orange: "#ed5b00", red: "#e62d42", pink: "#d56199", purple: "#9141ac", slate: "#6f8396" };
const base = p => p.split("/").pop();

/** O controle de uma configuração (também usado em Sistema › Dispositivos). */
export function control(d) {
  const cur = d.choices.find(c => c.value === d.value);
  if (d.kind === "layouts") {
    const on = d.value ? d.value.split(",") : [];
    const name = v => d.choices.find(c => c.value === v)?.label || v;
    return `<div class="dk-lay">${on.map((v, i) => `<span class="tag ${i ? "" : "acc"}">${esc(name(v))}${i ? `<button class="dk-lx" data-dklay="${esc(d.id)}" data-op="first" data-lv="${esc(v)}" title="Usar como padrão">${icon("arrow-up")}</button>` : ""}${on.length > 1 ? `<button class="dk-lx" data-dklay="${esc(d.id)}" data-op="rm" data-lv="${esc(v)}" aria-label="Tirar ${esc(name(v))}">${icon("x")}</button>` : ""}</span>`).join("")}
      <select class="field dk-ladd" data-dklayadd="${esc(d.id)}" aria-label="Adicionar layout"><option value="">Adicionar…</option>${d.choices.filter(c => !on.includes(c.value)).map(c => `<option value="${esc(c.value)}">${esc(c.label)}</option>`).join("")}</select></div>`;
  }
  if (d.kind === "bool") return `<label class="sw"><input type="checkbox" data-dk="${esc(d.id)}" ${d.value === "true" ? "checked" : ""} aria-label="${esc(d.label)}"><i></i></label>`;
  if (d.id === "accent_color") {
    return `<div class="dk-accent" role="radiogroup" aria-label="${esc(d.label)}">${d.choices.map(c => `<button class="${c.value === d.value ? "on" : ""}" role="radio" aria-checked="${c.value === d.value}" data-dkseg="${esc(d.id)}" data-val="${esc(c.value)}" title="${esc(c.label)}" style="--c:${ACCENT[c.value] || "#888"}"></button>`).join("")}</div>`;
  }
  if (d.kind === "choice" && d.choices.length <= 4) {
    return `<div class="seg">${!cur && d.value ? `<button class="on" disabled title="o valor de agora não está entre as opções">${esc(d.value)}</button>` : ""}${d.choices.map(c => `<button class="${c.value === d.value ? "on" : ""}" data-dkseg="${esc(d.id)}" data-val="${esc(c.value)}">${esc(c.label)}</button>`).join("")}</div>`;
  }
  if (d.kind === "choice") {
    const extra = !cur && d.value ? `<option value="${esc(d.value)}" selected>${esc(d.value)} (atual)</option>` : "";
    return `<select class="field" data-dk="${esc(d.id)}" aria-label="${esc(d.label)}">${extra}${d.choices.map(c => `<option value="${esc(c.value)}" ${c.value === d.value ? "selected" : ""}>${esc(c.label)}</option>`).join("")}</select>`;
  }
  if (d.kind === "font") {
    return `<div class="dk-in"><input class="field" id="dkv-${esc(d.id)}" list="dk-fonts" value="${esc(d.value)}" aria-label="${esc(d.label)}" spellcheck="false"><button class="hx-btn ghost sm" data-dkapply="${esc(d.id)}">Aplicar</button></div>`;
  }
  if (d.kind === "image") {
    const opts = d.choices.map(c => `<option value="${esc(c.value)}" ${c.value === d.value ? "selected" : ""}>${esc(c.label)}</option>`).join("");
    return `<div class="dk-img"><select class="field" data-dk="${esc(d.id)}" aria-label="${esc(d.label)}">${cur ? "" : `<option value="" selected>${esc(d.value ? base(d.value) : "—")} (atual)</option>`}${opts}</select>
      <div class="dk-in"><input class="field" id="dkv-${esc(d.id)}" placeholder="ou o caminho de uma imagem: /home/…/foto.jpg" aria-label="Caminho da imagem" spellcheck="false"><button class="hx-btn ghost sm" data-dkapply="${esc(d.id)}">Usar</button></div></div>`;
  }
  return `<code>${esc(d.value)}</code>`;
}

export function desktopHTML() {
  if (!OV) {
    loadDesktop().then(() => { if (S.VIEW === "custom" && S.CZ_MOD === DESKTOP) { const el = $("#cz-desktop"); if (el) el.outerHTML = desktopHTML(); } });
    return `<section class="cz-page" id="cz-desktop"><div class="cz-sec glass"><p class="mut">Lendo a área de trabalho…</p></div></section>`;
  }
  const secs = [...new Set(OV.settings.map(d => d.section))];
  return `<section class="cz-page" id="cz-desktop">
    <header class="cz-head glass"><span class="ic-tile lg">${icon("monitor")}</span><div class="cz-title"><h2>Área de trabalho <span class="tag dk-de">${OV.desktop === "gnome" || OV.desktop === "kde" ? logo(`os:${OV.desktop}`) : ""}${esc(OV.label)}</span></h2><p class="mut">Tema, ícones, cursor, papel de parede e fontes do sistema. Muda na hora, direto na área de trabalho (não depende do sync). Cada mudança fica no Histórico, com Desfazer.</p></div></header>
    ${OV.note ? `<div class="cz-sec glass"><p class="mut" style="margin:0">${esc(OV.note)}</p></div>` : ""}
    ${secs.map(sec => `<div class="cz-sec glass"><div class="st-sec">${esc(sec)}</div>${OV.settings.filter(d => d.section === sec).map(d => `<div class="st-row dk-row"><div class="st-lbl"><b>${esc(d.label)}</b>${d.help ? `<small>${esc(d.help)}</small>` : ""}</div>${control(d)}</div>`).join("")}</div>`).join("")}
    <datalist id="dk-fonts">${(OV.fonts || []).map(f => `<option value="${esc(f)} 11">`).join("")}</datalist></section>`;
}

async function set(id, value) {
  try {
    toast(await call("desktop_set", { id, value }));
  } catch (e) { fail(e); return; } // recusado: o que foi digitado fica para corrigir
  (await import("../views/devices.js")).forgetDevices();
  await loadDesktop(true);
  await reload(); // Histórico e a tela
}

/** Cliques da área. Devolve true se tratou. */
export async function desktopClick(t) {
  const d = t.dataset;
  if (d.dkseg) { await set(d.dkseg, d.val); return true; }
  if (d.dklay) {
    const all = await currentLayouts(d.dklay);
    const next = d.op === "first" ? [d.lv, ...all.filter(x => x !== d.lv)] : all.filter(x => x !== d.lv);
    await set(d.dklay, next.join(",")); return true;
  }
  if (d.dkapply) {
    const v = ($(`#dkv-${d.dkapply}`)?.value || "").trim();
    if (!v) { toast("Escreva o valor primeiro"); return true; }
    await set(d.dkapply, v); return true;
  }
  return false;
}
/** Mudanças (selects e interruptores). */
async function currentLayouts(id) {
  const all = [...(OV?.settings || []), ...((await import("../views/devices.js")).deviceSettings())];
  return (all.find(s => s.id === id)?.value || "").split(",").filter(Boolean);
}

export async function desktopChange(el) {
  if (el.dataset.dklayadd) {
    if (!el.value) return;
    await set(el.dataset.dklayadd, [...(await currentLayouts(el.dataset.dklayadd)), el.value].join(","));
    return;
  }
  const id = el.dataset.dk;
  const value = el.type === "checkbox" ? String(el.checked) : el.value;
  if (!value) return;
  await set(id, value);
}
