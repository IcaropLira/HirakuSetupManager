// Rodar o sync e acompanhar o progresso.
import { reload, render } from "./app.js";
import { call, on } from "./backend.js";
import { $, esc } from "./dom.js";
import { S, UI } from "./state.js";
import { fail, toast } from "./util.js";
import { healthOpen } from "../dialogs/health.js";
import { reviewOpen } from "../dialogs/review.js";
import { sudoDialog } from "../dialogs/sudo.js";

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
  S.SYNC = { only, lines: [], progress: null, quiet: !!opts.quiet, repair: !!opts.repair };
  dock();
  try { await call("start_sync", { only, repair: !!opts.repair }); }
  catch (e) { S.SYNC = null; dock(); return fail(e); }
  $("#btn-sync").classList.add("spin");
  if (S.VIEW === "home" || S.VIEW === "updates") render();
}
export function dock() {
  const d = $("#dock");
  if (!S.SYNC || (S.SYNC.quiet && !S.SYNC.lines.length)) { d.hidden = true; return; }
  d.hidden = false;
  d.className = "glass";
  const p = S.SYNC.progress;
  const pct = p && p.total ? Math.round(100 * p.done / p.total) : null;
  d.innerHTML = `<header><span class="hx-dot">⟳</span><b>${S.SYNC.repair ? "Reparando…" : S.SYNC.only ? `Aplicando ${esc(S.SYNC.only)}…` : "Sincronizando…"}</b><button class="x" id="dock-x" title="Esconder">–</button></header>
    <div class="pbar ${pct === null ? "ind" : ""}"><i style="width:${pct ?? 0}%"></i></div>
    <div class="log">${S.SYNC.lines.slice(-60).map(l => `<div class="${l.kind === "conflict" ? "c" : l.kind === "skipped" ? "s" : ""}">${esc(l.line)}</div>`).join("")}</div>`;
  const log = $(".log", d); log.scrollTop = log.scrollHeight;
  $("#dock-x").onclick = () => { d.hidden = true; };
}
export function listenSync() {
on("sync://line", l => {
  if (!S.SYNC) return;
  if (l.kind === "progress") S.SYNC.progress = l; else S.SYNC.lines.push(l);
  if (!$("#dock").hidden || !S.SYNC.quiet) dock();
});
on("sync://done", r => {
  const was = S.SYNC;
  S.SYNC = null;
  $("#btn-sync").classList.remove("spin");
  $("#dock").hidden = true;
  (r.notes || []).forEach(n => toast(n));
  if (r.error) fail("Sync falhou: " + r.error);
  else if (r.report) {
    const f = r.report.modules.filter(m => m.status === "failed").length, c = r.report.modules.reduce((n, m) => n + m.configs.filter(x => x.outcome === "KeptPending" || /Pending|Conflict/.test(x.outcome)).length, 0);
    if (was && was.repair) { toast(f ? "Reparo terminou com falhas: veja a verificação." : "Reparado ✓ Os arquivos estão como o app manda.", f ? "err" : ""); setTimeout(() => healthOpen(), 400); }
    else if (was && was.only && !f) toast(`${was.only}: aplicado ✓`);
    else toast(`Sync concluído: ${r.report.modules.length} módulo(s)${f ? `, ${f} com falha` : ""}${c ? `, ${c} conflito(s)` : ""}.`, f ? "err" : "");
  }
  reload();
});
}
