// Atualização do próprio app.
import { closeModal, modal } from "../components/modal.js";
import { call, T } from "./backend.js";
import { $, $$, esc } from "./dom.js";
import { S, UI } from "./state.js";
import { fail, toast } from "./util.js";
import { icon } from "./icons.js";

export const REPO = "IcaropLira/HirakuSetupManager";
export function isNewer(a, b) {
  const p = v => String(v).replace(/^v/i, "").split(/[.+-]/).map(n => parseInt(n, 10) || 0);
  const x = p(a), y = p(b);
  for (let i = 0; i < 3; i++) if ((x[i] || 0) !== (y[i] || 0)) return (x[i] || 0) > (y[i] || 0);
  return false;
}
export async function latestRelease() {
  const r = await fetch(`https://api.github.com/repos/${REPO}/releases/latest`, { headers: { Accept: "application/vnd.github+json" } });
  if (!r.ok) throw new Error(`o GitHub respondeu ${r.status}`);
  return r.json();
}
// Sem latest.json (release publicada sem a assinatura do atualizador), o app não
// consegue se instalar sozinho: confere a última release e oferece o download.
export async function manualCheck(manual) {
  let rel;
  try { rel = await latestRelease(); }
  catch (e) { if (manual) fail("Não consegui verificar atualizações: " + e.message); return; }
  if (!isNewer(rel.tag_name, S.INFO.version)) { if (manual) toast(`Você já está na versão mais nova (v${S.INFO.version}).`); return; }
  S.APP_UPDATE = { manual: rel, version: rel.tag_name.replace(/^v/i, "") };
  appUpdateBadge();
  if (manual) manualUpdateDialog(); else toast(`Versão ${S.APP_UPDATE.version} disponível — veja no rodapé.`);
}
export function manualUpdateDialog() {
  const rel = S.APP_UPDATE.manual;
  const want = { linux: [/\.deb$/, /\.rpm$/, /\.AppImage$/], macos: [/\.dmg$/], windows: [/-setup\.exe$/, /\.msi$/] }[S.INFO.os] || [];
  const kind = n => /\.deb$/.test(n) ? "Ubuntu / Debian (.deb)" : /\.rpm$/.test(n) ? "Fedora (.rpm)" : /\.AppImage$/.test(n) ? "Qualquer Linux (.AppImage)"
    : /\.dmg$/.test(n) ? "macOS (.dmg)" : /\.exe$/.test(n) ? "Windows (instalador .exe)" : /\.msi$/.test(n) ? "Windows (.msi)" : n;
  const assets = (rel.assets || []).filter(a => want.some(r => r.test(a.name)));
  const p = modal(`<div class="st-head"><h2>Versão ${esc(S.APP_UPDATE.version)} disponível</h2><button class="x" data-x aria-label="Fechar">${icon("x")}</button></div>
    <div class="st-pad"><p style="margin-top:0">Você tem a ${esc(S.INFO.version)}. Esta versão ainda não se instala sozinha: baixe o instalador e abra — suas configurações continuam.</p>
    <div class="dl-list">${assets.map(a => `<button class="radio" data-url="${esc(a.browser_download_url)}"><i></i>${esc(kind(a.name))}<span class="mut">${(a.size / 1048576).toFixed(1)} MB</span></button>`).join("") || '<p class="mut">Nenhum instalador para este sistema nessa release.</p>'}</div>
    ${S.INFO.os === "linux" ? '<p class="mut" style="font-size:12px">Instalou pelo repositório do dnf? Então é só <code>sudo dnf upgrade hiraku-setup-manager</code>.</p>' : ""}
    <div class="hx-cta" style="justify-content:flex-end"><button class="hx-btn ghost" data-url="${esc(rel.html_url)}">Ver a release</button><button class="hx-btn" data-x>Fechar</button></div></div>`, "small");
  $$("[data-x]", p).forEach(b => b.onclick = closeModal);
  $$("[data-url]", p).forEach(b => b.onclick = () => call("open_url", { url: b.dataset.url }).then(() => toast("Abrindo no navegador…")).catch(fail));
}
export async function checkAppUpdate(manual) {
  const U = T && T.updater;
  if (!U) { if (manual) toast("A atualização do app só funciona no app instalado."); return; }
  if (S.APP_UPDATE && S.APP_UPDATE.manual) return manual ? manualUpdateDialog() : undefined;
  if (S.APP_UPDATE && S.APP_UPDATE.ready) return appUpdateReady();
  let up;
  try { up = await U.check(); }
  catch (e) { return manualCheck(manual); }
  if (!up) { if (manual) toast("Você já está na versão mais nova."); return; }
  S.APP_UPDATE = { update: up, version: up.version, ready: false };
  if (!manual && UI.autoApp !== false) {
    try {
      await up.download();
      S.APP_UPDATE.ready = true;
      appUpdateBadge();
      toast(`Versão ${up.version} baixada. Reinicie quando quiser (rodapé).`);
    } catch (e) { S.APP_UPDATE = null; }
    return;
  }
  appUpdateDialog();
}
export function appUpdateBadge() {
  const a = $("#chkup");
  a.textContent = S.APP_UPDATE.manual ? `Baixar a v${S.APP_UPDATE.version}` : `Reiniciar para atualizar (v${S.APP_UPDATE.version})`;
  a.classList.add("upready");
}
export function appUpdateReady() {
  const p = modal(`<div class="st-head"><h2>Atualização pronta</h2><button class="x" data-x aria-label="Fechar">${icon("x")}</button></div><div class="st-pad"><p>A versão <b>${esc(S.APP_UPDATE.version)}</b> já foi baixada (você tem ${esc(S.INFO.version)}).</p>${S.APP_UPDATE.update.body ? `<p class="mut">${esc(S.APP_UPDATE.update.body)}</p>` : ""}<div class="hx-cta" style="justify-content:flex-end"><button class="hx-btn ghost" data-x>Depois</button><button class="hx-btn" id="upok">Reiniciar e atualizar</button></div></div>`, "small");
  $$("[data-x]", p).forEach(b => b.onclick = closeModal);
  $("#upok").onclick = async () => {
    if (S.SYNC) { toast("Espere o sync terminar."); return; }
    $("#upok").disabled = true;
    try { await S.APP_UPDATE.update.install(); await T.process.relaunch(); }
    catch (e) { $("#upok").disabled = false; fail("Falha ao instalar: " + e); }
  };
}
export function appUpdateDialog() {
  const up = S.APP_UPDATE.update;
  const p = modal(`<div class="st-head"><h2>Atualização disponível</h2><button class="x" data-x aria-label="Fechar">${icon("x")}</button></div><div class="st-pad"><p>Versão <b>${esc(up.version)}</b> (você tem ${esc(S.INFO.version)}).</p>${up.body ? `<p class="mut">${esc(up.body)}</p>` : ""}<div class="pbar" id="upb" hidden><i style="width:0"></i></div><div class="hx-cta" style="justify-content:flex-end"><button class="hx-btn ghost" data-x>Depois</button><button class="hx-btn" id="upok">Baixar e reiniciar</button></div></div>`, "small");
  $$("[data-x]", p).forEach(b => b.onclick = closeModal);
  $("#upok").onclick = async () => {
    $("#upok").disabled = true; $("#upb").hidden = false;
    let total = 0, done = 0;
    try {
      await up.download(ev => {
        if (ev.event === "Started") total = ev.data.contentLength || 0;
        if (ev.event === "Progress") { done += ev.data.chunkLength; if (total) $("#upb i").style.width = (100 * done / total) + "%"; }
      });
      S.APP_UPDATE.ready = true;
      await up.install();
      await T.process.relaunch();
    } catch (e) { $("#upok").disabled = false; fail("Falha na atualização: " + e); }
  };
}
