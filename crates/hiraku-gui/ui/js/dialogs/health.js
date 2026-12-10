// Verificar integridade.
import { closeModal, modal } from "../components/modal.js";
import { call } from "../core/backend.js";
import { tile } from "../core/consts.js";
import { $, $$, esc } from "../core/dom.js";
import { runSync } from "../core/sync.js";
import { fail, modInfo } from "../core/util.js";
import { icon } from "../core/icons.js";

// Confere se o que o app deveria ter aplicado está no disco e se o vim/nvim/PATH
// são os certos. "Reparar" = sync que grava as configs exatamente como esperadas.
export async function healthOpen() {
  const p = modal(`<div class="st-head"><h2>Verificar integridade</h2><button class="x" data-x aria-label="Fechar">${icon("x")}</button></div>
    <div class="st-pad hl"><p class="mut">Conferindo arquivos, programas e o PATH…</p><div class="pbar ind"><i></i></div></div>`, "wide");
  $$("[data-x]", p).forEach(b => b.onclick = closeModal);
  let r;
  try { r = await call("health"); } catch (e) { closeModal(); return fail(e); }
  const stIcon = l => icon(l === "ok" ? "check" : l === "warn" ? "triangle-alert" : "x");
  const row = it => `<div class="hl-it ${it.level}"><span class="hl-ic">${stIcon(it.level)}</span><div><b>${esc(it.title)}</b>${it.path ? `<code>${esc(it.path)}</code>` : ""}<small>${esc(it.detail)}</small></div></div>`;
  const mods = r.modules.map(m => {
    const bad = m.items.filter(i => i.level !== "ok"), good = m.items.filter(i => i.level === "ok");
    const st = bad.some(i => i.level === "error") ? "error" : bad.length ? "warn" : "ok";
    return `<section class="hl-mod ${st}"><header>${tile(modInfo(m.id) || { id: m.id, name: m.name }, "sm")}<b>${esc(m.name)}</b><span class="mut">${m.ok_files} arquivo(s) certo(s)${bad.length ? ` · ${bad.length} problema(s)` : ""}</span><span class="hl-ic ${st}">${stIcon(st)}</span></header>
      ${bad.map(row).join("")}${good.map(row).join("")}</section>`;
  }).join("");
  const sum = r.problems === 0 ? `<div class="hl-sum ok">✓ Tudo certo: os arquivos estão exatamente como o app manda.</div>`
    : `<div class="hl-sum">${r.problems} problema(s) encontrado(s)${r.fixable ? `; ${r.fixable} o Reparar resolve` : ""}.</div>`;
  p.innerHTML = `<div class="st-head"><h2>Verificar integridade</h2><button class="x" data-x aria-label="Fechar">${icon("x")}</button></div>
    <div class="st-pad hl">${sum}
      ${r.general.length ? `<section class="hl-mod"><header><b>Geral</b></header>${r.general.map(row).join("")}</section>` : ""}
      ${mods}
      <p class="mut small">Reparar grava de novo todos os arquivos do app exatamente como as suas opções mandam e roda os recarregamentos. O que estiver diferente (edições à mão, arquivos antigos, conflitos) vai antes para a pasta de backups do hiraku (<code>~/.local/share/hiraku/backups</code> no Linux).</p>
      <div class="hx-cta" style="justify-content:flex-end"><button class="hx-btn ghost" id="hl-again">Verificar de novo</button><button class="hx-btn" id="hl-fix" ${r.fixable ? "" : "disabled"}>Reparar${r.fixable ? ` (${r.fixable})` : ""}</button></div></div>`;
  $$("[data-x]", p).forEach(b => b.onclick = closeModal);
  $("#hl-again").onclick = () => healthOpen();
  $("#hl-fix").onclick = () => { closeModal(); runSync(null, { repair: true }); };
}
