// Sugestões do relatório do sync ("o que fazer"): botões e o que cada um faz.
// O texto vem do backend (crates/hiraku-core/src/advice.rs).
import { closeModal, modal } from "./modal.js";
import { call } from "../core/backend.js";
import { $$, esc } from "../core/dom.js";
import { S } from "../core/state.js";
import { fail, toast } from "../core/util.js";
import { icon } from "../core/icons.js";

const LABEL = {
  retry: "Tentar de novo", sudo: "Sincronizar com a senha", mode_user: "Usar só no meu usuário", health: "Verificar integridade",
  conflicts: "Resolver conflitos", registry: "Buscar registry novo", pin: "Fixar versão", log: "Ver o log",
  enable_prereqs: "Instalar pré-requisitos", disable: "Desabilitar",
};

/** Bloco com o texto da sugestão e os botões (para o resumo do sync e Atualizações). */
export function adviceHTML(m, cls = "") {
  if (!m.advice) return "";
  const acts = (m.advice.actions || []).filter(a => LABEL[a]).map((a, i) =>
    `<button class="hx-btn ${i ? "ghost" : ""} sm" data-adv="${a}" data-mod="${esc(m.id)}">${LABEL[a]}</button>`).join("");
  return `<div class="adv ${cls}"><p>${esc(m.advice.text)}</p>${acts ? `<div class="adv-acts">${acts}</div>` : ""}</div>`;
}

function logModal(module) {
  const lines = (S.LASTLOG || []).filter(l => !module || l.module === module || l.module === "hiraku");
  const p = modal(`<div class="st-head"><h2>Log${module ? ` de ${esc(module)}` : ""}</h2><button class="x" data-x aria-label="Fechar">${icon("x")}</button></div>
    <div class="st-pad"><p class="mut" style="margin-top:0">Do último sync feito por esta janela. O log completo fica em <code>sync.log</code> na pasta de estado.</p>
    <pre class="diff dk-fulllog">${lines.length ? lines.map(l => `<span class="${l.kind === "conflict" ? "d" : l.kind === "skipped" ? "h" : ""}">${esc(l.line)}</span>`).join("") : "(nada registrado nesta janela)"}</pre>
    <div class="hx-cta" style="justify-content:flex-end"><button class="hx-btn" data-x>Fechar</button></div></div>`, "wide");
  $$("[data-x]", p).forEach(b => b.onclick = closeModal);
}

/** Executa a ação de uma sugestão para o módulo. */
export async function runAdvice(action, module) {
  const [{ runSync }, { go, reload }, { healthOpen }, { pinDialog }, { action: appAction }] = await Promise.all([
    import("../core/sync.js"), import("../core/app.js"), import("../dialogs/health.js"), import("../dialogs/pin.js"), import("../core/events.js")]);
  try {
    switch (action) {
      case "retry": case "sudo": return runSync(module || null);
      case "mode_user":
        await call("set_mode", { mode: "user" });
        toast("Modo: só no meu usuário (tudo em ~/.local, sem senha).");
        await reload();
        return runSync(module || null);
      case "health": return healthOpen();
      case "conflicts": return go("conflicts");
      case "registry": return appAction("registry");
      case "pin": return pinDialog(module);
      case "log": return logModal(module);
      case "enable_prereqs":
        if (!S.SNAP.settings.modules.includes("dev-prereqs")) await call("toggle_module", { id: "dev-prereqs" });
        await reload();
        return runSync(null);
      case "disable":
        await call("toggle_module", { id: module });
        toast(`${module}: desabilitado.`);
        return reload();
    }
  } catch (e) { fail(e); }
}
