// Eventos da página (delegação de cliques) e ações.
import { runAdvice } from "../components/advice.js";
import { globalClick, globalIcons } from "../components/global-look.js";
import { DISC, discoverMods } from "../components/discover.js";
import { sectionsOf } from "../components/options.js";
import { applyPreset, fixAlias, STYLE } from "../components/presets.js";
import { go, reload, render } from "./app.js";
import { checkAppUpdate } from "./appupdate.js";
import { call } from "./backend.js";
import { $ } from "./dom.js";
import { S, saveUI, UI } from "./state.js";
import { runSync } from "./sync.js";
import { fail, modInfo, sortedSpecs, toast } from "./util.js";
import { healthOpen } from "../dialogs/health.js";
import { pinDialog } from "../dialogs/pin.js";
import { reviewOpen } from "../dialogs/review.js";
import { uninstallDialog } from "../dialogs/uninstall.js";
import { catOf } from "../views/custom.js";
import { historyClick } from "../views/history.js";
import { profilesClick } from "../views/profiles.js";
import { appsClick } from "../views/apps.js";
import { systemClick } from "../views/system.js";
import { hardwareClick } from "../views/hardware.js";
import { devicesClick } from "../views/devices.js";
import { maintenanceClick } from "../views/maintenance.js";
import { desktopChange, desktopClick } from "../components/desktop-look.js";
import { settingsOpen } from "../views/settings.js";
import { wzOpen } from "../views/wizard.js";

export function bindView() {
  const v = $("#view");
  v.onclick = async e => {
    const t = e.target.closest("[data-v],[data-act],[data-goto],[data-czmod],[data-czsec],[data-czcat],[data-filter],[data-modtag],[data-modclear],[data-exreview],[data-exrevoke],[data-exnew],[data-exopen],[data-pin],[data-apply],[data-cf],[data-resolve],[data-every],[data-link],[data-install],[data-uninstall],[data-preset],[data-fixalias],[data-hfilter],[data-hopen],[data-hdiff],[data-hundo],[data-hpoint],[data-hfile],[data-review],[data-adv],[data-pfnew],[data-pfimp],[data-pfcmp],[data-pfuse],[data-pfpart],[data-pfdup],[data-pfexp],[data-pfupd],[data-pfren],[data-pfdel],[data-glth],[data-glfont],[data-glfilter],[data-aptab],[data-apcat],[data-apreset],[data-apsrc],[data-apinst],[data-apupd],[data-aprm],[data-apinfo],[data-apoupd],[data-aporm],[data-apopin],[data-apclear],[data-apbatch],[data-apall],[data-aprepos],[data-apfpsetup],[data-aprefresh],[data-apflh],[data-aphit],[data-aphitinfo],[data-dkseg],[data-dkapply],[data-dklay],[data-sytab],[data-syscope],[data-syreload],[data-stadd],[data-strm],[data-svact],[data-hwkill],[data-mtfix],[data-mtgo],[data-mtclean],[data-mtbig],[data-mttrash],[data-mtapp],[data-mtreload],[data-dvapply],[data-dvoff],[data-dvpower],[data-dvmute],[data-dvrgb],[data-dvrgbp],[data-dvapp],[data-dvreload]");
    if (!t || !v.contains(t)) return;
    const d = t.dataset;
    if (d.v) return go(d.v);
    if (d.hfilter || d.hopen || d.hdiff || d.hundo || d.hpoint || d.hfile) return historyClick(t);
    if (d.goto) { S.CZ_MOD = d.goto; S.CZ_Q = ""; return go("custom"); }
    if (d.czmod) { S.CZ_MOD = d.czmod; S.CZ_Q = ""; render(); $("#view").scrollTop = 0; return; }
    if (d.czsec !== undefined) { S.CZ_SEC[S.CZ_MOD] = d.czsec; render(); return; }
    if (d.czcat !== undefined) {
      const m = modInfo(S.CZ_MOD), hasP = (m.presets || []).length > 0;
      const secs = sectionsOf(sortedSpecs([m])).filter(x => !(hasP && x === STYLE));
      if (discoverMods(m.id).length && !secs.includes(DISC)) secs.push(DISC);
      S.CZ_SEC[S.CZ_MOD] = secs.find(x => catOf(x) === d.czcat) || S.CZ_SEC[S.CZ_MOD];
      render(); return;
    }
    if (d.preset) return applyPreset(S.CZ_MOD, d.preset);
    if (t.hasAttribute("data-fixalias")) return fixAlias();
    if (d.filter) { S.MOD_FILTER = d.filter; return render(); }
    if (d.modtag !== undefined) { S.MOD_TAG = d.modtag; return render(); }
    if (d.exreview || d.exrevoke || d.exnew !== undefined || d.exopen !== undefined) return (await import("../views/extensions.js")).extensionsClick(t);
    if (t.hasAttribute("data-modclear")) { S.MOD_TAG = ""; S.MOD_Q = ""; S.MOD_FILTER = "all"; return render(); }
    if (d.pin) return pinDialog(d.pin);
    if (d.apply) return runSync(d.apply);
    if (d.review) return reviewOpen(d.review);
    if (d.adv) return runAdvice(d.adv, d.mod);
    if (d.glth || d.glfont || d.glfilter) return globalClick(t);
    if (Object.keys(d).some(k => /^ap(?!ply)/.test(k))) return appsClick(t);
    if (d.dkseg || d.dkapply || d.dklay) return desktopClick(t);
    if (d.hwkill) return hardwareClick(t);
    if (t.hasAttribute("data-mtreload")) { const m = await import("../views/maintenance.js"); m.forgetMaintenance(); return (await import("../views/system.js")).systemTab("maint"); }
    if (Object.keys(d).some(k => /^mt[A-Z]?[a-z]/.test(k))) return maintenanceClick(t);
    if (t.hasAttribute("data-dvreload")) { const m = await import("../views/devices.js"); m.forgetDevices(); return (await import("../views/system.js")).systemTab("devices"); }
    if (Object.keys(d).some(k => k.startsWith("dv"))) return devicesClick(t);
    if (Object.keys(d).some(k => /^(sy|st[a-z]|sv)/.test(k))) return systemClick(t);
    if (Object.keys(d).some(k => k.startsWith("pf"))) return profilesClick(t);
    if (d.cf) { S.CONFLICT_SEL = Number(d.cf); return render(); }
    if (d.resolve) {
      const c = S.SNAP.conflicts[S.CONFLICT_SEL];
      try { await call("resolve", { path: c.path, keepMine: d.resolve === "mine" }); toast(d.resolve === "mine" ? "Mantido o seu arquivo." : "Versão nova aplicada (backup feito)."); }
      catch (err) { fail(err); }
      return reload();
    }
    if ("every" in d) return setSchedule(d.every ? Number(d.every) : null);
    if (d.act) return action(d.act);
    const lk = e.target.closest("[data-link]");
    if (lk) return call("open_url", { url: lk.dataset.link }).catch(fail);
    const un = e.target.closest("[data-uninstall]");
    if (un) return uninstallDialog([un.dataset.uninstall]);
    const ins = e.target.closest("[data-install]");
    if (ins) return runSync(ins.dataset.install);
  };
  v.oninput = e => {
    const id = e.target.id;
    if (id !== "czq" && id !== "modq") return;
    if (id === "czq") S.CZ_Q = e.target.value; else S.MOD_Q = e.target.value;
    const pos = e.target.selectionStart;
    render();
    const q = $(`#${id}`);
    if (q) { q.focus(); q.setSelectionRange(pos, pos); }
  };
  v.onchange = async e => {
    const dc = e.target.closest(".dc-card");
    if (dc && e.target.matches("[data-bool]")) dc.classList.toggle("on", e.target.checked);
    const tg = e.target.closest("[data-toggle]");
    if (tg) {
      try { const on = await call("toggle_module", { id: tg.dataset.toggle }); toast(`${tg.dataset.toggle}: ${on ? "habilitado (vale no próximo sync)" : "desabilitado (o que foi instalado continua)"}`); }
      catch (err) { fail(err); }
      return reload();
    }
    if (e.target.id === "glicons") return globalIcons(e.target.checked);
    if (e.target.id === "czfor") { S.CZ_TAG = e.target.value; return render(); }
    if (e.target.dataset.dk || e.target.dataset.dklayadd) return desktopChange(e.target);
    if (e.target.id === "live") { UI.live = e.target.checked; saveUI(); toast(UI.live ? "Aplicar ao vivo: ligado" : "Aplicar ao vivo: desligado — revise e aplique quando quiser"); render(); }
  };
}
export async function action(a) {
  switch (a) {
    case "sync": return runSync(null);
    case "wizard": return wzOpen(false);
    case "opendir": return call("open_config_dir").catch(fail);
    case "registry":
      try { const note = await call("refresh_registry"); toast(note || "O registry já está na versão mais nova (ou não há registry remoto configurado)."); }
      catch (e) { fail(e); }
      return reload();
    case "appupdate": return checkAppUpdate(true);
    case "health": return healthOpen();
    case "desktop": S.CZ_MOD = "__desktop"; return go("custom");
    case "review": return reviewOpen(null);
    case "settings": return settingsOpen();
    case "about": return settingsOpen("about");
    case "keys": return settingsOpen("keys");
  }
}
export async function setSchedule(every) {
  try {
    const note = await call("set_schedule", { every });
    if (every) { UI.every = every; saveUI(); }
    toast(note);
  } catch (e) { fail(e); }
  reload();
}
