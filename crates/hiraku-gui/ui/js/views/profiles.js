// Página Perfis: setups inteiros com nome (os seus e os prontos), para trocar de uma
// vez ou pegar só uma parte; comparar, duplicar, exportar e importar.
import { closeModal, modal } from "../components/modal.js";
import { reload } from "../core/app.js";
import { call } from "../core/backend.js";
import { $, $$, esc } from "../core/dom.js";
import { S } from "../core/state.js";
import { catalog, fail, toast } from "../core/util.js";
import { afterRestore } from "./history.js";
import { icon, logo } from "../core/icons.js";

const ICONS = ["★", "⚔", "⌘", "✎", "○", "◆", "☕", "♫", "⚡", "☾"];
// o perfil guarda o símbolo (compatível com os arquivos já salvos); a tela mostra o ícone
const ICON_OF = { "★": "star", "⚔": "swords", "⌘": "command", "✎": "pen-line", "○": "circle", "◆": "diamond", "☕": "coffee", "♫": "music", "⚡": "zap", "☾": "moon" };
const pfIcon = g => ICON_OF[g] ? icon(ICON_OF[g]) : esc(g || "★");
const modName = id => (catalog().find(m => m.id === id) || { name: id }).name;

export function viewProfiles() {
  const list = S.PROFILES || [];
  const mine = list.filter(p => !p.builtin), ready = list.filter(p => p.builtin);
  const card = p => `<article class="pf-card ${p.active ? "on" : ""}" data-pf="${esc(p.slug)}">
    <div class="pf-top"><span class="pf-ic">${pfIcon(p.icon || "★")}</span><div><b>${esc(p.name)}</b>${p.active ? '<span class="tag ok">ativo</span>' : ""}${p.builtin ? '<span class="tag">pronto</span>' : ""}</div></div>
    ${p.description ? `<p class="mut">${esc(p.description)}</p>` : ""}
    <div class="pf-mods">${p.modules.slice(0, 9).map(m => `<span class="tag pf-mod">${logo(`mod:${m}`)}${esc(modName(m))}</span>`).join("")}${p.modules.length > 9 ? `<span class="tag">+${p.modules.length - 9}</span>` : ""}</div>
    <div class="pf-acts"><button class="hx-btn sm" data-pfuse="${esc(p.slug)}">Usar</button><button class="hx-btn ghost sm" data-pfpart="${esc(p.slug)}">Só uma parte…</button></div>
    <div class="pf-more"><button data-pfdup="${esc(p.slug)}">Duplicar</button><button data-pfexp="${esc(p.slug)}">Exportar</button>${p.builtin ? "" : `<button data-pfupd="${esc(p.slug)}" title="Grava as preferências de agora neste perfil">Atualizar com o atual</button><button data-pfren="${esc(p.slug)}">Renomear</button><button class="danger" data-pfdel="${esc(p.slug)}">Apagar</button>`}</div></article>`;
  return `<div class="hx-wrap one"><div class="hx-main">
    <section class="hx-hero sm"><div class="hx-hmain"><h2>Perfis</h2>
    <p class="mut">Um perfil guarda o setup inteiro — programas, opções, estilos e versões fixadas — para trocar de uma vez ("Competição", "Escrita"…) ou pegar só uma parte ("só o Neovim desse perfil"). O modo de instalação e o registry são desta máquina e não entram. Trocar de perfil fica no Histórico: dá para desfazer.</p>
    <div class="hx-cta"><button class="hx-btn" data-pfnew>${icon("plus")} Salvar o atual como perfil…</button><button class="hx-btn ghost" data-pfimp>${icon("upload")} Importar…</button><button class="hx-btn ghost" data-pfcmp>${icon("git-compare-arrows")} Comparar…</button></div></div></section>
    ${mine.length ? `<div class="hx-sec">Seus perfis</div><div class="pf-grid">${mine.map(card).join("")}</div>` : ""}
    <div class="hx-sec">Prontos</div><div class="pf-grid">${ready.map(card).join("")}</div></div></div>`;
}

export async function loadProfiles() {
  try { S.PROFILES = await call("profiles"); } catch { S.PROFILES = []; }
}

function dialog(title, body, okText, onOk, size = "") {
  const p = modal(`<div class="st-head"><h2>${esc(title)}</h2><button class="x" data-x aria-label="Fechar">${icon("x")}</button></div>
    <div class="st-pad">${body}<div class="err-t" id="pferr"></div>
    <div class="hx-cta" style="justify-content:flex-end"><button class="hx-btn ghost" data-x>Cancelar</button>${okText ? `<button class="hx-btn" id="pfok">${esc(okText)}</button>` : ""}</div></div>`, size);
  $$("[data-x]", p).forEach(b => b.onclick = closeModal);
  if (okText) $("#pfok").onclick = async () => {
    $("#pfok").disabled = true;
    try { if (await onOk() !== false) closeModal(); } catch (e) { $("#pferr").textContent = String(e); }
    const b = $("#pfok"); if (b) b.disabled = false;
  };
  return p;
}
const linesHTML = lines => lines.length ? `<ul class="pf-diff">${lines.map(l => `<li>${esc(l)}</li>`).join("")}</ul>` : `<p class="mut">Nenhuma diferença: as preferências já estão assim.</p>`;
const nameOf = slug => (S.PROFILES || []).find(p => p.slug === slug)?.name || slug;

async function refresh() { await loadProfiles(); await reload(); }

async function useDialog(slug) {
  const lines = await call("profile_compare", { a: "atual", b: slug });
  dialog(`Usar «${nameOf(slug)}»`, `<p class="mut" style="margin-top:0">O que muda nas suas preferências:</p>${linesHTML(lines)}`, "Usar este perfil", async () => {
    const r = await call("profile_apply", { slug, only: null });
    await loadProfiles();
    await afterRestore(r);
  }, "wide");
}

async function partDialog(slug) {
  const d = await call("profile_get", { slug });
  const rows = d.touched.map(m => `<label class="chk"><input type="checkbox" value="${esc(m)}" ${m === "nvim" ? "checked" : ""}> ${esc(modName(m))} <small class="mut">${d.profile.modules.includes(m) ? "" : "(o perfil desabilita)"}</small></label>`).join("");
  dialog(`Pegar parte de «${d.profile.name}»`, `<p class="mut" style="margin-top:0">Só os programas marcados recebem o que o perfil tem (habilitado ou não, opções, estilos e versão fixada). O resto fica como está.</p><div class="pf-part">${rows}</div>`, "Aplicar só esses", async () => {
    const only = $$(".pf-part input:checked").map(i => i.value);
    if (!only.length) { $("#pferr").textContent = "Marque pelo menos um programa."; return false; }
    await afterRestore(await call("profile_apply", { slug, only }));
  });
}

function saveDialog(slug = null, current = null) {
  const icons = ICONS.map((ic, i) => `<button class="pf-icb ${(current ? current.icon === ic : i === 0) ? "on" : ""}" data-ic="${ic}" aria-label="${ICON_OF[ic] || ic}">${pfIcon(ic)}</button>`).join("");
  const p = dialog(slug ? "Renomear perfil" : "Salvar o atual como perfil", `
    ${slug ? "" : '<p class="mut" style="margin-top:0">Guarda os programas habilitados, as opções, os estilos e as versões fixadas de agora.</p>'}
    <label class="pf-lbl">Nome<input class="field" id="pfname" value="${esc(current?.name || "")}" placeholder="ex.: Maratona, Faculdade, Trabalho"></label>
    <label class="pf-lbl">Descrição<input class="field" id="pfdesc" value="${esc(current?.description || "")}" placeholder="opcional"></label>
    <div class="pf-lbl">Ícone<div class="pf-icons">${icons}</div></div>`, slug ? "Salvar" : "Salvar perfil", async () => {
    const name = $("#pfname").value.trim();
    if (!name) { $("#pferr").textContent = "Dê um nome ao perfil."; return false; }
    const icon = $(".pf-icb.on")?.dataset.ic || "★", description = $("#pfdesc").value;
    if (slug) await call("profile_rename", { slug, name, description, icon });
    else { await call("profile_save", { name, description, icon, slug: null }); toast(`Perfil «${name}» salvo.`); }
    await refresh();
  });
  $$(".pf-icb", p).forEach(b => b.onclick = () => { $$(".pf-icb", p).forEach(x => x.classList.toggle("on", x === b)); });
  setTimeout(() => $("#pfname")?.focus(), 30);
}

function importDialog() {
  const p = dialog("Importar perfil", `<p class="mut" style="margin-top:0">Escolha um arquivo <code>.hiraku-perfil.toml</code> exportado (seu ou de outra pessoa) ou cole o texto. Ele entra como um perfil novo; nada muda até você usá-lo.</p>
    <input type="file" id="pffile" accept=".toml,text/plain"><textarea class="field pf-text" id="pftext" placeholder="ou cole aqui o conteúdo do perfil"></textarea>`, "Importar", async () => {
    const text = $("#pftext").value.trim();
    if (!text) { $("#pferr").textContent = "Escolha um arquivo ou cole o texto."; return false; }
    const r = await call("profile_import", { text });
    toast(`Perfil importado: ${r.slug}`);
    r.warnings.forEach(w => toast("Aviso: " + w));
    await refresh();
  }, "wide");
  $("#pffile", p).onchange = async e => { const f = e.target.files[0]; if (f) $("#pftext").value = await f.text(); };
}

function compareDialog() {
  const opts = sel => `<option value="atual" ${sel === "atual" ? "selected" : ""}>Preferências atuais</option>` + (S.PROFILES || []).map(p => `<option value="${esc(p.slug)}" ${sel === p.slug ? "selected" : ""}>${esc(p.name)}</option>`).join("");
  const first = (S.PROFILES || [])[0]?.slug || "atual";
  const p = dialog("Comparar", `<div class="pf-cmp"><select class="field" id="pfa">${opts("atual")}</select><span>→</span><select class="field" id="pfb">${opts(first)}</select></div><div id="pfres"></div>`, "", null, "wide");
  const run = async () => { try { $("#pfres").innerHTML = linesHTML(await call("profile_compare", { a: $("#pfa").value, b: $("#pfb").value })); } catch (e) { $("#pfres").textContent = String(e); } };
  $("#pfa", p).onchange = run; $("#pfb", p).onchange = run;
  run();
}

/** Cliques da página (bindView). */
export async function profilesClick(t) {
  const d = t.dataset;
  try {
    if ("pfnew" in d) return saveDialog();
    if ("pfimp" in d) return importDialog();
    if ("pfcmp" in d) return compareDialog();
    if (d.pfuse) return await useDialog(d.pfuse);
    if (d.pfpart) return await partDialog(d.pfpart);
    if (d.pfdup) { const s = await call("profile_duplicate", { slug: d.pfdup }); toast(`Cópia criada: ${nameOf(d.pfdup)} (cópia)`); await refresh(); return s; }
    if (d.pfexp) {
      const r = await call("profile_export", { slug: d.pfexp });
      let copied = false;
      try { await navigator.clipboard.writeText(r.text); copied = true; } catch { /* sem área de transferência */ }
      return toast(`Exportado para ${r.path}${copied ? " (e copiado)" : ""}`);
    }
    if (d.pfupd) {
      return dialog("Atualizar perfil", `<p style="margin-top:0">«${esc(nameOf(d.pfupd))}» passa a ter as preferências de agora (programas, opções, estilos, versões fixadas).</p>`, "Atualizar", async () => {
        const p = (S.PROFILES || []).find(x => x.slug === d.pfupd);
        await call("profile_save", { name: p.name, description: p.description, icon: p.icon, slug: d.pfupd });
        toast(`«${p.name}» atualizado.`);
        await refresh();
      });
    }
    if (d.pfren) return saveDialog(d.pfren, (S.PROFILES || []).find(x => x.slug === d.pfren));
    if (d.pfdel) {
      return dialog("Apagar perfil", `<p style="margin-top:0">Apagar «${esc(nameOf(d.pfdel))}»? As suas preferências atuais não mudam.</p>`, "Apagar", async () => {
        await call("profile_delete", { slug: d.pfdel }); toast("Perfil apagado."); await refresh();
      });
    }
  } catch (e) { fail(e); }
}
