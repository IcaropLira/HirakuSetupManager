// Simulação do sync ("o que vai mudar"): o que seria instalado, cada arquivo com o
// diff e os hooks, sem fazer nada. "Aplicar agora" roda o sync de verdade.
import { closeModal, modal } from "../components/modal.js";
import { call } from "../core/backend.js";
import { $, $$, esc } from "../core/dom.js";
import { saveUI, UI } from "../core/state.js";
import { runSync } from "../core/sync.js";
import { icon } from "../core/icons.js";

const OUTCOME = {
  created: ["criar", "ok"],
  updated: ["atualizar", "acc"],
  merged: ["mesclar com a sua edição", "acc"],
  adopted_with_backup: ["substituir (o seu vai para o backup)", "warn"],
  linked: ["linkar", "acc"],
  conflict: ["conflito: você decide depois", "warn"],
};
const ACTION = { instalar: "instalar", atualizar: "atualizar", externo: "já existe", fixado: "fixado", nada: "em dia" };
const short = p => p.replace(/^\/home\/[^/]+|^\/Users\/[^/]+|^\/root/, "~");

function diffHTML(text) {
  return text.split("\n").slice(2).map(l => {
    const c = l.startsWith("+") ? "a" : l.startsWith("-") ? "d" : l.startsWith("@") ? "h" : "";
    return `<span class="${c}">${esc(l) || " "}</span>`;
  }).join("");
}

function planHTML(plan) {
  const mods = plan.modules.filter(m => m.status !== "nada" || m.dropped.length);
  const quiet = plan.modules.filter(m => m.status === "nada" && !m.dropped.length).map(m => m.name);
  const sum = plan.changes
    ? `<div class="hl-sum"><b>${plan.changes} ${plan.changes === 1 ? "mudança" : "mudanças"}</b> em ${mods.length} ${mods.length === 1 ? "módulo" : "módulos"}. Nada foi feito ainda.</div>`
    : `<div class="hl-sum ok"><b>Nada a fazer.</b> Tudo já está como as preferências mandam.</div>`;
  const body = mods.map(m => {
    const inst = m.installs.filter(s => s.action !== "nada").map(s =>
      `<div class="rv-row"><span class="tag ${s.action === "instalar" || s.action === "atualizar" ? "acc" : ""}">${ACTION[s.action] || esc(s.action)}</span><span>${esc(s.what)}</span>${s.needs_root ? '<span class="tag warn">sudo</span>' : ""}</div>`).join("");
    const files = m.files.map((f, i) => {
      const [txt, cls] = OUTCOME[f.outcome] || [f.outcome, ""];
      const diff = f.diff && f.outcome !== "created" ? `<details class="rv-diff"><summary>ver o que muda</summary><pre class="diff">${diffHTML(f.diff)}</pre></details>`
        : f.diff ? `<details class="rv-diff"><summary>ver o arquivo novo</summary><pre class="diff">${diffHTML(f.diff)}</pre></details>` : "";
      return `<div class="rv-file" data-i="${i}"><div class="rv-row"><span class="tag ${cls}">${txt}</span><code title="${esc(f.path)}">${esc(short(f.path))}</code>${f.backup ? '<small class="mut">backup antes</small>' : ""}</div>${diff}</div>`;
    }).join("");
    const hooks = m.hooks.map(h => `<div class="rv-row"><span class="tag">hook</span><span>${esc(h)}</span></div>`).join("");
    const dropped = m.dropped.map(k => `<div class="rv-row"><span class="tag warn">aviso</span><span>a opção <code>${esc(k)}</code> não vale mais nesta versão (fica no padrão)</span></div>`).join("");
    return `<section class="rv-mod"><header><b>${esc(m.name)}</b>${m.detail ? `<small class="mut">${esc(m.detail)}</small>` : ""}</header>${inst}${files}${hooks}${dropped}</section>`;
  }).join("");
  const alias = plan.alias.length ? `<section class="rv-mod"><header><b>Shell</b><small class="mut">o apelido faz o vim abrir o Neovim</small></header>${plan.alias.map(a => `<div class="rv-row"><span class="tag acc">comentar</span><code>${esc(short(a))}</code></div>`).join("")}</section>` : "";
  const rest = quiet.length ? `<p class="mut rv-quiet">Sem mudança: ${quiet.map(esc).join(", ")}.</p>` : "";
  return sum + body + alias + rest;
}

/** Abre a simulação. `only` = um módulo; resolve true se o usuário mandou aplicar. */
export function reviewOpen(only = null, opts = {}) {
  return new Promise(resolve => {
    const p = modal(`<div class="st-head"><h2>${only ? `O que vai mudar em ${esc(only)}` : "O que vai mudar"}</h2><button class="x" data-x aria-label="Fechar">${icon("x")}</button></div>
      <div class="st-pad rv"><div id="rvbody"><p class="mut">Simulando o sync (nada é feito)…</p><div class="pbar ind"><i></i></div></div>
      <label class="chk"><input type="checkbox" id="rvalways" ${UI.review ? "checked" : ""}> Sempre mostrar isto antes de sincronizar</label>
      <div class="hx-cta" style="justify-content:flex-end"><button class="hx-btn ghost" data-x>Fechar</button><button class="hx-btn" id="rvgo" disabled>${opts.repair ? "Reparar agora" : "Aplicar agora"}</button></div></div>`, "wide");
    const done = v => { closeModal(); resolve(v); };
    $$("[data-x]", p).forEach(b => b.onclick = () => done(false));
    $("#rvalways").onchange = e => { UI.review = e.target.checked; saveUI(); };
    call("sync_plan", { only, repair: !!opts.repair }).then(plan => {
      const el = $("#rvbody");
      if (!el) return;
      el.innerHTML = planHTML(plan);
      const go = $("#rvgo");
      go.disabled = false;
      if (!plan.changes) go.textContent = opts.repair ? "Reparar mesmo assim" : "Sincronizar mesmo assim";
      go.onclick = () => { done(true); runSync(only, { ...opts, reviewed: true }); };
    }).catch(e => { const el = $("#rvbody"); if (el) el.innerHTML = `<div class="err-t">Não deu para simular: ${esc(e)}</div>`; });
  });
}
