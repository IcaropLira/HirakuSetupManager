// Página Início.
import { ring } from "../core/app.js";
import { applogo, STATUS } from "../core/consts.js";
import { esc } from "../core/dom.js";
import { PREV, S } from "../core/state.js";
import { ago, enabled, hasFailures, modInfo, optValue, row } from "../core/util.js";
import { recentHTML } from "./history.js";
import { icon, logo, logoTile, osKey } from "../core/icons.js";

export function viewHome() {
  const s = S.SNAP.settings, en = s.modules.length;
  const inst = s.modules.filter(id => row(id)?.installed).length;
  const rep = S.SNAP.report;
  const kitty = modInfo("kitty"), pal = kitty && optValue(kitty.options.find(o => o.key === "palette") || { default: "" }, s);
  const modeTxt = s.mode === "user" ? "só usuário" : s.mode === "system" ? "sistema (sudo)" : "automático";
  const hero = `<section class="hx-hero"><div class="hx-logo">${applogo()}</div><div class="hx-hmain">
    <h2>Seu setup</h2>
    <p class="mut">${en} módulo(s) mantidos em dia · modo ${modeTxt} · registry v${S.INFO.registry_version} (${esc(S.INFO.registry_source)})</p>
    <div class="hx-cta"><button class="hx-btn" data-act="sync" ${S.SYNC ? "disabled" : ""}>${icon("refresh-cw")} ${S.SYNC ? "Sincronizando…" : "Sincronizar agora"}</button>
    <button class="hx-btn ghost" data-act="review">${icon("eye")} Ver o que vai mudar</button></div>
    <div class="lnk-row hx-more"><button data-act="health">${icon("shield-check")} Verificar integridade</button><button data-act="wizard">${icon("wand-sparkles")} Refazer instalação…</button></div></div></section>`;
  const orbs = `<div class="hx-orbs">
    <button class="hx-orb" data-v="modules">${ring(en ? inst / en : 0, `${inst}/${en}`)}<small>instalados</small></button>
    <button class="hx-orb" data-v="conflicts">${ring(S.SNAP.conflicts.length ? 1 : 0, S.SNAP.conflicts.length)}<small>conflitos pendentes</small></button>
    <button class="hx-orb" data-v="updates">${ring(S.SNAP.scheduled ? 1 : 0, S.SNAP.scheduled ? "on" : "off")}<small>atualização automática</small></button>
    <button class="hx-orb" data-v="updates">${ring(rep && !hasFailures(rep) ? 1 : rep ? .5 : 0, rep ? (hasFailures(rep) ? "!" : "✓") : "–")}<small>último sync ${rep ? ago(rep.finished_at) : "nunca"}</small></button></div>`;
  const quick = [];
  if (kitty) {
    const pv = PREV["kitty.palette"]?.[pal];
    const dots = pv ? `<span class="swdots">${[1, 2, 3, 4, 5, 6].map(n => `<i style="background:${pv["color" + n]}"></i>`).join("")}</span>` : "";
    quick.push(`<button class="hx" data-goto="kitty"><span class="ic-tile">${icon("palette")}</span><b>Paleta do terminal</b><small>${esc(pal)} ${dots}</small></button>`);
    const op = optValue(kitty.options.find(o => o.key === "opacity") || { default: "100" }, s);
    quick.push(`<button class="hx" data-goto="kitty"><span class="ic-tile">${icon("droplet")}</span><b>Transparência</b><small>${op === "100" ? "sólido" : `${op}% de opacidade`}</small></button>`);
  }
  const eds = ["vim", "nvim"].filter(enabled).map(e => e === "nvim" ? "Neovim" : "Vim");
  const edLogos = ["vim", "nvim"].filter(enabled).map(e => logo(`mod:${e}`)).join("");
  quick.push(`<button class="hx" data-v="modules"><span class="ic-tile ${edLogos ? "logos" : ""}">${edLogos || icon("square-pen")}</span><b>Editores</b><small>${eds.length ? eds.join(" + ") : "nenhum habilitado"}</small></button>`);
  if (modInfo("shell")) quick.push(`<button class="hx" data-goto="shell"><span class="ic-tile logos">${logo("mod:shell")}</span><b>Shell</b><small>ao abrir: ${esc(optValue(modInfo("shell").options.find(o => o.key === "visualizer") || { default: "none" }, s))}</small></button>`);
  quick.push(`<button class="hx" data-v="updates"><span class="ic-tile">${icon("refresh-cw")}</span><b>Atualizações</b><small>${S.SNAP.scheduled ? "automáticas" : "manuais"}</small></button>`);
  quick.push(`<button class="hx" data-v="apps"><span class="ic-tile">${icon("layout-grid")}</span><b>Apps</b><small>instalar navegadores, editores, jogos…</small></button>`);
  quick.push(`<button class="hx" data-act="desktop"><span class="ic-tile">${icon("monitor")}</span><b>Área de trabalho</b><small>tema do sistema, papel de parede</small></button>`);

  const repList = rep ? rep.modules.map(m => {
    const [ic, cls, txt] = STATUS[m.status] || ["•", "", m.status];
    const name = modInfo(m.id)?.name || m.id;
    return `<div class="hx-li click" data-v="updates">${logoTile(`mod:${m.id}`, "sm")}<div><b>${esc(name)}</b><small class="st-${cls || "none"}">${esc(m.error || m.detail || txt)}</small></div><span class="hx-dot ${cls}" title="${esc(txt)}">${ic}</span></div>`;
  }).join("") : `<small class="mut">Nenhum sync ainda.</small>`;
  const rail = `<aside class="hx-rail">${recentHTML()}
    <div class="hx-panel"><h6>Último sync <span class="n">${rep ? ago(rep.finished_at) : ""}</span></h6>${repList}</div>
    <div class="hx-panel"><h6>Este computador</h6><dl class="kv"><dt>sistema</dt><dd class="os-dd">${logoTile(osKey(S.INFO.env_label), "xs", "os:linux")}${esc(S.INFO.env_label)}</dd><dt>modo</dt><dd>${modeTxt}</dd><dt>configs</dt><dd title="${esc(S.INFO.settings_file)}">${esc(S.INFO.settings_file)}</dd></dl>
    <div class="hx-cta" style="margin-top:10px"><button class="hx-btn ghost sm" data-act="opendir">Abrir pasta</button></div></div></aside>`;
  return `<div class="hx-wrap"><div class="hx-main">${hero}${orbs}<div class="hx-sec">Acesso rápido</div><div class="hx-grid">${quick.join("")}</div></div>${rail}</div>`;
}
