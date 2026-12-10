// Página Conflitos.
import { call } from "../core/backend.js";
import { applogo } from "../core/consts.js";
import { $, esc } from "../core/dom.js";
import { S } from "../core/state.js";

export function viewConflicts() {
  const cs = S.SNAP.conflicts;
  const hero = `<section class="hx-hero sm"><div class="hx-logo">${applogo()}</div><div class="hx-hmain"><h2>Conflitos</h2><p class="mut">Arquivos que você editou e que o hiraku também quer mudar. Nada é sobrescrito sem você escolher.</p></div></section>`;
  if (!cs.length) return `<div class="hx-wrap one"><div class="hx-main">${hero}<div class="hx-sec">Pendentes</div><div class="hx-panel"><div class="hx-li"><span class="hx-dot ok">✓</span><div><b>Nenhum conflito</b><small>Tudo em ordem.</small></div></div></div></div></div>`;
  S.CONFLICT_SEL = Math.min(S.CONFLICT_SEL, cs.length - 1);
  const list = cs.map((c, i) => `<button class="cf-item ${i === S.CONFLICT_SEL ? "on" : ""}" data-cf="${i}"><b>${esc(c.module)}</b><small title="${esc(c.path)}">${esc(c.path)}</small></button>`).join("");
  const cur = cs[S.CONFLICT_SEL];
  return `<div class="hx-wrap one"><div class="hx-main">${hero}<div class="hx-sec">Pendentes <span class="n">${cs.length}</span></div>
    <div class="cf"><div class="cf-list glass">${list}</div><div class="glass" style="padding:14px">
    <div class="bar" style="justify-content:space-between"><b style="font:12px var(--mono)">${esc(cur.path)}</b><span><button class="hx-btn ghost sm" data-resolve="mine">Manter o meu</button> <button class="hx-btn sm" data-resolve="new">Usar o novo</button></span></div>
    <small class="mut">Diff: seu arquivo atual → versão nova do módulo. "Usar o novo" faz backup do seu antes.</small>
    <pre class="diff" id="diff">carregando…</pre></div></div></div></div>`;
}
export async function loadDiff() {
  const el = $("#diff"), c = S.SNAP.conflicts[S.CONFLICT_SEL];
  if (!el || !c) return;
  try {
    const text = await call("diff", { path: c.path });
    el.innerHTML = (text.trim() ? text : "(sem diferenças)").split("\n").map(l => {
      const cls = l.startsWith("+++") || l.startsWith("---") ? "" : l.startsWith("+") ? "a" : l.startsWith("-") ? "d" : l.startsWith("@") ? "h" : "";
      return `<span class="${cls}">${esc(l) || " "}</span>`;
    }).join("");
  } catch (e) { el.textContent = "não foi possível gerar o diff: " + e; }
}
