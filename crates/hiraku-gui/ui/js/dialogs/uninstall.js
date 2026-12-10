// Desinstalar módulos e o app.
import { closeModal, modal } from "../components/modal.js";
import { reload } from "../core/app.js";
import { call } from "../core/backend.js";
import { tile } from "../core/consts.js";
import { $, $$, esc } from "../core/dom.js";
import { fail, modInfo } from "../core/util.js";
import { icon } from "../core/icons.js";

export function reportList(reports) {
  const sec = (t, xs) => xs.length ? `<div class="un-sec"><b>${t} (${xs.length})</b><ul>${xs.slice(0, 40).map(x => `<li><code>${esc(x)}</code></li>`).join("")}${xs.length > 40 ? `<li class="mut">… e mais ${xs.length - 40}</li>` : ""}</ul></div>` : "";
  return reports.map(r => `<section class="hl-mod"><header>${tile(modInfo(r.module) || { id: r.module, name: r.module }, "sm")}<b>${esc((modInfo(r.module) || {}).name || r.module)}</b></header>
    ${sec("Apagados", r.removed)}${sec("Voltaram a ser o arquivo de antes do hiraku", r.restored)}${sec("Editados à mão (cópia no backup)", r.backed_up)}${sec("Mantidos (seus)", r.kept)}
    ${r.notes.map(n => `<div class="hl-it warn"><span class="hl-ic">!</span><div><small>${esc(n)}</small></div></div>`).join("")}
    ${!r.removed.length && !r.restored.length && !r.backed_up.length && !r.notes.length ? '<p class="mut small">Nada a desfazer.</p>' : ""}</section>`).join("");
}

export function uninstallDialog(ids) {
  const all = !ids.length, name = all ? "tudo" : ((modInfo(ids[0]) || {}).name || ids[0]);
  const p = modal(`<div class="st-head"><h2>Desinstalar ${esc(name)}?</h2><button class="x" data-x aria-label="Fechar">${icon("x")}</button></div>
    <div class="st-pad"><ul class="un-what">
      <li>As configurações que o hiraku escreveu saem; os arquivos que você tinha antes do hiraku voltam.</li>
      <li>Arquivos editados à mão saem com uma cópia na pasta de backups.</li>
      <li>Plugins e programas baixados pelo hiraku (em ~/.local) são apagados.</li>
      <li>Pacotes do sistema (dnf/apt/brew) ficam; o resumo mostra o comando para tirar.</li>
      ${all ? "" : "<li>O módulo sai da lista de habilitados.</li>"}
    </ul>
    <div class="hx-cta" style="justify-content:flex-end"><button class="hx-btn ghost" data-x>Cancelar</button><button class="hx-btn danger" id="un-go">Desinstalar</button></div></div>`, "small");
  $$("[data-x]", p).forEach(b => b.onclick = closeModal);
  $("#un-go").onclick = async () => {
    $("#un-go").disabled = true; $("#un-go").textContent = "Desinstalando…";
    try {
      const reports = await call("uninstall", { ids });
      await reload();
      const q = modal(`<div class="st-head"><h2>Desinstalado</h2><button class="x" data-x aria-label="Fechar">${icon("x")}</button></div><div class="st-pad hl">${reportList(reports) || '<p class="mut">Nada a desfazer.</p>'}<div class="hx-cta" style="justify-content:flex-end"><button class="hx-btn" data-x>Fechar</button></div></div>`, "wide");
      $$("[data-x]", q).forEach(b => b.onclick = closeModal);
    } catch (e) { closeModal(); fail(e); }
  };
}

export function uninstallAppDialog() {
  const p = modal(`<div class="st-head"><h2>Desinstalar o Hiraku Setup Manager?</h2><button class="x" data-x aria-label="Fechar">${icon("x")}</button></div>
    <div class="st-pad"><ul class="un-what">
      <li>Desinstala todos os programas e configurações do hiraku (os arquivos de antes dele voltam).</li>
      <li>Apaga as opções do app, o registry baixado e o sync agendado.</li>
      <li>Remove o app: o AppImage é apagado; o pacote .rpm/.deb pede a senha de administrador; no macOS vai para a Lixeira; no Windows abre o desinstalador.</li>
    </ul>
    <label class="chk"><input type="checkbox" id="un-keep" checked> Guardar os backups (arquivos antigos e editados)</label>
    <div class="hx-cta" style="justify-content:flex-end"><button class="hx-btn ghost" data-x>Cancelar</button><button class="hx-btn danger" id="un-go">Desinstalar tudo e o app</button></div></div>`, "small");
  $$("[data-x]", p).forEach(b => b.onclick = closeModal);
  $("#un-go").onclick = async () => {
    $("#un-go").disabled = true; $("#un-go").textContent = "Desinstalando…";
    try {
      const r = await call("uninstall_app", { keepBackups: $("#un-keep").checked });
      modal(`<div class="st-head"><h2>${r.app.done ? "Pronto, até mais!" : "Quase lá"}</h2></div><div class="st-pad hl">
        <div class="hl-sum ${r.app.done ? "ok" : ""}">${esc(r.app.message)}</div>
        ${r.app.command ? `<p>Rode no terminal:</p><pre class="un-cmd"><code>${esc(r.app.command)}</code></pre>` : ""}
        ${reportList(r.reports)}
        <div class="hx-cta" style="justify-content:flex-end"><button class="hx-btn" id="un-quit">Fechar o app</button></div></div>`, "wide");
      $("#un-quit").onclick = () => call("quit").catch(() => window.close());
    } catch (e) { closeModal(); fail(e); }
  };
}
