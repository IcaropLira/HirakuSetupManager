// Sistema › Manutenção: diagnóstico de problemas comuns, limpeza (cada item diz o que
// apaga, o risco e se volta), arquivos grandes (para a lixeira, com desfazer) e apps
// sem uso. Nada de "otimizar tudo": cada coisa é escolhida.
import { closeModal, modal } from "../components/modal.js";
import { reload } from "../core/app.js";
import { call } from "../core/backend.js";
import { $, $$, esc } from "../core/dom.js";
import { icon, logoTile } from "../core/icons.js";
import { S } from "../core/state.js";
import { fail, toast } from "../core/util.js";
import { sudoDialog } from "../dialogs/sudo.js";

let CHECKS = null, CLEAN = null, BIG = null, UNUSED = null, ERR = "", BUSY = "";
const PARTS = new Map();   // id do item -> Set das partes marcadas
const PICK = new Set();    // arquivos grandes marcados
let MIN = 100;

const human = b => b == null ? "?" : b >= 1e9 ? `${(b / 1e9).toFixed(1)} GB` : b >= 1e6 ? `${Math.round(b / 1e6)} MB` : `${Math.max(0, Math.round(b / 1e3))} kB`;
const LV = { ok: ["circle-check", "ok"], info: ["info", ""], warn: ["triangle-alert", "warn"], err: ["circle-x", "err"] };

/** Lê tudo de novo na próxima vez. */
export function forgetMaintenance() { CHECKS = CLEAN = UNUSED = null; }

export async function loadMaintenance(force = false) {
  if (CHECKS && CLEAN && !force) return;
  try {
    [CHECKS, CLEAN, UNUSED] = await Promise.all([call("diagnose"), call("cleanup_overview"), call("unused_apps", { days: 90 })]);
    for (const it of CLEAN) if (it.parts.length && !PARTS.has(it.id)) PARTS.set(it.id, new Set(it.parts.map(p => p.name)));
    ERR = "";
  } catch (e) { ERR = String(e); CHECKS ||= []; CLEAN ||= []; UNUSED ||= []; }
}

function checksHTML() {
  return CHECKS.map(c => {
    const [ic, cls] = LV[c.level] || LV.info;
    return `<div class="mt-chk ${cls}">${icon(ic)}<div><b>${esc(c.title)}</b><span>${esc(c.detail)}</span></div>
      <div class="mt-act">${c.fix ? `<button class="hx-btn ghost sm" data-mtfix="${esc(c.fix[0])}">${icon("wrench")} ${esc(c.fix[1])}</button>` : ""}${c.go ? `<button class="ap-more" data-mtgo="${esc(c.go[0])}">${esc(c.go[1])} ${icon("chevron-right")}</button>` : ""}</div></div>`;
  }).join("");
}

function partsSize(it) {
  const sel = PARTS.get(it.id);
  return sel ? it.parts.filter(p => sel.has(p.name)).reduce((a, p) => a + p.size, 0) : it.size;
}

function cleanHTML() {
  if (!CLEAN.length) return '<p class="mut">Nada para limpar agora.</p>';
  return `<div class="mt-grid">${CLEAN.map(it => {
    const sel = PARTS.get(it.id), size = partsSize(it);
    const parts = it.parts.length ? `<details class="mt-parts"><summary>${sel.size} de ${it.parts.length} ${it.parts.length === 1 ? "parte" : "partes"} marcadas</summary>
      ${it.parts.slice(0, 40).map(p => `<label><input type="checkbox" data-mtpart="${esc(it.id)}" value="${esc(p.name)}" ${sel.has(p.name) ? "checked" : ""}><span>${esc(p.name)}</span><small class="mut">${human(p.size)}</small></label>`).join("")}</details>` : "";
    return `<article class="mt-card"><div class="mt-top"><b>${esc(it.title)}</b><span class="mt-size">${it.size == null ? '<small class="mut">tamanho só ao limpar</small>' : human(it.size)}</span></div>
      <dl class="mt-dl"><dt>${icon("trash-2")} o quê</dt><dd>${esc(it.what)}</dd><dt>${icon("triangle-alert")} risco</dt><dd>${esc(it.risk)}</dd><dt>${icon("undo-2")} volta</dt><dd>${esc(it.undo)}</dd></dl>${parts}
      <div class="mt-foot">${it.needs_root ? `<small class="mut">${icon("lock")} pede a senha</small>` : "<span></span>"}<button class="hx-btn sm ${it.id === "trash" ? "danger" : ""}" data-mtclean="${esc(it.id)}" ${BUSY || (sel && !sel.size) ? "disabled" : ""}>${BUSY === it.id ? "Limpando…" : it.id === "trash" ? `Esvaziar${size ? ` (${human(size)})` : ""}` : `Limpar${size ? ` ${human(size)}` : ""}`}</button></div></article>`;
  }).join("")}</div>`;
}

function bigHTML() {
  const head = `<div class="mt-bighead"><label>Arquivos de <select class="field" id="mtmin">${[100, 500, 1000, 4000].map(v => `<option value="${v}" ${v === MIN ? "selected" : ""}>${v >= 1000 ? `${v / 1000} GB` : `${v} MB`}</option>`).join("")}</select> para cima</label>
    <button class="hx-btn ghost sm" data-mtbig ${BUSY === "big" ? "disabled" : ""}>${icon("search")} ${BUSY === "big" ? "Procurando…" : BIG ? "Procurar de novo" : "Procurar na pasta pessoal"}</button></div>`;
  if (!BIG) return head + '<p class="mut sy-info">Procura na sua pasta pessoal (sem caches, lixeira e apps do Flatpak). Os escolhidos vão para a <b>lixeira</b>: voltam pelo Histórico ou pelo gerenciador de arquivos.</p>';
  if (!BIG.files.length) return head + `<p class="mut">Nenhum arquivo de ${MIN >= 1000 ? `${MIN / 1000} GB` : `${MIN} MB`} para cima.</p>`;
  const tot = BIG.files.filter(f => PICK.has(f.path)).reduce((a, f) => a + f.size, 0);
  const home = S.INFO?.home || "";
  return head + `<div class="mt-files">${BIG.files.map(f => {
    const rel = home && f.path.startsWith(home) ? "~" + f.path.slice(home.length) : f.path;
    const name = f.path.split("/").pop(), dir = rel.slice(0, rel.length - name.length);
    return `<label class="mt-file ${PICK.has(f.path) ? "on" : ""}"><input type="checkbox" data-mtfile="${esc(f.path)}" ${PICK.has(f.path) ? "checked" : ""}>
      <span class="mt-fn"><b>${esc(name)}</b><small class="mut">${esc(dir)}${f.hidden ? " · pasta de um programa: cuidado" : ""}</small></span><span class="mt-fd mut">${f.days === 0 ? "hoje" : `há ${f.days} dias`}</span><span class="mt-fs">${human(f.size)}</span></label>`;
  }).join("")}</div>${BIG.complete ? "" : '<p class="mut sy-info">A busca parou no limite de tempo (pasta pessoal grande): estes são os maiores achados até ali.</p>'}
    <div class="mt-foot"><small class="mut">Voltam pelo Histórico (Desfazer) ou pela lixeira.</small><button class="hx-btn sm" data-mttrash ${PICK.size ? "" : "disabled"}>${icon("trash-2")} Mover ${PICK.size || ""} para a lixeira${tot ? ` (${human(tot)})` : ""}</button></div>`;
}

function unusedHTML() {
  if (!UNUSED.length) return '<p class="mut">Nenhum app do Flatpak parado há mais de 90 dias.</p>';
  return `<p class="mut sy-info">Apps do Flatpak que você não abre há mais de 90 dias (pela última vez que mexeram nos próprios dados). Remover fica na página Apps, com a confirmação de lá.</p>
    ${UNUSED.map(a => `<div class="sy-row">${logoTile("ui:app-window", "sm", "ui:app-window")}<div class="sy-main"><b>${esc(a.name)}</b><small class="mut">${esc(a.id)} · ${a.days == null ? "nunca aberto" : `sem abrir há ${a.days} dias`}${a.size ? ` · ${human(a.size)}` : ""}</small></div><div class="sy-acts"><button class="ap-more" data-mtapp="${esc(a.name)}">Ver em Apps ${icon("chevron-right")}</button></div></div>`).join("")}`;
}

export function maintenanceHTML() {
  if (!CHECKS || !CLEAN) return '<p class="mut">Verificando o computador…</p>';
  return `${ERR ? `<p class="err-t">${esc(ERR)}</p>` : ""}
    <section><div class="st-sec">Diagnóstico</div><div class="mt-chks">${checksHTML()}</div></section>
    <section id="mt-clean"><div class="st-sec">Limpeza</div><p class="mut sy-info">Escolha o que limpar: cada item diz o que apaga, o risco e se dá para voltar. Não existe "otimizar tudo".</p>${cleanHTML()}</section>
    <section><div class="st-sec">Arquivos grandes</div>${bigHTML()}</section>
    <section><div class="st-sec">Apps sem uso</div>${unusedHTML()}</section>`;
}

function redraw() { const el = $("#mt-body"); if (el) { const v = $("#view"), y = v?.scrollTop; el.innerHTML = maintenanceHTML(); bindMaintenance(); if (v) v.scrollTop = y; } }

export function bindMaintenance() {
  if (!CHECKS || !CLEAN) { loadMaintenance().then(redraw); return; }
  const body = $("#mt-body");
  if (!body) return;
  body.onchange = e => {
    const t = e.target;
    if (t.dataset.mtpart) { const s = PARTS.get(t.dataset.mtpart); t.checked ? s.add(t.value) : s.delete(t.value); redraw(); return; }
    if (t.dataset.mtfile) { t.checked ? PICK.add(t.dataset.mtfile) : PICK.delete(t.dataset.mtfile); redraw(); return; }
    if (t.id === "mtmin") { MIN = Number(t.value); BIG = null; PICK.clear(); redraw(); }
  };
  // os <details> ficam abertos depois de redesenhar
  $$("details.mt-parts", body).forEach(d => { d.open = OPEN; d.ontoggle = () => { OPEN = d.open; }; });
}
let OPEN = false;

function confirmBox(title, html, ok, danger = false) {
  return new Promise(res => {
    const p = modal(`<div class="st-head"><h2>${esc(title)}</h2><button class="x" data-x aria-label="Fechar">${icon("x")}</button></div><div class="st-pad"><div style="margin-top:0">${html}</div>
      <div class="hx-cta" style="justify-content:flex-end"><button class="hx-btn ghost" data-x>Cancelar</button><button class="hx-btn ${danger ? "danger" : ""}" id="mtok">${esc(ok)}</button></div></div>`, "small");
    $$("[data-x]", p).forEach(b => b.onclick = () => { closeModal(); res(false); });
    $("#mtok", p).onclick = () => { closeModal(); res(true); };
    $("#mtok", p).focus();
  });
}

/** Cliques da aba. Devolve true se tratou. */
export async function maintenanceClick(t) {
  const d = t.dataset;
  if (d.mtfix) {
    t.disabled = true;
    try { toast(await call("diagnose_fix", { id: d.mtfix })); } catch (e) { fail(e); }
    CHECKS = null; await loadMaintenance(true); await reload(); return true;
  }
  if (d.mtgo) {
    const [view, part] = d.mtgo.split(":");
    if (view === "system" && part === "cleanup") { $("#mt-clean")?.scrollIntoView({ behavior: "smooth", block: "start" }); return true; }
    if (view === "system" && part) { (await import("./system.js")).systemTab(part); return true; }
    (await import("../core/app.js")).go(view); return true;
  }
  if (d.mtclean) {
    const it = CLEAN.find(x => x.id === d.mtclean), parts = [...(PARTS.get(it.id) || [])];
    const size = partsSize(it);
    const ok = await confirmBox(it.id === "trash" ? "Esvaziar a lixeira?" : `Limpar ${it.title.toLowerCase()}?`,
      `<p>${esc(it.what)}${parts.length ? ` Partes: <b>${esc(parts.join(", "))}</b>.` : ""}</p><p class="mut"><b>Risco:</b> ${esc(it.risk)}<br><b>Volta:</b> ${esc(it.undo)}</p>`,
      it.id === "trash" ? `Esvaziar${size ? ` ${human(size)}` : ""}` : `Limpar${size ? ` ${human(size)}` : ""}`, it.id === "trash");
    if (!ok) return true;
    if (await call("cleanup_need_root", { ids: [it.id] }) && !(await sudoDialog([it.title]))) return true;
    BUSY = it.id; redraw();
    try { toast(`${it.title}: ${await call("cleanup_run", { id: it.id, parts })}`); } catch (e) { fail(e); }
    BUSY = ""; CLEAN = null; await loadMaintenance(true); redraw(); return true;
  }
  if (t.hasAttribute("data-mtbig")) {
    BUSY = "big"; PICK.clear(); redraw();
    try { BIG = await call("big_files", { minMb: MIN }); } catch (e) { fail(e); BIG = { files: [], complete: true }; }
    BUSY = ""; redraw(); return true;
  }
  if (t.hasAttribute("data-mttrash")) {
    const files = BIG.files.filter(f => PICK.has(f.path));
    const tot = files.reduce((a, f) => a + f.size, 0);
    const ok = await confirmBox(`Mover ${files.length} para a lixeira?`, `<p>${files.slice(0, 6).map(f => `<b>${esc(f.path.split("/").pop())}</b>`).join(", ")}${files.length > 6 ? ` e mais ${files.length - 6}` : ""} (${human(tot)}).</p><p class="mut">O espaço só é liberado quando você esvaziar a lixeira. <b>Volta:</b> Desfazer no Histórico, ou restaurar pela lixeira.</p>`, "Mover para a lixeira");
    if (!ok) return true;
    try { toast(await call("trash_files", { paths: files.map(f => f.path) })); } catch (e) { fail(e); }
    BIG = { ...BIG, files: BIG.files.filter(f => !PICK.has(f.path)) }; PICK.clear(); CLEAN = null;
    await loadMaintenance(true); await reload(); return true;
  }
  if (d.mtapp) { (await import("./apps.js")).appsFind(d.mtapp); (await import("../core/app.js")).go("apps"); return true; }
  return false;
}
