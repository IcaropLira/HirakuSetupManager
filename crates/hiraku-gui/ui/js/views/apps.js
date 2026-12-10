// Página Apps: catálogo de aplicativos recomendados por categoria, de fontes
// confiáveis (Flathub ou o repositório da distro), com a origem de cada um à vista.
// Marque vários e instale de uma vez; atualize, remova, fixe a versão; veja as
// permissões antes de instalar.
import { closeModal, modal } from "../components/modal.js";
import { call, on } from "../core/backend.js";
import { $, $$, esc } from "../core/dom.js";
import { S } from "../core/state.js";
import { fail, toast } from "../core/util.js";
import { sudoDialog } from "../dialogs/sudo.js";
import { icon, logo, logoTile, osKey } from "../core/icons.js";

const F = { tab: "todos", cat: "Todas", q: "" };
const SEL = new Map();     // id -> job de instalar
const SRC = new Map();     // id -> fonte escolhida (kind)
let HITS = null, BUSY = false;

/** Abre a página já filtrada (paleta Ctrl+K). */
export function appsFind(q) { F.q = q; F.tab = "todos"; F.cat = "Todas"; HITS = null; }

export async function loadApps(force = false) {
  if (S.APPS && !force) return;
  try { S.APPS = await call("apps_overview"); } catch (e) { S.APPS = null; fail(e); }
}

const human = b => b == null ? "" : b >= 1e9 ? `${(b / 1e9).toFixed(1)} GB` : b >= 1e6 ? `${Math.round(b / 1e6)} MB` : `${Math.max(1, Math.round(b / 1e3))} kB`;
// logo do app (ou o ícone da categoria); fonte: logo do Flathub, do Homebrew ou da distro
const appTile = a => logoTile(`app:${a.id}`, "", `cat:${a.category}`);
const byFlatpak = id => S.APPS?.apps.find(a => a.sources.some(s => s.kind === "flatpak" && s.package === id) || a.installed.some(i => i.package === id));
const flatTile = id => { const a = byFlatpak(id); return a ? appTile(a) : logoTile("ui:app-window", "", "ui:app-window"); };
const srcLogo = kind => kind === "flatpak" ? logo("os:flathub") : kind === "cask" || S.APPS?.pm === "brew" ? logo("os:homebrew") : logo(osKey(S.INFO?.env_label || ""), "os:linux");
const hasUpdate = a => a.installed.some(i => i.update != null && !i.pinned);
const srcOf = a => a.sources.find(s => s.kind === SRC.get(a.id)) || a.sources[0];

function matches(a) {
  if (F.tab === "instalados" && !a.installed.length) return false;
  if (F.tab === "atualizacoes" && !hasUpdate(a)) return false;
  if (F.cat !== "Todas" && a.category !== F.cat) return false;
  if (!F.q) return true;
  const q = F.q.toLowerCase();
  return [a.name, a.description, a.category, a.id, ...a.sources.map(s => s.package)].some(x => x.toLowerCase().includes(q));
}

function card(a) {
  const inst = a.installed[0], sel = SEL.has(a.id), src = srcOf(a);
  const tags = [
    a.recommended ? '<span class="tag acc">Recomendado</span>' : "",
    inst ? '<span class="tag ok">Instalado</span>' : "",
    hasUpdate(a) ? '<span class="tag warn">Atualização</span>' : "",
    a.duplicate ? '<span class="tag warn" title="Instalado por mais de uma fonte: dá para remover um em Detalhes">Duplicado</span>' : "",
    a.installed.some(i => i.pinned) ? '<span class="tag">Versão fixada</span>' : "",
  ].join("");
  const sources = !inst && a.sources.length > 1
    ? `<div class="ap-src" role="radiogroup" aria-label="De onde instalar">${a.sources.map(s => `<button class="${s === src ? "on" : ""}" role="radio" aria-checked="${s === src}" data-apsrc="${esc(a.id)}" data-kind="${s.kind}" title="${esc(s.trust)}">${srcLogo(s.kind)}${esc(s.label)}</button>`).join("")}</div>`
    : !inst && src ? `<div class="ap-from mut" title="${esc(src.trust)}">${srcLogo(src.kind)}de ${esc(src.label)}${src.needs_root ? " · pede a senha" : ""}</div>` : "";
  const state = a.installed.map(i => `<div class="ap-inst"><span>${esc(i.version || "instalado")}</span>${i.size ? `<span>${human(i.size)}</span>` : ""}<span>${esc(i.label)}</span>${i.update != null ? `<b>→ ${esc(i.update || "nova versão")}</b>` : ""}</div>`).join("");
  const acts = inst
    ? `${hasUpdate(a) ? `<button class="hx-btn sm" data-apupd="${esc(a.id)}">Atualizar</button>` : ""}<button class="hx-btn ghost sm" data-aprm="${esc(a.id)}">Remover</button>`
    : src ? `<button class="hx-btn sm" data-apinst="${esc(a.id)}">Instalar</button>` : "";
  return `<article class="ap-card ${sel ? "sel" : ""} ${inst ? "inst" : ""}" data-apcard="${esc(a.id)}">
    <div class="ap-top">${inst || !src ? "" : `<label class="ap-chk" title="Marcar para instalar junto"><input type="checkbox" data-apsel="${esc(a.id)}" ${sel ? "checked" : ""} aria-label="Marcar ${esc(a.name)}"></label>`}
      ${appTile(a)}<div class="ap-nm"><b>${esc(a.name)}</b><div class="ap-tags">${tags}</div></div></div>
    <p class="mut">${esc(a.description)}</p>${sources}${state}
    <div class="ap-acts">${acts}<button class="ap-more" data-apinfo="${esc(a.id)}">Detalhes</button></div></article>`;
}

function otherCard(o) {
  const i = o.installed;
  return `<article class="ap-card inst"><div class="ap-top">${flatTile(o.id)}<div class="ap-nm"><b>${esc(o.name)}</b><div class="ap-tags"><span class="tag ok">Instalado</span>${i.update != null && !i.pinned ? '<span class="tag warn">Atualização</span>' : ""}${i.pinned ? '<span class="tag">Versão fixada</span>' : ""}</div></div></div>
    <p class="mut"><code>${esc(o.id)}</code></p><div class="ap-inst"><span>${esc(i.version)}</span>${i.size ? `<span>${human(i.size)}</span>` : ""}<span>${esc(i.label)}${i.system ? " (sistema)" : ""}</span>${i.update != null ? `<b>→ ${esc(i.update || "nova versão")}</b>` : ""}</div>
    <div class="ap-acts">${i.update != null && !i.pinned ? `<button class="hx-btn sm" data-apoupd="${esc(o.id)}">Atualizar</button>` : ""}<button class="hx-btn ghost sm" data-aporm="${esc(o.id)}">Remover</button><button class="ap-more" data-apopin="${esc(o.id)}">${i.pinned ? "Soltar versão" : "Fixar versão"}</button></div></article>`;
}

function listHTML() {
  const ov = S.APPS, rows = ov.apps.filter(matches);
  let html = "";
  if (F.cat === "Todas" && !F.q && F.tab === "todos") {
    html = ov.categories.map(c => { const r = rows.filter(a => a.category === c); return r.length ? `<div class="hx-sec">${esc(c)} <span class="n">${r.length}</span></div><div class="ap-grid">${r.map(card).join("")}</div>` : ""; }).join("");
  } else if (rows.length) {
    html = `<div class="ap-grid">${rows.map(card).join("")}</div>`;
  } else {
    html = `<div class="ap-empty glass"><b>${F.tab === "atualizacoes" ? "Tudo em dia" : F.q ? `Nada com «${esc(F.q)}» no catálogo` : "Nenhum app aqui"}</b><p class="mut">${F.tab === "atualizacoes" ? "Nenhum app com versão nova." : F.q && ov.flatpak ? "Procure no Flathub inteiro, logo abaixo." : "Troque o filtro ou a categoria."}</p>${F.tab !== "todos" || F.cat !== "Todas" ? '<button class="hx-btn ghost sm" data-apreset>Ver todos</button>' : ""}</div>`;
  }
  const others = ov.others.filter(o => (F.tab === "instalados" || (F.tab === "atualizacoes" && o.installed.update != null)) && (!F.q || (o.name + o.id).toLowerCase().includes(F.q.toLowerCase())));
  if (others.length && F.cat === "Todas") html += `<div class="hx-sec">Outros Flatpaks instalados <span class="n">${others.length}</span></div><div class="ap-grid">${others.map(otherCard).join("")}</div>`;
  if (F.q && ov.flatpak && F.tab === "todos") {
    html += HITS ? `<div class="hx-sec">No Flathub <span class="n">${HITS.length}</span></div>${HITS.length ? `<div class="ap-grid">${HITS.map(h => `<article class="ap-card"><div class="ap-top">${flatTile(h.id)}<div class="ap-nm"><b>${esc(h.name)}</b><div class="ap-tags"><span class="tag">Flathub</span></div></div></div><p class="mut">${esc(h.description)}</p><div class="ap-from mut"><code>${esc(h.id)}</code>${h.version ? ` · ${esc(h.version)}` : ""}</div><div class="ap-acts"><button class="hx-btn sm" data-aphit="${esc(h.id)}" data-name="${esc(h.name)}">Instalar</button><button class="ap-more" data-aphitinfo="${esc(h.id)}" data-name="${esc(h.name)}">Permissões</button></div></article>`).join("")}</div>` : '<p class="mut">Nada encontrado no Flathub.</p>'}`
      : `<div class="ap-flh"><button class="hx-btn ghost" data-apflh>Buscar «${esc(F.q)}» no Flathub inteiro</button></div>`;
  }
  return html;
}

function barHTML() {
  if (!SEL.size) return "";
  return `<div class="ap-bar glass" role="region" aria-label="Selecionados"><span><b>${SEL.size}</b> ${SEL.size === 1 ? "app marcado" : "apps marcados"}: ${esc([...SEL.values()].map(j => j.name).join(", "))}</span>
    <button class="hx-btn ghost sm" data-apclear>Desmarcar</button><button class="hx-btn sm" data-apbatch>Instalar ${SEL.size === 1 ? "1 app" : `os ${SEL.size}`}</button></div>`;
}

export function viewApps() {
  const ov = S.APPS;
  if (!ov) {
    loadApps().then(() => { if (S.VIEW === "apps" && S.APPS) { const v = $("#view"); v.innerHTML = viewApps(); bindApps(); } });
    return `<div class="hx-wrap one"><div class="hx-main"><section class="hx-hero sm"><div class="hx-hmain"><h2>Apps</h2><p class="mut">Vendo o que está instalado…</p></div></section></div></div>`;
  }
  const status = [
    ov.flatpak ? (ov.flathub ? '<span class="tag ok">Flathub pronto</span>' : '<span class="tag">Flathub: entra no 1º install</span>') : '<span class="tag warn" title="Instale o pacote flatpak pela distro para ter o Flathub">Sem Flatpak</span>',
    ov.pm ? `<span class="tag">Distro: ${esc(ov.pm)}</span>` : "",
  ].join("");
  const nInst = ov.apps.filter(a => a.installed.length).length + ov.others.length;
  return `<div class="hx-wrap one"><div class="hx-main">
    <section class="hx-hero sm ap-hero"><div class="hx-hmain"><h2>Apps</h2>
      <p class="mut">Aplicativos recomendados, só de fontes oficiais: o <b>Flathub</b> (isolado, com as permissões à vista e sem senha) ou o <b>repositório da sua distro</b>. Cada app mostra de onde vem. Marque vários e instale de uma vez.</p>
      <div class="ap-status">${status}</div>
      <div class="hx-cta">${ov.flatpak_setup ? '<button class="hx-btn" data-apfpsetup title="Instala o pacote flatpak pela distro e adiciona o Flathub">Instalar o Flatpak</button>' : ""}${ov.updates ? `<button class="hx-btn" data-apall>${icon("download")} Atualizar tudo (${ov.updates})</button>` : ""}<button class="hx-btn ghost" data-aprepos>${icon("server-cog")} Repositórios…</button><button class="hx-btn ghost" data-aprefresh title="Ler de novo o que está instalado">${icon("rotate-cw")} Recarregar</button></div></div></section>
    <div class="ap-tools">
      <input class="field ap-q" id="apq" type="search" placeholder="Buscar apps (nome, para quê…)" aria-label="Buscar apps" value="${esc(F.q)}">
      <div class="seg">${[["todos", "Todos"], ["instalados", `Instalados (${nInst})`], ["atualizacoes", `Atualizações${ov.updates ? ` (${ov.updates})` : ""}`]].map(([k, t]) => `<button class="${F.tab === k ? "on" : ""}" data-aptab="${k}">${t}</button>`).join("")}</div>
    </div>
    <div class="ap-cats">${["Todas", ...ov.categories].map(c => `<button class="${F.cat === c ? "on" : ""}" data-apcat="${esc(c)}">${c === "Todas" ? icon("layout-grid") : logo(`cat:${c}`)}${esc(c)}</button>`).join("")}</div>
    <div id="ap-list">${listHTML()}</div>
    <div id="ap-barw">${barHTML()}</div></div></div>`;
}

function refreshList() {
  const l = $("#ap-list"); if (l) l.innerHTML = listHTML();
  const b = $("#ap-barw"); if (b) b.innerHTML = barHTML();
}
function rerender() { const v = $("#view"); if (S.VIEW !== "apps" || !v) return; const y = v.scrollTop; v.innerHTML = viewApps(); bindApps(); v.scrollTop = y; }

export function bindApps() {
  const q = $("#apq");
  if (q) q.oninput = () => { F.q = q.value.trim(); HITS = null; refreshList(); };
  // no contêiner: a lista é redesenhada a cada busca/marcação
  const l = $("#ap-list");
  if (l) l.onchange = e => {
    const c = e.target.closest("[data-apsel]"); if (!c) return;
    const a = S.APPS.apps.find(x => x.id === c.dataset.apsel), s = srcOf(a);
    if (c.checked && s) SEL.set(a.id, job("install", a.name, s)); else SEL.delete(a.id);
    refreshList();
  };
}

const job = (action, name, s, system = false) => ({ action, kind: s.kind, package: s.package, name, system });
const findApp = id => S.APPS.apps.find(a => a.id === id);

// ------------------------------------------------------------------ rodar
let progressFn = null;
on("apps://progress", p => progressFn && progressFn(p));

async function runJobs(jobs, title) {
  if (!jobs.length || BUSY) return;
  try {
    const need = S.APPS.root ? [] : await call("apps_need_root", { jobs });
    if (need.length && !(await sudoDialog(need))) return;
  } catch (e) { return fail(e); }
  BUSY = true;
  const p = modal(`<div class="st-head"><h2>${esc(title)}</h2></div><div class="st-pad">
    <ul class="ap-run">${jobs.map((j, i) => `<li data-i="${i}"><i class="ap-st">·</i><b>${esc(j.name)}</b><small class="mut">${esc({ install: "instalar", remove: "remover", update: "atualizar", pin: "fixar versão", unpin: "soltar versão" }[j.action] || j.action)}</small><span class="mut ap-msg"></span></li>`).join("")}</ul>
    <p class="mut ap-wait">Pode levar alguns minutos (o download vem da fonte oficial). Dá para continuar usando o app.</p>
    <div class="hx-cta" style="justify-content:flex-end"><button class="hx-btn" id="apdone" disabled>Fechar</button></div></div>`, "ap-dlg");
  progressFn = ev => {
    const li = $(`.ap-run li[data-i="${ev.index}"]`, p); if (!li) return;
    li.className = ev.status;
    $(".ap-st", li).textContent = ev.status === "running" ? "…" : ev.status === "ok" ? "✓" : "✗";
    $(".ap-msg", li).textContent = ev.status === "error" ? ev.message : "";
  };
  let errors = [];
  try { errors = await call("apps_run", { jobs }); } catch (e) { errors = [String(e)]; }
  progressFn = null; BUSY = false;
  const ok = jobs.length - errors.length;
  $(".ap-wait", p).textContent = errors.length ? `${ok} de ${jobs.length} deram certo. Os erros estão em cada linha.` : "Tudo certo.";
  const done = $("#apdone", p); done.disabled = false; done.onclick = closeModal; done.focus();
  if (!errors.length) toast(jobs.length === 1 ? `${jobs[0].name}: pronto` : `${jobs.length} apps: pronto`);
  for (const [k, v] of SEL) if (jobs.some(j => j.action === "install" && j.package === v.package)) SEL.delete(k);
  await loadApps(true); rerender();
}

/** Confirmação numa janela do app (sem o confirm() do navegador). */
function ask(title, text, okText) {
  return new Promise(resolve => {
    const p = modal(`<div class="st-head"><h2>${esc(title)}</h2><button class="x" data-x aria-label="Fechar">${icon("x")}</button></div><div class="st-pad"><p style="margin-top:0">${text}</p>
      <div class="hx-cta" style="justify-content:flex-end"><button class="hx-btn ghost" data-x>Cancelar</button><button class="hx-btn danger" id="apok">${esc(okText)}</button></div></div>`, "small");
    $$("[data-x]", p).forEach(b => b.onclick = () => { closeModal(); resolve(false); });
    $("#apok", p).onclick = () => { closeModal(); resolve(true); };
    $("#apok", p).focus();
  });
}

// ------------------------------------------------------------------ detalhes
async function detailDialog(a) {
  const src = a.installed[0] || srcOf(a) || a.sources[0];
  const p = modal(`<div class="st-head"><h2 class="ap-dh">${appTile(a)}${esc(a.name)}</h2><button class="x" data-x aria-label="Fechar">${icon("x")}</button></div><div class="st-pad ap-det">
    <p class="mut" style="margin-top:0">${esc(a.category)} · ${esc(a.description)}</p>
    <div class="st-sec">De onde vem</div>
    ${a.sources.map(s => `<div class="ap-dsrc"><span class="ap-slogo">${srcLogo(s.kind)}</span><b>${esc(s.label)}</b> <code>${esc(s.package)}</code><small class="mut">${esc(s.trust)}</small></div>`).join("") || '<p class="mut">Nenhuma fonte para este sistema.</p>'}
    ${a.installed.length ? `<div class="st-sec">Instalado${a.duplicate ? " (por mais de uma fonte)" : ""}</div>${a.installed.map((i, n) => `<div class="ap-drow"><span><b>${esc(i.label)}</b> ${esc(i.version)}${i.size ? ` · ${human(i.size)}` : ""}${i.update != null ? ` · <b>nova: ${esc(i.update || "sim")}</b>` : ""}${i.pinned ? ' · <span class="tag">versão fixada</span>' : ""}</span>
      <span class="ap-dacts">${i.can_pin ? `<button class="hx-btn ghost sm" data-dpin="${n}">${i.pinned ? "Soltar versão" : "Fixar versão"}</button>` : ""}${a.duplicate ? `<button class="hx-btn ghost sm danger" data-drm="${n}">Remover este</button>` : ""}</span></div>`).join("")}` : ""}
    <div class="st-sec">Permissões</div><div id="apperm" class="mut">Consultando…</div>
    <div class="hx-cta" style="justify-content:space-between"><button class="hx-btn ghost" data-url="${esc(a.homepage)}">Página oficial ↗</button><button class="hx-btn" data-x>Fechar</button></div></div>`, "ap-dlg");
  $$("[data-x]", p).forEach(b => b.onclick = closeModal);
  $("[data-url]", p).onclick = () => call("open_url", { url: a.homepage }).then(() => toast("Abrindo no navegador…")).catch(fail);
  $$("[data-dpin]", p).forEach(b => b.onclick = () => { const i = a.installed[+b.dataset.dpin]; closeModal(); runJobs([job(i.pinned ? "unpin" : "pin", a.name, i, i.system)], i.pinned ? `Soltar a versão do ${a.name}` : `Fixar a versão do ${a.name}`); });
  $$("[data-drm]", p).forEach(b => b.onclick = () => { const i = a.installed[+b.dataset.drm]; closeModal(); runJobs([job("remove", a.name, i, i.system)], `Remover ${a.name} (${i.label})`); });
  if (src) permsInto(p, src.kind, src.package, !!src.system);
}
async function permsInto(p, kind, pkg, system) {
  try {
    const d = await call("app_detail", { kind, package: pkg, system });
    const el = $("#apperm", p); if (!el) return;
    el.innerHTML = `${d.permissions.length ? `<ul class="ap-perm">${d.permissions.map(x => `<li>${esc(x)}</li>`).join("")}</ul>` : ""}<small>${esc(d.permissions_note)}</small>
      ${d.dependencies.length ? `<div class="st-sec">Depende de</div><small>${esc(d.dependencies.slice(0, 14).join(", "))}${d.dependencies.length > 14 ? ` e mais ${d.dependencies.length - 14}` : ""}</small>` : ""}`;
  } catch (e) { const el = $("#apperm", p); if (el) el.textContent = String(e); }
}

function reposDialog() {
  const ov = S.APPS;
  const p = modal(`<div class="st-head"><h2>Repositórios</h2><button class="x" data-x aria-label="Fechar">${icon("x")}</button></div><div class="st-pad">
    <p class="mut" style="margin-top:0">De onde os apps vêm. Os repositórios da distro (${esc(ov.pm || "—")}) são cuidados pelo próprio sistema; aqui ficam os do Flatpak.</p>
    ${ov.flatpak ? (ov.remotes.length ? ov.remotes.map(r => `<div class="ap-drow"><span><b>${esc(r.name)}</b> <small class="mut">${esc(r.url)} · ${r.installation === "user" ? "só seu" : "do sistema"}</small></span></div>`).join("") : '<p class="mut">Nenhum repositório Flatpak ainda.</p>')
      : `<p class="mut">O Flatpak não está instalado.${ov.flatpak_setup ? " O botão «Instalar o Flatpak» na página instala pela distro e já adiciona o Flathub." : " Instale o pacote <code>flatpak</code> pela distro para ter o Flathub."}</p>`}
    <div class="hx-cta">${ov.flatpak && !ov.flathub ? '<button class="hx-btn" id="apaddfh">Adicionar o Flathub</button>' : ""}${ov.flatpak ? '<button class="hx-btn ghost" id="aprepair" title="Confere os arquivos de cada Flatpak e baixa de novo o que estiver faltando ou estragado">Verificar integridade</button>' : ""}<span style="flex:1"></span><button class="hx-btn ghost" data-x>Fechar</button></div></div>`, "ap-dlg");
  $$("[data-x]", p).forEach(b => b.onclick = closeModal);
  const act = (id, cmd) => { const b = $(id, p); if (b) b.onclick = async () => { b.disabled = true; try { toast(await call(cmd)); closeModal(); await loadApps(true); rerender(); } catch (e) { fail(e); b.disabled = false; } }; };
  act("#apaddfh", "apps_add_flathub"); act("#aprepair", "apps_repair");
}

/** Cliques da página. Devolve true se tratou. */
export async function appsClick(t) {
  const d = t.dataset;
  if (d.aptab) { F.tab = d.aptab; rerender(); return true; }
  if (d.apcat) { F.cat = d.apcat; rerender(); return true; }
  if (t.hasAttribute("data-apreset")) { F.tab = "todos"; F.cat = "Todas"; rerender(); return true; }
  if (d.apsrc) {
    SRC.set(d.apsrc, d.kind);
    const a = findApp(d.apsrc); if (SEL.has(a.id)) SEL.set(a.id, job("install", a.name, srcOf(a)));
    refreshList(); return true;
  }
  if (d.apinst) { const a = findApp(d.apinst); await runJobs([job("install", a.name, srcOf(a))], `Instalar ${a.name}`); return true; }
  if (d.apupd) { const a = findApp(d.apupd); await runJobs(a.installed.filter(i => i.update != null && !i.pinned).map(i => job("update", a.name, i, i.system)), `Atualizar ${a.name}`); return true; }
  if (d.aprm) {
    const a = findApp(d.aprm);
    if (a.installed.length > 1) { await detailDialog(a); return true; }
    const i = a.installed[0];
    if (!(await ask(`Remover ${a.name}?`, `Remove o ${esc(a.name)} instalado pelo ${esc(i.label)}. As configurações dele na sua pasta pessoal ficam.`, "Remover"))) return true;
    await runJobs([job("remove", a.name, i, i.system)], `Remover ${a.name}`); return true;
  }
  if (d.apinfo) { await detailDialog(findApp(d.apinfo)); return true; }
  const other = id => S.APPS.others.find(o => o.id === id);
  if (d.apoupd) { const o = other(d.apoupd); await runJobs([job("update", o.name, o.installed, o.installed.system)], `Atualizar ${o.name}`); return true; }
  if (d.aporm) { const o = other(d.aporm); if (await ask(`Remover ${o.name}?`, `Remove o Flatpak <code>${esc(o.id)}</code>. Os dados dele ficam.`, "Remover")) await runJobs([job("remove", o.name, o.installed, o.installed.system)], `Remover ${o.name}`); return true; }
  if (d.apopin) { const o = other(d.apopin), i = o.installed; await runJobs([job(i.pinned ? "unpin" : "pin", o.name, i, i.system)], `${i.pinned ? "Soltar" : "Fixar"} a versão do ${o.name}`); return true; }
  if (t.hasAttribute("data-apclear")) { SEL.clear(); refreshList(); return true; }
  if (t.hasAttribute("data-apbatch")) { await runJobs([...SEL.values()], `Instalar ${SEL.size} ${SEL.size === 1 ? "app" : "apps"}`); return true; }
  if (t.hasAttribute("data-apall")) {
    const ov = S.APPS, jobs = [];
    for (const a of ov.apps) for (const i of a.installed) if (i.update != null && !i.pinned) jobs.push(job("update", a.name, i, i.system));
    for (const o of ov.others) if (o.installed.update != null && !o.installed.pinned) jobs.push(job("update", o.name, o.installed, o.installed.system));
    await runJobs(jobs, `Atualizar tudo (${jobs.length})`); return true;
  }
  if (t.hasAttribute("data-aprepos")) { reposDialog(); return true; }
  if (t.hasAttribute("data-apfpsetup")) { await runJobs([S.APPS.flatpak_setup], "Instalar o Flatpak"); return true; }
  if (t.hasAttribute("data-aprefresh")) { S.APPS = null; rerender(); return true; }
  if (t.hasAttribute("data-apflh")) {
    t.disabled = true; t.textContent = "Buscando no Flathub…";
    try { HITS = await call("apps_search", { query: F.q }); } catch (e) { fail(e); HITS = []; }
    refreshList(); return true;
  }
  if (d.aphit) { await runJobs([{ action: "install", kind: "flatpak", package: d.aphit, name: d.name, system: false }], `Instalar ${d.name}`); return true; }
  if (d.aphitinfo) {
    const p = modal(`<div class="st-head"><h2>${esc(d.name)}</h2><button class="x" data-x aria-label="Fechar">${icon("x")}</button></div><div class="st-pad"><p class="mut" style="margin-top:0">Flathub · <code>${esc(d.aphitinfo)}</code></p><div class="st-sec">Permissões</div><div id="apperm" class="mut">Consultando…</div><div class="hx-cta" style="justify-content:flex-end"><button class="hx-btn" data-x>Fechar</button></div></div>`, "ap-dlg");
    $$("[data-x]", p).forEach(b => b.onclick = closeModal);
    permsInto(p, "flatpak", d.aphitinfo, false); return true;
  }
  return false;
}
