// Página Atualizações.
import { adviceHTML } from "../components/advice.js";
import { applogo, STATUS, UPDATES } from "../core/consts.js";
import { esc } from "../core/dom.js";
import { logoTile } from "../core/icons.js";
import { S, UI } from "../core/state.js";
import { ago, modInfo } from "../core/util.js";

export function viewUpdates() {
  const rep = S.SNAP.report, every = S.SNAP.scheduled ? UI.every : null;
  const seg = UPDATES.map(([v, t]) => `<button class="${(S.SNAP.scheduled ? v === every : v === null) ? "on" : ""}" data-every="${v ?? ""}">${t}</button>`).join("");
  const repRows = rep ? rep.modules.map(m => {
    const [ic, cls, txt] = STATUS[m.status] || ["•", "", m.status];
    const details = [m.error, ...m.configs.filter(c => c.outcome !== "Unchanged").map(c => `${c.outcome}: ${c.dest}`), ...m.hooks.map(h => `hook ${h.name}: ${h.outcome}`)].filter(Boolean);
    return `<div class="hx-li">${logoTile(`mod:${m.id}`, "sm")}<div><b>${esc(modInfo(m.id)?.name || m.id)} <span class="hx-dot inl ${cls}" title="${esc(txt)}">${ic}</span> <span class="mut" style="font-weight:400">${esc(m.detail || txt)}</span></b>${details.map(d => `<small title="${esc(d)}">${esc(d)}</small>`).join("")}${adviceHTML(m, "sm")}</div></div>`;
  }).join("") : `<small class="mut">Nenhum sync ainda.</small>`;
  return `<div class="hx-wrap"><div class="hx-main">
    <section class="hx-hero sm"><div class="hx-logo">${applogo()}</div><div class="hx-hmain"><h2>Atualizações</h2><p class="mut">Programas, configs do registry e o próprio app.</p>
    <div class="hx-cta"><button class="hx-btn" data-act="sync" ${S.SYNC ? "disabled" : ""}>${S.SYNC ? "Sincronizando…" : "Verificar e aplicar agora"}</button><button class="hx-btn ghost" data-act="review">Ver o que vai mudar</button><button class="hx-btn ghost" data-act="appupdate">Atualizar o app</button></div></div></section>
    <div class="hx-sec">Atualização automática</div>
    <div class="glass" style="padding:6px 22px"><div class="st-row"><div class="st-lbl"><b>Rodar o sync sozinho</b><small>Em segundo plano (systemd/launchd/Agendador). Nunca pede senha nem sobrescreve arquivo seu: vira conflito.</small></div><div class="seg">${seg}</div></div></div>
    <div class="hx-sec">Último sync <span class="n">${rep ? ago(rep.finished_at) : "nunca"}</span></div>
    <div class="hx-panel">${rep && rep.notes.length ? rep.notes.map(n => `<div class="hx-li"><span class="hx-dot">i</span><div><small>${esc(n)}</small></div></div>`).join("") : ""}${repRows}</div></div>
    <aside class="hx-rail"><div class="hx-panel"><h6>Registry</h6><dl class="kv"><dt>versão</dt><dd>v${S.INFO.registry_version}</dd><dt>origem</dt><dd>${esc(S.INFO.registry_source)}</dd></dl>
    <div class="hx-cta" style="margin-top:10px"><button class="hx-btn ghost sm" data-act="registry">Buscar registry novo</button></div></div>
    <div class="hx-panel"><h6>Este app</h6><dl class="kv"><dt>versão</dt><dd>v${esc(S.INFO.version)}</dd><dt>automático</dt><dd>${UI.autoApp !== false ? "ligado" : "desligado"}</dd>${S.APP_UPDATE ? `<dt>nova</dt><dd>v${esc(S.APP_UPDATE.version)}${S.APP_UPDATE.ready ? " (baixada)" : ""}</dd>` : ""}</dl><div class="hx-cta" style="margin-top:10px"><button class="hx-btn ghost sm" data-act="appupdate">Verificar</button></div></div></aside></div>`;
}
