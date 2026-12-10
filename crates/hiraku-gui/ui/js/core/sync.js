// Rodar o sync e acompanhar o progresso.
import { go, reload, render } from "./app.js";
import { adviceHTML, runAdvice } from "../components/advice.js";
import { call, on } from "./backend.js";
import { $, esc } from "./dom.js";
import { S, UI } from "./state.js";
import { fail, toast } from "./util.js";
import { healthOpen } from "../dialogs/health.js";
import { reviewOpen } from "../dialogs/review.js";
import { sudoDialog } from "../dialogs/sudo.js";
import { icon } from "./icons.js";

export async function runSync(only, opts = {}) {
  if (S.SYNC) { if (!opts.quiet) toast("Um sync já está em andamento."); return; }
  // "Sempre mostrar o que vai mudar": a simulação vem antes (menos no aplicar ao vivo).
  if (UI.review && !opts.reviewed && !opts.quiet) return reviewOpen(only, opts);
  let roots = [];
  try { roots = await call("needs_root", { only }); } catch (e) { return fail(e); }
  if (roots.length) {
    if (opts.quiet) { toast(`${only} precisa de root para aplicar: use Sincronizar.`); return; }
    const ok = await sudoDialog(roots);
    if (!ok) return;
  }
  S.SYNC = { only, lines: [], progress: null, quiet: !!opts.quiet, repair: !!opts.repair, mods: only ? [only] : [], state: {}, step: "", cur: null, started: Date.now() };
  clearTimeout(HIDE);
  S.DONE = null;
  dock();
  try { await call("start_sync", { only, repair: !!opts.repair }); }
  catch (e) { S.SYNC = null; dock(); return fail(e); }
  $("#btn-sync").classList.add("spin");
  if (S.VIEW === "home" || S.VIEW === "updates") render();
}
// ------------------------------------------------------------------ dock: progresso e resumo
let HIDE = null, TICK = null;
const ICON = { pending: "·", running: icon("refresh-cw"), installed: icon("check"), updated: icon("arrow-up"), unchanged: icon("check"), config_only: icon("check"), skipped: icon("minus"), unsupported: icon("minus"), failed: icon("triangle-alert"), conflict: icon("git-compare-arrows") };
const STATE_TXT = { pending: "esperando", running: "em andamento", installed: "instalado", updated: "atualizado", unchanged: "em dia", config_only: "configs aplicadas", skipped: "pulado", unsupported: "não suporta", failed: "falhou", conflict: "conflito" };
const mb = n => (n / 1048576).toFixed(n > 10485760 ? 0 : 1).replace(".", ",");
const clock = ms => { const s = Math.max(0, Math.round(ms / 1000)); return s < 60 ? `${s} s` : `${Math.floor(s / 60)} min ${s % 60 ? `${s % 60} s` : ""}`.trim(); };

export function dock() {
  const d = $("#dock");
  if (S.DONE) return summary(d);
  if (!S.SYNC || (S.SYNC.quiet && !S.SYNC.lines.length)) { d.hidden = true; return; }
  const Y = S.SYNC, n = Y.mods.length;
  const finished = Y.mods.filter(m => Y.state[m] && !["running", "pending"].includes(Y.state[m])).length;
  const p = Y.progress && Y.progress.module === Y.cur ? Y.progress : null;
  const sub = p && p.total ? p.done / p.total : 0;
  const pct = n ? Math.round(100 * (finished + sub) / n) : null;
  const now = Y.cur ? `<b>${esc(Y.cur)}</b>: ${esc(Y.step || "trabalhando…")}${p ? ` · ${mb(p.done)}${p.total ? ` de ${mb(p.total)}` : ""} MB` : ""}` : "preparando…";
  d.hidden = false;
  d.className = "glass dk";
  d.innerHTML = `<header><span class="hx-dot spin">${icon("refresh-cw")}</span><b>${Y.repair ? "Reparando…" : Y.only ? `Aplicando ${esc(Y.only)}…` : "Sincronizando…"}</b><small class="mut">${n ? `${finished} de ${n}` : ""} · ${clock(Date.now() - Y.started)}</small><button class="x" id="dock-x" title="Esconder">–</button></header>
    <div class="pbar ${pct === null ? "ind" : ""}"><i style="width:${pct ?? 0}%"></i></div>
    <div class="dk-now">${now}</div>
    ${n > 1 ? `<div class="dk-mods">${Y.mods.map(m => { const st = Y.state[m] || "pending"; return `<span class="dk-m ${st}" title="${esc(m)}: ${STATE_TXT[st] || st}"><i>${ICON[st] || "·"}</i>${esc(m)}</span>`; }).join("")}</div>` : ""}
    <details class="dk-log" ${Y.logOpen ? "open" : ""}><summary>Log (${Y.lines.length} linhas)</summary><div class="log">${Y.lines.slice(-80).map(l => `<div class="${l.kind === "conflict" ? "c" : l.kind === "skipped" ? "s" : ""}">${esc(l.line)}</div>`).join("")}</div></details>`;
  const log = $(".log", d); log.scrollTop = log.scrollHeight;
  $(".dk-log", d).ontoggle = e => { Y.logOpen = e.target.open; };
  $("#dock-x").onclick = () => { d.hidden = true; };
  clearInterval(TICK); TICK = setInterval(() => { if (S.SYNC && !$("#dock").hidden) { const sm = $("#dock header small"); if (sm) sm.textContent = sm.textContent.replace(/· .*$/, `· ${clock(Date.now() - S.SYNC.started)}`); } else clearInterval(TICK); }, 1000);
}

/** Resumo do fim: contagem por resultado e, para cada problema, o que fazer. */
function summary(d) {
  const { report, was, error } = S.DONE;
  clearInterval(TICK);
  d.hidden = false;
  d.className = "glass dk done";
  if (error) {
    d.innerHTML = `<header><span class="hx-dot err">!</span><b>O sync não rodou</b><button class="x" id="dock-x" title="Fechar" aria-label="Fechar">${icon("x")}</button></header>
      <div class="adv"><p>${esc(error)}</p><div class="adv-acts"><button class="hx-btn sm" data-adv="retry" data-mod="">Tentar de novo</button><button class="hx-btn ghost sm" data-adv="log" data-mod="">Ver o log</button></div></div>`;
  } else {
    const mods = report.modules, by = st => mods.filter(m => statusOf(m) === st).length;
    const issues = mods.filter(m => m.advice);
    const counts = [["installed", "instalado", "instalados"], ["updated", "atualizado", "atualizados"], ["unchanged", "em dia", "em dia"], ["config_only", "só configs", "só configs"], ["skipped", "pulado", "pulados"], ["failed", "com falha", "com falha"], ["conflict", "com conflito", "com conflito"]]
      .map(([k, one, many]) => [k, by(k), one, many]).filter(([, c]) => c).map(([k, c, one, many]) => `<span class="dk-c ${k}"><i>${ICON[k]}</i>${c} ${c === 1 ? one : many}</span>`).join("");
    const secs = report.finished_at - report.started_at;
    const bad = mods.some(m => statusOf(m) === "failed");
    const title = was && was.repair ? (bad ? "Reparo terminou com falhas" : "Reparado ✓") : issues.length ? `Sync terminou: ${issues.length} ${issues.length === 1 ? "ponto precisa" : "pontos precisam"} de você` : "Sync concluído ✓";
    d.innerHTML = `<header><span class="hx-dot ${bad ? "err" : issues.length ? "warn" : "ok"}">${icon(bad ? "triangle-alert" : issues.length ? "git-compare-arrows" : "check")}</span><b>${esc(title)}</b><small class="mut">em ${clock(secs * 1000)}</small><button class="x" id="dock-x" title="Fechar" aria-label="Fechar">${icon("x")}</button></header>
      <div class="dk-counts">${counts}</div>
      ${issues.length ? `<div class="dk-issues">${issues.map(m => `<div class="dk-issue"><div class="dk-it"><span class="hx-dot ${statusOf(m) === "failed" ? "err" : "warn"}">${ICON[statusOf(m)] || "!"}</span><b>${esc(m.id)}</b><small class="mut" title="${esc(m.error || m.detail || "")}">${esc((m.error || m.detail || STATE_TXT[statusOf(m)] || "").split("\n")[0].slice(0, 140))}</small></div>${adviceHTML(m)}</div>`).join("")}</div>` : ""}
      <div class="hx-cta"><button class="hx-btn ghost sm" id="dk-details">Ver detalhes</button><button class="hx-btn ghost sm" data-adv="log" data-mod="">Log</button></div>`;
    $("#dk-details").onclick = () => { closeDock(); go("updates"); };
    // tudo certo: some sozinho; com problema, fica até fechar
    clearTimeout(HIDE);
    if (!issues.length) HIDE = setTimeout(closeDock, (was && was.quiet) ? 2500 : 6000);
  }
  $("#dock-x").onclick = closeDock;
  d.onclick = e => { const b = e.target.closest("[data-adv]"); if (b) { if (b.dataset.adv !== "log") closeDock(); runAdvice(b.dataset.adv, b.dataset.mod); } };
  d.onmouseenter = () => clearTimeout(HIDE);
}
function closeDock() { S.DONE = null; clearTimeout(HIDE); const d = $("#dock"); d.hidden = true; d.onclick = null; }
export function statusOf(m) {
  if (m.status === "failed" || m.error) return "failed";
  if ((m.configs || []).some(c => c.outcome === "Conflict")) return "conflict";
  return m.status;
}

export function listenSync() {
on("sync://line", l => {
  if (!S.SYNC) return;
  const Y = S.SYNC;
  if (l.kind === "begin") { Y.mods = l.modules || []; l.modules.forEach(m => { Y.state[m] = Y.state[m] || "pending"; }); }
  else if (l.kind === "started") { Y.cur = l.module; Y.step = l.what || ""; if (Y.state[l.module] !== undefined || !Y.mods.length) Y.state[l.module] = "running"; Y.lines.push(l); }
  else if (l.kind === "progress") { Y.progress = l; Y.cur = l.module; }
  else if (l.kind === "module_done") { Y.state[l.module] = l.status; if (Y.cur === l.module) { Y.cur = null; Y.step = ""; } const nxt = Y.mods.find(m => !Y.state[m] || Y.state[m] === "pending"); if (nxt) { Y.cur = nxt; Y.state[nxt] = "running"; } }
  else Y.lines.push(l);
  if (!$("#dock").hidden || !Y.quiet) dock();
});
on("sync://done", r => {
  const was = S.SYNC;
  S.SYNC = null;
  S.LASTLOG = was ? was.lines : [];
  $("#btn-sync").classList.remove("spin");
  (r.notes || []).forEach(n => toast(n));
  if (r.error) { S.DONE = { error: "Sync falhou: " + r.error, was }; dock(); }
  else if (r.report) {
    const issues = r.report.modules.some(m => m.advice);
    if (was && was.repair) setTimeout(() => healthOpen(), 400);
    // aplicar ao vivo (silencioso) e deu certo: só um toque; senão, o resumo
    if (was && was.quiet && !issues) { $("#dock").hidden = true; toast(`${was.only}: aplicado ✓`); }
    else { S.DONE = { report: r.report, was }; dock(); }
  } else $("#dock").hidden = true;
  reload();
});
}
