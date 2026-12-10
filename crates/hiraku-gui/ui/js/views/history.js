// Página Histórico: a linha do tempo do que o hiraku mudou (preferências, arquivos
// gravados pelo sync, programas instalados), com desfazer e voltar a um ponto.
import { closeModal, modal } from "../components/modal.js";
import { reload } from "../core/app.js";
import { call } from "../core/backend.js";
import { applogo } from "../core/consts.js";
import { $, $$, esc } from "../core/dom.js";
import { S, UI } from "../core/state.js";
import { runSync } from "../core/sync.js";
import { fail, toast } from "../core/util.js";
import { icon } from "../core/icons.js";

const KIND = { settings: [icon("sliders-horizontal"), "", "preferências"], restore: [icon("undo-2"), "ok", "desfeito"], sync: [icon("refresh-cw"), "", "sync"], file: [icon("file"), "warn", "arquivo"], system: [icon("cog"), "", "sistema"] };
const SOURCE = { app: "pelo app", terminal: "pelo terminal", tui: "pela TUI", sync: "sync", agendado: "sync agendado" };
const FILTERS = [["all", "Tudo"], ["settings", "Preferências"], ["files", "Arquivos e programas"], ["system", "Sistema"]];
let FILTER = "all";
const OPEN = new Set(); // entradas com a lista inteira aberta

const day = secs => {
  const d = new Date(secs * 1000), today = new Date();
  const key = x => x.toDateString();
  const y = new Date(today); y.setDate(today.getDate() - 1);
  if (key(d) === key(today)) return "Hoje";
  if (key(d) === key(y)) return "Ontem";
  return d.toLocaleDateString("pt-BR", { weekday: "long", day: "numeric", month: "long", year: d.getFullYear() === today.getFullYear() ? undefined : "numeric" });
};
const hour = secs => new Date(secs * 1000).toLocaleTimeString("pt-BR", { hour: "2-digit", minute: "2-digit" });
const short = p => p.replace(/^\/home\/[^/]+|^\/Users\/[^/]+|^\/root/, "~");

/** Entradas que alguma entrada posterior desfez: id -> id de quem desfez. */
function undoneBy(list) {
  const m = {};
  for (const e of list) if ((e.kind === "restore" || e.kind === "system") && e.restores && /^Desfeito/.test(e.title)) m[e.restores] ??= e.id;
  return m;
}

function entryHTML(e, undone) {
  const [ic, cls, kindTxt] = KIND[e.kind] || ["•", "", e.kind];
  const files = e.files || [];
  // nas entradas de sync, as linhas de arquivo viram a lista de arquivos abaixo
  const lines = e.kind === "sync" ? e.changes.filter(c => !files.some(f => c.startsWith(f.path))) : e.changes;
  const open = OPEN.has(e.id), max = open ? Infinity : 4, fmax = open ? Infinity : 5;
  const more = lines.length > max || files.length > fmax
    ? `<button class="hs-more" data-hopen="${e.id}">mostrar tudo (${lines.length + files.length})</button>` : open && (lines.length > 4 || files.length > 5) ? `<button class="hs-more" data-hopen="${e.id}">mostrar menos</button>` : "";
  const fileRows = files.slice(0, fmax).map(f => {
    const state = f.too_big ? "grande demais para guardar" : !f.before ? "criado" : !f.after ? "apagado" : "atualizado";
    const canDiff = !f.too_big, canBack = !f.too_big && e.kind === "sync";
    return `<div class="hs-file"><code title="${esc(f.path)}">${esc(short(f.path))}</code>${f.module ? `<span class="tag">${esc(f.module)}</span>` : ""}<small class="mut">${state}</small>
      <span class="hs-fa">${canDiff ? `<button class="hx-btn ghost sm" data-hdiff="${e.id}" data-path="${esc(f.path)}">Ver o que mudou</button>` : ""}${canBack ? `<button class="hx-btn ghost sm" data-hfile="${e.id}" data-path="${esc(f.path)}">Restaurar como era antes</button>` : ""}</span></div>`;
  }).join("");
  const acts = e.kind === "system"
    ? `<div class="hs-act"><button class="hx-btn ghost sm" data-hundo="${e.id}" ${undone ? "disabled" : ""} title="Volta cada coisa que ainda está como esta mudança deixou">${undone ? "Já desfeito" : "Desfazer"}</button></div>`
    : e.kind === "settings" || e.kind === "restore"
    ? `<div class="hs-act"><button class="hx-btn ghost sm" data-hundo="${e.id}" ${undone ? "disabled" : ""}>${undone ? "Já desfeito" : "Desfazer"}</button><button class="hx-btn ghost sm" data-hpoint="${e.id}" title="As preferências voltam a ser exatamente como ficaram depois desta mudança">Voltar a este ponto</button></div>` : "";
  return `<article class="hs-it ${undone ? "undone" : ""}" data-hid="${e.id}">
    <span class="hx-dot ${cls}" title="${kindTxt}">${ic}</span>
    <div class="hs-body">
      <div class="hs-top"><b>${esc(e.title)}</b>${undone ? `<span class="tag">desfeito em #${undone}</span>` : ""}<small class="mut">${hour(e.at)} · ${esc(SOURCE[e.source] || e.source || "")} · #${e.id}</small></div>
      ${lines.length ? `<ul class="hs-ch">${lines.slice(0, max).map(c => `<li>${esc(c)}</li>`).join("")}</ul>` : ""}
      ${fileRows ? `<div class="hs-files">${fileRows}</div>` : ""}
      ${more}${acts}
    </div></article>`;
}

export function viewHistory() {
  const all = S.HIST || [];
  const list = all.filter(e => FILTER === "all" || (FILTER === "settings" ? ["settings", "restore"].includes(e.kind) : FILTER === "system" ? e.kind === "system" : ["sync", "file"].includes(e.kind)));
  const undone = undoneBy(all);
  let body = "", cur = null;
  for (const e of list) {
    const d = day(e.at);
    if (d !== cur) { if (cur !== null) body += "</div>"; body += `<div class="hx-sec">${esc(d)}</div><div class="hs-day">`; cur = d; }
    body += entryHTML(e, undone[e.id]);
  }
  if (cur !== null) body += "</div>";
  if (!list.length) body = `<div class="hx-panel"><div class="hx-li"><span class="hx-dot">${icon("info")}</span><div><b>${all.length ? "Nada com esse filtro" : "Nada ainda"}</b><small>Toda mudança que você fizer (tema, opção, estilo, módulo) e todo arquivo que o sync gravar aparece aqui, com como desfazer.</small></div></div></div>`;
  const seg = FILTERS.map(([k, t]) => `<button class="${FILTER === k ? "on" : ""}" data-hfilter="${k}">${t}</button>`).join("");
  return `<div class="hx-wrap one"><div class="hx-main">
    <section class="hx-hero sm"><div class="hx-logo">${applogo()}</div><div class="hx-hmain"><h2>Histórico</h2>
    <p class="mut">Tudo o que o hiraku mudou: preferências, arquivos de config e programas. <b>Desfazer</b> volta só aquela mudança; <b>Voltar a este ponto</b> deixa as preferências como estavam ali. Desfazer também fica no histórico.</p>
    <div class="seg hs-seg">${seg}</div></div></section>
    <div id="hist">${body}</div></div></div>`;
}

export async function afterRestore(r) {
  toast(r.message);
  await reload();
  if (!r.modules.length) return;
  if (UI.live) runSync(r.modules.length === 1 ? r.modules[0] : null, { quiet: r.modules.length === 1 });
  else toast("Sincronize para os arquivos acompanharem (Ctrl+S).");
}

function diffModal(id, path) {
  const p = modal(`<div class="st-head"><h2>O que mudou</h2><button class="x" data-x aria-label="Fechar">${icon("x")}</button></div>
    <div class="st-pad"><p class="mut" style="margin-top:0"><code>${esc(short(path))}</code> — antes → depois (entrada #${id})</p><pre class="diff" id="hdiff">carregando…</pre>
    <div class="hx-cta" style="justify-content:flex-end"><button class="hx-btn" data-x>Fechar</button></div></div>`, "wide");
  $$("[data-x]", p).forEach(b => b.onclick = closeModal);
  call("history_file_diff", { id, path }).then(text => {
    const el = $("#hdiff");
    if (!el) return;
    el.innerHTML = (text.trim() ? text : "(sem diferenças)").split("\n").map(l => {
      const c = l.startsWith("+++") || l.startsWith("---") ? "" : l.startsWith("+") ? "a" : l.startsWith("-") ? "d" : l.startsWith("@") ? "h" : "";
      return `<span class="${c}">${esc(l) || " "}</span>`;
    }).join("");
  }).catch(e => { const el = $("#hdiff"); if (el) el.textContent = String(e); });
}

function confirmModal(title, text, ok) {
  return new Promise(resolve => {
    const p = modal(`<div class="st-head"><h2>${esc(title)}</h2><button class="x" data-x aria-label="Fechar">${icon("x")}</button></div>
      <div class="st-pad"><p style="margin-top:0">${text}</p>
      <div class="hx-cta" style="justify-content:flex-end"><button class="hx-btn ghost" data-x>Cancelar</button><button class="hx-btn" id="hok">${esc(ok)}</button></div></div>`, "small");
    $$("[data-x]", p).forEach(b => b.onclick = () => { closeModal(); resolve(false); });
    $("#hok").onclick = () => { closeModal(); resolve(true); };
  });
}

/** Cliques da página (chamado pelo bindView). Devolve true se tratou. */
export async function historyClick(t) {
  const d = t.dataset;
  if (d.hfilter) { FILTER = d.hfilter; return rerender(); }
  if (d.hopen) { const id = Number(d.hopen); OPEN.has(id) ? OPEN.delete(id) : OPEN.add(id); return rerender(); }
  if (d.hdiff) return diffModal(Number(d.hdiff), d.path);
  if (d.hundo) {
    t.disabled = true;
    const sys = (S.HIST || []).find(x => x.id === Number(d.hundo))?.kind === "system";
    try {
      const r = await call("history_restore", { id: Number(d.hundo), undo: true });
      if (sys) { (await import("../components/desktop-look.js")).forgetDesktop(); (await import("./system.js")).forgetSystem(); (await import("./maintenance.js")).forgetMaintenance(); (await import("./devices.js")).forgetDevices(); (await import("./extensions.js")).forgetExtensions(); }
      await afterRestore(r);
    }
    catch (e) { fail(e); t.disabled = false; }
    return;
  }
  if (d.hpoint) {
    const e = (S.HIST || []).find(x => x.id === Number(d.hpoint));
    const ok = await confirmModal("Voltar a este ponto", `As preferências voltam a ser exatamente como ficaram depois de <b>${esc(e ? e.title : "#" + d.hpoint)}</b>. O que você mudou depois disso sai — mas isso também entra no histórico, então dá para desfazer.`, "Voltar a este ponto");
    if (!ok) return;
    try { await afterRestore(await call("history_restore", { id: Number(d.hpoint), undo: false })); } catch (e) { fail(e); }
    return;
  }
  if (d.hfile) {
    const ok = await confirmModal("Restaurar arquivo", `<code>${esc(short(d.path))}</code> volta ao conteúdo de antes deste sync. O conteúdo atual fica guardado no histórico. Se o hiraku gerencia esse arquivo, o próximo sync pode mostrar um conflito para você decidir.`, "Restaurar");
    if (!ok) return;
    try { toast(await call("history_restore_file", { id: Number(d.hfile), path: d.path, undo: true })); await reload(); } catch (e) { fail(e); }
  }
}

function rerender() {
  const v = $("#view"), top = v.scrollTop;
  v.innerHTML = viewHistory();
  v.scrollTop = top;
}

/** Painel do Início: as últimas mudanças. */
export function recentHTML(n = 4) {
  const list = (S.HIST || []).slice(0, n);
  if (!list.length) return "";
  return `<div class="hx-panel"><h6>Mudanças recentes <button class="hs-link" data-v="history">ver tudo</button></h6>${list.map(e => {
    const [ic, cls] = KIND[e.kind] || ["•", ""];
    return `<div class="hx-li click" data-v="history"><span class="hx-dot ${cls}">${ic}</span><div><b>${esc(e.title)}</b><small>${esc(day(e.at))}, ${hour(e.at)}</small></div></div>`;
  }).join("")}</div>`;
}
