// Backend simulado para o navegador sem Tauri e para os testes de interface.
// Os testes injetam o catálogo real em window.MOCK_EXTRA.

export const MOCK = {
  listeners: {},
  settings: null,
  first: true,
  pal: { navy: ["#0b1220", "#dbeafe", ["#1e293b", "#f87171", "#4ade80", "#facc15", "#60a5fa", "#c084fc", "#22d3ee", "#e2e8f0"]], nord: ["#2e3440", "#d8dee9", ["#3b4252", "#bf616a", "#a3be8c", "#ebcb8b", "#81a1c1", "#b48ead", "#88c0d0", "#e5e9f0"]], dracula: ["#282a36", "#f8f8f2", ["#21222c", "#ff5555", "#50fa7b", "#f1fa8c", "#bd93f9", "#ff79c6", "#8be9fd", "#f8f8f2"]], gruvbox: ["#282828", "#ebdbb2", ["#282828", "#cc241d", "#98971a", "#d79921", "#458588", "#b16286", "#689d6a", "#a89984"]], catppuccin: ["#1e1e2e", "#cdd6f4", ["#45475a", "#f38ba8", "#a6e3a1", "#f9e2af", "#89b4fa", "#f5c2e7", "#94e2d5", "#bac2de"]], purple: ["#17111f", "#e9d5ff", ["#2e1f42", "#f472b6", "#86efac", "#fde68a", "#a78bfa", "#e879f9", "#67e8f9", "#ede9fe"]], solarized_light: ["#fdf6e3", "#586e75", ["#073642", "#dc322f", "#859900", "#b58900", "#268bd2", "#d33682", "#2aa198", "#eee8d5"]], sunset: ["#1c1419", "#f6e8e0", ["#3b2a31", "#ff6b6b", "#c3e88d", "#ffcb6b", "#ff8a5b", "#f78c6c", "#89ddff", "#f6e8e0"]]},
  cat() {
    const o = (key, kind, def, description) => ({ module: "kitty", key, kind, default: def, description });
    const m = (id, name, description, requires = [], options = []) => ({ id, name, description, supported: true, requires, options });
    const list = [
      m("bat", "bat", "Substituto do cat com realce de sintaxe"),
      m("font-jetbrains-mono", "JetBrainsMono Nerd Font", "Fonte com ícones (Nerd Font) usada pelo kitty, vim e nvim"),
      m("icaro-themes", "Temas do Ícaro", "Colorschemes compartilhados pelo vim e pelo nvim (90 arquivos)"),
      m("kitty", "kitty", "Terminal com aceleração de GPU, com paleta e transparência configuráveis", ["font-jetbrains-mono"], [o("palette", { type: "choice", data: Object.keys(this.pal) }, "navy", "Paleta de cores (arquivos em files/palettes)"), o("opacity", { type: "number", data: { min: 30, max: 100, divisor: 100 } }, "80", "Opacidade do fundo, em % (100 = sólido)"), o("blur", { type: "number", data: { min: 0, max: 64, divisor: 1 } }, "18", "Desfoque do fundo (0 = desligado)")]),
      m("nvim", "Neovim", "Neovim com lazy.nvim, LSP, temas do Ícaro e autocomplete", ["icaro-themes", "font-jetbrains-mono"]),
      m("shell", "Shell (bash/zsh)", "Bloco no .bashrc/.zshrc, aliases, starship e o visualizer de boas-vindas", [], [{ module: "shell", key: "visualizer", kind: { type: "choice", data: ["none", "fastfetch", "neofetch"] }, default: "none", description: "Programa exibido ao abrir um shell" }, { module: "shell", key: "fastfetch_color", kind: { type: "text" }, default: "@33", description: "Cor do fastfetch (código do --color)" }]),
      m("starship", "starship", "Prompt rápido e configurável"),
      m("tmux", "tmux", "Multiplexador de terminal (prefixo Ctrl+A)"),
      m("vim", "Vim", "Vim com tema, plugins (airline, nerdtree, coc...) e wrapper", ["icaro-themes", "font-jetbrains-mono"]),
    ].map(x => (window.MOCK_EXTRA && window.MOCK_EXTRA.catalog[x.id]) || x);
    if (window.MOCK_EXTRA) list.push(...Object.values(window.MOCK_EXTRA.catalog).filter(x => !list.some(y => y.id === x.id)));
    return list;
  },
  report: null,
  // ---- perfis simulados (o backend de verdade é crates/hiraku-core/src/profiles.rs)
  BUILTIN_PROFS: [
    { slug: "pronto-competicao", builtin: true, name: "Programação competitiva", icon: "⚔", description: "Vim e Neovim afiados para maratona, kitty, tmux e JetBrains Mono.", modules: ["kitty", "tmux", "shell", "vim", "nvim", "font-jetbrains-mono"], options: { nvim: { perfil: "competicao" }, vim: { perfil: "competicao" } } },
    { slug: "pronto-escrita", builtin: true, name: "Escrita", icon: "✎", description: "Editor limpo para texto e Markdown.", modules: ["kitty", "shell", "nvim", "glow"], options: { nvim: { perfil: "escrita" }, kitty: { palette: "paper" } } },
    { slug: "pronto-minimalista", builtin: true, name: "Minimalista", icon: "○", description: "Neovim leve, kitty e tmux.", modules: ["kitty", "tmux", "shell", "nvim"], options: { nvim: { perfil: "leve" } } },
  ],
  profList() { return [...(this.userProfs || []), ...this.BUILTIN_PROFS]; },
  prof(slug) { const p = this.profList().find(x => x.slug === slug); if (!p) throw `o perfil '${slug}' não existe`; return p; },
  // ---- linha do tempo simulada (o backend de verdade é crates/hiraku-core/src/history.rs)
  hist: [],
  clone: x => JSON.parse(JSON.stringify(x)),
  describe(b, a) {
    const lines = [], mods = new Set(), cat = this.cat(), name = id => (cat.find(m => m.id === id) || { name: id }).name;
    a.modules.filter(m => !b.modules.includes(m)).forEach(m => { lines.push(`${name(m)} habilitado`); mods.add(m); });
    b.modules.filter(m => !a.modules.includes(m)).forEach(m => { lines.push(`${name(m)} desabilitado`); mods.add(m); });
    for (const id of new Set([...Object.keys(b.options), ...Object.keys(a.options)])) {
      const bo = b.options[id] || {}, ao = a.options[id] || {}, specs = (cat.find(m => m.id === id) || { options: [] }).options;
      for (const k of new Set([...Object.keys(bo), ...Object.keys(ao)])) {
        const sp = specs.find(o => o.key === k) || { default: "" }, eff = v => v ?? sp.default;
        if (eff(bo[k]) === eff(ao[k])) { if (bo[k] !== ao[k]) mods.add(id); continue; }
        const txt = v => { const r = eff(v), l = (sp.labels || {})[r] || (r === "true" ? "ligado" : r === "false" ? "desligado" : r); return v === undefined ? `${l} (padrão)` : l; };
        lines.push(`${name(id)} · ${sp.label || k}: ${txt(bo[k])} → ${txt(ao[k])}`); mods.add(id);
      }
    }
    if (b.mode !== a.mode) lines.push(`Modo de instalação: ${b.mode || "automático"} → ${a.mode || "automático"}`);
    return [lines, [...mods]];
  },
  // área de trabalho, inicialização e serviços (backend simulado)
  sysState() {
    return this.sys ||= {
      desktop: { color_scheme: "default", accent_color: "blue", gtk_theme: "Adwaita", wallpaper: "/usr/share/backgrounds/praia.jpg", font: "Cantarell 11", animations: "true",
        idle_delay: "300", sleep_ac: "nothing", power_button: "suspend", mouse_speed: "0", mouse_natural: "false", tp_tap: "true", kb_layouts: "br,us" },
      dv: {
        displays: [
          { name: "eDP-1", connected: true, enabled: true, primary: true, width: 1920, height: 1080, x: 0, y: 0, rotation: "normal", refresh: 60, scale: 1.25,
            modes: [{ width: 1920, height: 1080, rates: [60, 48], preferred: true }, { width: 1600, height: 900, rates: [60], preferred: false }, { width: 1280, height: 720, rates: [60], preferred: false }] },
          { name: "HDMI-1", connected: true, enabled: true, primary: false, width: 2560, height: 1440, x: 1920, y: 0, rotation: "normal", refresh: 144, scale: 1,
            modes: [{ width: 2560, height: 1440, rates: [144, 120, 60], preferred: true }, { width: 1920, height: 1080, rates: [144, 60], preferred: false }] },
        ],
        power: "balanced",
        out: [{ name: "alsa_output.pci.analog-stereo", description: "Alto-falantes", volume: 60, mute: false, default: true }, { name: "bluez_output.fone", description: "Fone Bluetooth", volume: 40, mute: false, default: false }],
        in: [{ name: "alsa_input.pci.analog-stereo", description: "Microfone interno", volume: 80, mute: false, default: true }],
        rgb: [{ id: 0, name: "ASUS Aura Motherboard", kind: "Placa-mãe", modes: ["Static", "Breathing"], mode: "Static" }, { id: 1, name: "Corsair Vengeance RGB", kind: "Memória", modes: ["Static"], mode: "Static" }],
      },
      startup: [
        { id: "org.gnome.Evolution-alarm-notify.desktop", name: "Lembretes do Evolution", comment: "Avisos da agenda", exec: "/usr/libexec/evolution-alarm-notify", enabled: true, origin: "system", applies: true },
        { id: "discord.desktop", name: "Discord", comment: "", exec: "discord --start-minimized", enabled: true, origin: "user", applies: true },
        { id: "xfce4-clipman.desktop", name: "Clipman", comment: "", exec: "xfce4-clipman", enabled: true, origin: "system", applies: false },
      ],
      services: [
        { unit: "pipewire.service", description: "PipeWire Multimedia Service", state: "enabled", active: "active", sub: "running", hiraku: false },
        { unit: "syncthing.service", description: "Syncthing - Open Source Continuous File Synchronization", state: "disabled", active: "inactive", sub: "dead", hiraku: false },
        { unit: "hiraku-sync.service", description: "Hiraku: sincroniza o setup", state: "static", active: "inactive", sub: "dead", hiraku: true },
      ],
    };
  },
  sysGet(key) {
    const st = this.sysState(), [k, id, f] = key.split("|");
    if (k === "dk") return st.desktop[id];
    if (k === "dp") { const x = st.dv.displays.find(d => d.name === id); return x.enabled ? `${x.width}x${x.height}@${x.refresh.toFixed(2)}|${x.rotation}|${x.x},${x.y}|${x.scale ?? ""}|on` : "off"; }
    if (k === "pw") return st.dv.power;
    if (k === "ex") return (st.ext || []).find(e => e.id === id)?.state === "allowed" ? "d" : null;
    if (k === "st") { const it = st.startup.find(x => x.id === id); return it ? (it.enabled ? "on" : "off") : null; }
    if (k === "sv") return st.services.find(x => x.unit === id)?.[f];
    if (k === "tr") return this.mt.big.some(b => b.path === id) ? "aqui" : "lixeira";
    if (k === "ln") return this.mt.links ? "/opt/x" : null;
  },
  sysPut(key, v) {
    const st = this.sysState(), [k, id, f] = key.split("|");
    if (k === "dk") st.desktop[id] = v;
    if (k === "dp") {
      const x = st.dv.displays.find(d => d.name === id);
      if (v === "off") x.enabled = false;
      else { const [m, rot, pos, sc] = v.split("|"), [wh, r] = m.split("@"), [w, h] = wh.split("x"), [px, py] = pos.split(","); Object.assign(x, { enabled: true, width: +w, height: +h, refresh: +r, rotation: rot, x: +px, y: +py, scale: sc ? +sc : null }); }
    }
    if (k === "pw") st.dv.power = v;
    if (k === "ex") { const e = (st.ext || []).find(x => x.id === id); if (e) e.state = v ? "allowed" : "pending"; }
    if (k === "st") {
      const it = st.startup.find(x => x.id === id);
      if (v == null) st.startup = st.startup.filter(x => x.id !== id);
      else if (it) it.enabled = v === "on";
      else st.startup.push({ id, name: id.replace(/\.desktop$/, ""), comment: "", exec: "", enabled: v === "on", origin: "user", applies: true });
    }
    if (k === "sv") { const u = st.services.find(x => x.unit === id); u[f] = v; }
    if (k === "tr" && v === "aqui") this.mt.big.push({ path: id, size: 1e9, days: 1, hidden: false });
    if (k === "ln") this.mt.links = v ? 1 : 0;
  },
  sysRec(title, changes, system, extra = {}) {
    const id = (this.hist[0]?.id || 0) + 1;
    this.hist.unshift({ id, at: Math.floor(Date.now() / 1000), kind: "system", title, source: "app", changes, modules: [], before: null, after: null, files: [], system, ...extra });
    return this.hist[0];
  },
  rec(kind, before, after, title, extra = {}) {
    const [changes, modules] = this.describe(before, after);
    const auto = changes.length === 1 ? changes[0] : modules.length === 1 ? `${modules[0]}: ${changes.length} mudanças` : `${changes.length} mudanças`;
    const id = (this.hist[0]?.id || 0) + 1;
    this.hist.unshift({ id, at: Math.floor(Date.now() / 1000), kind, title: title || auto, source: "app", changes, modules, before: this.clone(before), after: this.clone(after), files: [], ...extra });
    return this.hist[0];
  },
  revert(cur, b, a) {
    const out = this.clone(cur);
    a.modules.filter(m => !b.modules.includes(m)).forEach(m => { out.modules = out.modules.filter(x => x !== m); });
    b.modules.filter(m => !a.modules.includes(m)).forEach(m => { if (!out.modules.includes(m)) out.modules.push(m); });
    for (const id of new Set([...Object.keys(b.options), ...Object.keys(a.options)])) {
      const bo = b.options[id] || {}, ao = a.options[id] || {}, now = cur.options[id] || {};
      for (const k of new Set([...Object.keys(bo), ...Object.keys(ao)])) {
        if (bo[k] === ao[k] || now[k] !== ao[k]) continue; // mudado de novo depois: fica
        out.options[id] = out.options[id] || {};
        if (bo[k] === undefined) delete out.options[id][k]; else out.options[id][k] = bo[k];
      }
    }
    if (b.mode !== a.mode) out.mode = b.mode;
    return out;
  },
  async call(cmd, a) {
    await new Promise(r => setTimeout(r, 30));
    if (!this.settings) this.settings = { schema: 1, modules: [], pins: {}, options: {} };
    const before = this.clone(this.settings);
    const r = await this.call_(cmd, a);
    const TITLE = { apply_preset: () => { const m = this.cat().find(x => x.id === a.module), p = m && (m.presets || []).find(x => x.id === a.preset); return `Estilo «${p ? p.name : a.preset}» (${m ? m.name : a.module})`; }, uninstall: () => `Desinstalado: ${(a.ids.length ? a.ids : before.modules).join(", ")}` };
    if (["set_option", "toggle_module", "apply_preset", "save_settings", "set_mode", "set_pin", "uninstall"].includes(cmd) && JSON.stringify(before) !== JSON.stringify(this.settings))
      this.rec("settings", before, this.settings, TITLE[cmd]?.());
    return r;
  },
  async call_(cmd, a) {
    const s = this.settings;
    switch (cmd) {
      case "history": return this.hist.slice(0, a.limit || 300).map(e => ({ ...e, before: e.before ? "b" : null, after: e.after ? "a" : null }));
      case "history_restore": {
        const e = this.hist.find(x => x.id === a.id);
        if (e && e.kind === "system") {
          if (!a.undo) throw `«${e.title}» mudou o sistema, não as preferências: use Desfazer`;
          const done = [];
          for (const c of [...e.system].reverse()) if (this.sysGet(c.key) === c.after) { this.sysPut(c.key, c.before); done.push({ key: c.key, before: c.after, after: c.before }); }
          if (!done.length) return { message: "Nada a desfazer: o que essa mudança fez já foi mudado de novo depois.", modules: [] };
          this.sysRec(`Desfeito: ${e.title}`, e.changes.map(l => l.replace(/: (.*) → (.*)$/, ": $2 → $1")), done, { restores: e.id });
          return { message: `Desfeito: ${e.title}`, modules: [] };
        }
        if (!e || !e.before) throw "esta entrada não mudou preferências";
        const cur = this.clone(this.settings), target = a.undo ? this.revert(cur, e.before, e.after) : this.clone(e.after);
        this.settings = target;
        const [, modules] = this.describe(cur, target);
        if (JSON.stringify(cur) === JSON.stringify(target)) return { message: a.undo ? "Nada a desfazer: o que essa mudança fez já foi mudado de novo depois." : "Nada a fazer: as preferências já estão assim.", modules: [] };
        const r = this.rec("restore", cur, target, `${a.undo ? "Desfeito" : "Voltou para"}: ${e.title}`, { restores: e.id });
        const verb = a.undo ? "Desfeito" : "Preferências restauradas";
        return { message: r.changes.length === 1 ? `${verb}: ${r.changes[0]}` : `${verb} (${r.changes.length} mudanças)`, modules };
      }
      case "sync_plan": {
        const FILE = { kitty: "/home/icaro/.config/kitty/kitty.conf", tmux: "/home/icaro/.tmux.conf", nvim: "/home/icaro/.config/nvim/hiraku.json", vim: "/home/icaro/.vim/hiraku.json", shell: "/home/icaro/.bashrc" };
        const VER = { kitty: "0.39.1", tmux: "3.5a", nvim: "0.11.2", starship: "1.23.0", bat: "0.25.0" };
        const mods = a.only ? [a.only] : s.modules, synced = this.synced || {};
        let changes = 0;
        const modules = mods.map(id => {
          const m = this.cat().find(x => x.id === id) || { name: id }, opts = JSON.stringify(s.options[id] || {});
          const first = !(id in synced), dirty = !first && synced[id] !== opts;
          const installs = first && VER[id] ? [{ group: "main", action: "instalar", what: `${VER[id]} (download com sha256 conferido)`, needs_root: false }] : [];
          const files = FILE[id] && (first || dirty || a.repair) ? [{ path: FILE[id], outcome: first ? "created" : "updated", backup: false,
            diff: first ? "--- original\n+++ modified\n@@ -0,0 +1,2 @@\n+# gerado pelo hiraku\n+include palettes/nord.conf" : `--- original\n+++ modified\n@@ -1,2 +1,2 @@\n # gerado pelo hiraku\n-${synced[id]}\n+${opts}` }] : [];
          const hooks = files.length && id === "kitty" ? ["reload-config"] : [];
          const n = installs.length + files.length + hooks.length; changes += n;
          return { id, name: m.name, status: n ? "muda" : "nada", detail: null, installs, files, hooks, dropped: [] };
        });
        return { modules, alias: new URLSearchParams(location.search).has("alias") ? ["/home/icaro/.bashrc:142  alias vim='nvim'"] : [], changes };
      }
      case "profiles": return this.profList().map(p => ({ slug: p.slug, name: p.name, description: p.description, icon: p.icon, modules: p.modules, builtin: !!p.builtin, active: this.activeProf === p.slug, updated_at: p.updated_at || 0 }));
      case "profile_get": { const p = this.prof(a.slug); return { profile: p, touched: [...new Set([...p.modules, ...Object.keys(p.options)])] }; }
      case "profile_save": {
        const slug = a.slug || a.name.toLowerCase().normalize("NFD").replace(/[\u0300-\u036f]/g, "").replace(/[^a-z0-9]+/g, "-").replace(/^-|-$/g, "");
        this.userProfs = (this.userProfs || []).filter(p => p.slug !== slug);
        this.userProfs.unshift({ slug, name: a.name, description: a.description, icon: a.icon, modules: [...s.modules], options: this.clone(s.options), updated_at: Date.now() / 1000 });
        this.activeProf = slug; return slug;
      }
      case "profile_apply": {
        const p = this.prof(a.slug), cur = this.clone(s), t = this.clone(s);
        const mods = a.only || null;
        if (!mods) { t.modules = [...p.modules]; t.options = this.clone(p.options); this.activeProf = a.slug; }
        else for (const m of mods) { t.modules = p.modules.includes(m) ? [...new Set([...t.modules, m])] : t.modules.filter(x => x !== m); if (p.options[m]) t.options[m] = this.clone(p.options[m]); else delete t.options[m]; }
        this.settings = t;
        const r = this.rec("settings", cur, t, mods ? `Perfil «${p.name}»: só ${mods.join(", ")}` : `Perfil «${p.name}» aplicado`);
        return { message: `${r.title} (${r.changes.length} mudanças)`, modules: r.modules };
      }
      case "profile_compare": { const get = x => x === "atual" ? this.clone(s) : { ...this.clone(s), modules: [...this.prof(x).modules], options: this.clone(this.prof(x).options) }; return this.describe(get(a.a), get(a.b))[0]; }
      case "profile_duplicate": { const p = this.clone(this.prof(a.slug)); p.slug = p.slug.replace(/^pronto-/, "") + "-copia"; p.name += " (cópia)"; delete p.builtin; this.userProfs = [p, ...(this.userProfs || [])]; return p.slug; }
      case "profile_rename": { const p = this.prof(a.slug); Object.assign(p, { name: a.name, description: a.description, icon: a.icon }); return null; }
      case "profile_delete": this.userProfs = (this.userProfs || []).filter(p => p.slug !== a.slug); return null;
      case "profile_export": return { path: `/home/icaro/Downloads/${a.slug}.hiraku-perfil.toml`, text: `hiraku_profile = 1\nname = "${this.prof(a.slug).name}"\n` };
      case "profile_import": {
        const name = (a.text.match(/^name\s*=\s*"([^"]*)"/m) || [])[1];
        if (!/hiraku_profile\s*=\s*1/.test(a.text) || !name) throw "perfil importado: não é um perfil do hiraku";
        const slug = name.toLowerCase().replace(/[^a-z0-9]+/g, "-");
        this.userProfs = [{ slug, name, description: "importado", icon: "★", modules: ["nvim"], options: {} }, ...(this.userProfs || [])];
        return { slug, warnings: /sumiu/.test(a.text) ? ["módulos que este registry não tem: sumiu"] : [] };
      }
      case "hw_sample": {
        // um notebook de exemplo: o uso varia a cada leitura
        const t = this.hwT = (this.hwT || 0) + 1, w = (a, b, f) => a + (b - a) * (0.5 + 0.5 * Math.sin(t / f));
        this.hwProcs ||= [
          { pid: 4211, name: "firefox", cpu: 18, mem: 2.1e9, mine: true }, { pid: 3880, name: "code", cpu: 6, mem: 1.4e9, mine: true },
          { pid: 5120, name: "cargo", cpu: 62, mem: 0.9e9, mine: true }, { pid: 1210, name: "Xwayland", cpu: 3, mem: 0.2e9, mine: true },
          { pid: 980, name: "NetworkManager", cpu: 0.4, mem: 0.03e9, mine: false },
        ];
        const per = [0, 1, 2, 3, 4, 5, 6, 7].map(i => w(5, 95, 3 + i));
        return {
          host: "notebook", os: "Linux (Fedora 41)", kernel: "6.11.4", uptime: 3 * 3600 + 25 * 60, load: [1.21, 0.98, 0.77],
          cpu: { brand: "AMD Ryzen 7 5800U", logical: 8, physical: 8, freq: 3200, usage: per.reduce((a, b) => a + b) / 8, per_core: per },
          mem: { total: 16e9, used: w(6e9, 9e9, 5), available: 16e9 - w(6e9, 9e9, 5), swap_total: 8e9, swap_used: 0.4e9 },
          disks: [{ mount: "/", name: "nvme0n1p3", fs: "btrfs", total: 512e9, free: 41e9, removable: false, kind: "SSD" }, { mount: "/run/media/ana/PENDRIVE", name: "sda1", fs: "vfat", total: 32e9, free: 20e9, removable: true, kind: "" }],
          temps: [{ label: "CPU (Tctl)", value: w(55, 88, 4), critical: 100 }, { label: "nvme Composite", value: 41, critical: 84 }, { label: "amdgpu edge", value: 49, critical: 100 }],
          fans: [{ label: "cpu_fan", rpm: Math.round(w(1800, 4200, 4)) }],
          gpus: [{ name: "Radeon Vega 8 (Cezanne)", vendor: "amd", usage: w(2, 40, 6), temp: 49, mem_used: 0.6e9, mem_total: 2e9, power: null }],
          battery: { name: "BAT0", percent: 64, status: "descarregando", health: 87.7, minutes: 232, power: 8, cycles: 312 },
          net: [{ iface: "wlp1s0", rx_rate: Math.round(w(2e3, 3e6, 3)), tx_rate: Math.round(w(1e3, 2e5, 3)), rx_total: 2.1e9, tx_total: 0.3e9 }],
          procs: this.hwProcs.map(p => ({ ...p })),
          alerts: [{ level: "warn", text: "Disco / com 92% usado" }],
        };
      }
      case "diagnose": {
        const m = this.mt ||= { links: 2, cache: { mozilla: 1.8e9, pip: 0.4e9, yarn: 0.2e9 }, trash: 3.1e9, thumbs: 0.25e9, big: [
          { path: "/home/icaro/Vídeos/gravação da tela.mkv", size: 4.2e9, days: 210, hidden: false },
          { path: "/home/icaro/Downloads/ubuntu-24.04.iso", size: 6.1e9, days: 400, hidden: false },
          { path: "/home/icaro/.local/share/Steam/steamapps/x.pak", size: 2.4e9, days: 12, hidden: true }] };
        return [
          { id: "disk", title: "Espaço em disco", level: "warn", detail: "41 GB livres (8%).", fix: null, go: ["system:cleanup", "Ver o que limpar"] },
          m.links ? { id: "symlinks", title: "Atalhos de programas", level: "warn", detail: `${m.links} quebrado(s), apontando para o que não existe mais: nvim-old, lazygit.`, fix: ["symlinks", "Tirar os quebrados"], go: null }
            : { id: "symlinks", title: "Atalhos de programas", level: "ok", detail: "Nenhum atalho quebrado em ~/.local/bin.", fix: null, go: null },
          { id: "failed", title: "Serviços", level: "ok", detail: "Nenhum serviço com falha.", fix: null, go: null },
          { id: "clock", title: "Relógio", level: "ok", detail: "Sincronizado pela internet.", fix: null, go: null },
        ];
      }
      case "diagnose_fix": {
        const n = this.mt.links; this.mt.links = 0;
        this.sysRec(`${n} atalho(s) quebrado(s) tirado(s)`, [`Atalho quebrado · nvim-old: tirado`], [{ key: "ln|nvim-old", before: "/opt/x", after: null }]);
        return `${n} atalho(s) quebrado(s) tirado(s)`;
      }
      case "cleanup_overview": {
        const m = this.mt;
        return [
          { id: "thumbnails", title: "Miniaturas de imagens", what: "As prévias das suas fotos.", risk: "Nenhum.", undo: "Não precisa: são refeitas sozinhas.", size: m.thumbs, needs_root: false, parts: [] },
          { id: "cache", title: "Cache dos programas", what: "Arquivos temporários dos programas. Escolha quais.", risk: "Baixo: feche o programa antes.", undo: "Não dá para desfazer, mas não faz falta.", size: Object.values(m.cache).reduce((a, b) => a + b, 0), needs_root: false, parts: Object.entries(m.cache).map(([name, size]) => ({ name, size })) },
          { id: "trash", title: "Lixeira", what: "12 arquivos na lixeira.", risk: "Apaga de vez.", undo: "Não dá para desfazer.", size: m.trash, needs_root: false, parts: [] },
          { id: "journal", title: "Registros antigos do sistema", what: "O diário do systemd: mantém 2 semanas.", risk: "Baixo.", undo: "Não dá para desfazer.", size: 0.9e9, needs_root: true, parts: [] },
        ].filter(i => i.size !== 0);
      }
      case "cleanup_need_root": return a.ids.includes("journal");
      case "cleanup_run": {
        const m = this.mt; let freed = 0;
        this.cleanRuns = [...(this.cleanRuns || []), { id: a.id, parts: a.parts }];
        if (a.id === "cache") for (const p of a.parts) { freed += m.cache[p] || 0; delete m.cache[p]; }
        if (a.id === "trash") { freed = m.trash; m.trash = 0; }
        if (a.id === "thumbnails") { freed = m.thumbs; m.thumbs = 0; }
        return `${(freed / 1e9).toFixed(1)} GB liberados`;
      }
      case "big_files": return { files: this.mt.big.filter(f => f.size >= a.minMb * 1e6).sort((x, y) => y.size - x.size), complete: true };
      case "trash_files": {
        const gone = this.mt.big.filter(f => a.paths.includes(f.path));
        this.mt.big = this.mt.big.filter(f => !a.paths.includes(f.path));
        this.mt.trash += gone.reduce((x, f) => x + f.size, 0);
        this.sysRec(`${gone.length} arquivo(s) para a lixeira`, gone.map(f => `Lixeira · ${f.path.split("/").pop()}: movido`), gone.map(f => ({ key: `tr|${f.path}`, before: "aqui", after: "lixeira" })));
        return `${gone.length} na lixeira`;
      }
      case "unused_apps": return [{ id: "com.spotify.Client", name: "Spotify", days: 143, size: 0.3e9 }, { id: "org.gimp.GIMP", name: "GIMP", days: null, size: 0.4e9 }];
      case "hw_kill": {
        const p = this.hwProcs?.find(x => x.pid === a.pid);
        if (!p) throw "esse processo já terminou";
        if (!p.mine) throw "esse processo é de outro usuário (ou do sistema): não dá para encerrar daqui";
        this.hwProcs = this.hwProcs.filter(x => x.pid !== a.pid);
        return `${p.name} recebeu o pedido para fechar`;
      }
      case "desktop_overview": {
        const d = this.sysState().desktop, ch = (...xs) => xs.map(([value, label]) => ({ value, label }));
        const row = (id, label, section, kind, choices, help = "") => ({ id, label, section, kind, value: d[id], choices, help });
        return { desktop: "gnome", label: "GNOME", note: null, fonts: ["Cantarell", "Inter", "JetBrainsMono Nerd Font"], settings: [
          row("color_scheme", "Estilo", "Aparência", "choice", ch(["default", "Padrão"], ["prefer-dark", "Escuro"], ["prefer-light", "Claro"])),
          row("accent_color", "Cor de destaque", "Aparência", "choice", ch(["blue", "Azul"], ["teal", "Verde-azulado"], ["green", "Verde"], ["yellow", "Amarelo"], ["orange", "Laranja"], ["red", "Vermelho"], ["pink", "Rosa"], ["purple", "Roxo"], ["slate", "Ardósia"])),
          row("gtk_theme", "Tema dos apps (GTK)", "Aparência", "choice", ch(["Adwaita", "Adwaita"], ["Adwaita-dark", "Adwaita-dark"], ["Yaru", "Yaru"], ["Yaru-dark", "Yaru-dark"], ["HighContrast", "HighContrast"])),
          row("wallpaper", "Imagem", "Papel de parede", "image", ch(["/usr/share/backgrounds/praia.jpg", "praia"], ["/usr/share/backgrounds/montanha.png", "montanha"])),
          row("font", "Fonte da interface", "Fontes", "font", []),
          row("animations", "Animações", "Comportamento", "bool", []),
        ] };
      }
      case "desktop_set": {
        const d = this.sysState().desktop, before = d[a.id];
        if (a.id === "font" && !/ \d+(\.\d+)?$/.test(a.value)) throw "escreva a família e o tamanho, ex.: Cantarell 11";
        if (a.id === "wallpaper" && !a.value.startsWith("/")) throw "escolha um arquivo de imagem que exista (jpg, png, webp)";
        this.sysPut(`dk|${a.id}`, a.value);
        const line = `Área de trabalho · ${a.id}: ${before} → ${a.value}`;
        this.sysRec(`Área de trabalho: ${a.id}`, [line], [{ key: `dk|${a.id}`, before, after: a.value }]);
        return line.replace("Área de trabalho · ", "");
      }
      case "extensions_list": {
        const st = this.sysState();
        if (!st.ext) st.ext = [
          { id: "meu-htop", name: "Meu htop", description: "htop com as cores do Ícaro", state: "pending", problem: null, dir: "~/.config/hiraku/extensions/meu-htop", enabled: false,
            permissions: { packages: { apt: ["htop"], dnf: ["htop"] }, downloads: ["github.com"], remote_scripts: false, commands: ["hooks/cores.sh"], root_commands: false, files: ["~/.config/htop/htoprc", "~/.local/bin/htop"], outside_home: false } },
          { id: "notas", name: "Notas rápidas", description: "Atalho nb para anotar no terminal", state: "allowed", problem: null, dir: "~/.config/hiraku/extensions/notas", enabled: true,
            permissions: { packages: {}, downloads: [], remote_scripts: false, commands: [], root_commands: false, files: ["~/.config/notas/config"], outside_home: false } },
          { id: "quebrada", name: "quebrada", description: "", state: "broken", problem: "falta o module.toml", dir: "~/.config/hiraku/extensions/quebrada", enabled: false,
            permissions: { packages: {}, downloads: [], remote_scripts: false, commands: [], root_commands: false, files: [], outside_home: false } },
        ];
        return this.clone(st.ext);
      }
      case "extension_allow": case "extension_revoke": {
        const st = this.sysState(), e = (st.ext || []).find(x => x.id === a.id);
        if (!e) throw `extensão '${a.id}' não encontrada`;
        if (e.state === "broken") throw `${a.id} tem um problema: ${e.problem}`;
        const before = e.state === "allowed" ? "d" : null, allow = cmd === "extension_allow";
        e.state = allow ? "allowed" : "pending";
        this.sysRec(`Extensão «${e.name}» ${allow ? "permitida" : "sem permissão"}`, [`Extensões · ${e.id}: ${allow ? "permitida" : "sem permissão"}`], [{ key: `ex|${e.id}`, before, after: allow ? "d" : null }]);
        return allow ? `${e.name}: permitida. Habilite em Módulos para entrar no sync.` : `${e.name}: permissão retirada`;
      }
      case "extension_new": {
        const st = this.sysState();
        if (!/^[a-z0-9][a-z0-9-]*$/.test(a.id)) throw `id inválido '${a.id}'`;
        if (this.cat().some(m => m.id === a.id) || (st.ext || []).some(e => e.id === a.id)) throw `já existe '${a.id}'`;
        (st.ext ||= []).push({ id: a.id, name: a.name || a.id, description: "O que esta extensão faz, em uma frase", state: "pending", problem: null, dir: `~/.config/hiraku/extensions/${a.id}`, enabled: false,
          permissions: { packages: {}, downloads: [], remote_scripts: false, commands: [], root_commands: false, files: [`~/.config/${a.id}/exemplo.conf`], outside_home: false } });
        return `/home/voce/.config/hiraku/extensions/${a.id}`;
      }
      case "extension_open": this.opened = a.id ?? ""; return null;
      case "devices_overview": {
        const st = this.sysState(), d = st.desktop, v = st.dv, ch = (...xs) => xs.map(([value, label]) => ({ value, label }));
        const row = (id, label, section, kind, choices, help = "") => ({ id, label, section, kind, value: d[id], choices, help });
        return {
          displays: { backend: "xrandr", can_change: true, note: null, displays: this.clone(v.displays) },
          power: { profiles: ["power-saver", "balanced", "performance"], current: v.power, degraded: null },
          settings: [
            row("idle_delay", "Apagar a tela depois de", "Energia", "choice", ch(["0", "Nunca"], ["60", "1 minuto"], ["300", "5 minutos"], ["900", "15 minutos"])),
            row("sleep_ac", "Suspender na tomada", "Energia", "choice", ch(["nothing", "Nunca"], ["suspend", "Suspender"])),
            row("power_button", "Botão de ligar", "Energia", "choice", ch(["suspend", "Suspender"], ["interactive", "Perguntar"], ["hibernate", "Hibernar"], ["nothing", "Nada"])),
            row("mouse_speed", "Velocidade", "Mouse", "choice", ch(["-0.5", "Devagar"], ["0", "Média"], ["0.5", "Rápida"])),
            row("mouse_natural", "Rolagem natural", "Mouse", "bool", [], "A página segue o dedo, como no celular."),
            row("tp_tap", "Tocar para clicar", "Touchpad", "bool", []),
            row("kb_layouts", "Layouts", "Teclado", "layouts", ch(["br", "Português (Brasil)"], ["us", "Inglês (EUA)"], ["us+intl", "Inglês (EUA, internacional)"], ["pt", "Português (Portugal)"]), "O primeiro é o padrão. Super+Espaço troca."),
          ],
          audio: { available: true, outputs: this.clone(v.out), inputs: this.clone(v.in), note: null },
          mice: null,
          rgb: { installed: true, devices: this.clone(v.rgb), profiles: ["Trabalho", "Jogo"], note: null },
          theme_color: "#7c5cff",
        };
      }
      case "display_apply": {
        const st = this.sysState(), x = st.dv.displays.find(d => d.name === a.output);
        if (a.spec === "off" && st.dv.displays.filter(d => d.enabled).length <= 1) throw "não dá para desligar a única tela ligada";
        const before = this.sysGet(`dp|${a.output}`); this.sysPut(`dp|${a.output}`, a.spec); this.dvLast = { x, before }; return before;
      }
      case "display_confirm": this.sysRec(`Tela ${a.output}`, [`Tela · ${a.output}: ${a.before} → ${a.after}`], [{ key: `dp|${a.output}`, before: a.before, after: a.after }]); return null;
      case "display_revert": this.sysPut(`dp|${a.output}`, a.before); return null;
      case "power_set": {
        const before = this.sysState().dv.power; this.sysPut("pw|x", a.profile);
        this.sysRec(`Energia: ${a.profile}`, [`Energia · perfil: ${before} → ${a.profile}`], [{ key: "pw|x", before, after: a.profile }]);
        return `Perfil de energia: ${a.profile}`;
      }
      case "audio_set": {
        const v = this.sysState().dv, list = a.what === "output" ? v.out : v.in, it = list.find(x => x.name === a.name);
        if (!it) throw `não achei ${a.name}`;
        if (a.action === "default") list.forEach(x => { x.default = x === it; });
        if (a.action === "volume") it.volume = a.value;
        if (a.action === "mute") it.mute = a.value > 0;
        return null;
      }
      case "rgb_color": this.rgbLast = a; return `Iluminação em ${a.color}`;
      case "rgb_profile": return `Perfil «${a.name}» carregado no OpenRGB`;
      case "startup_list": return this.sysState().startup.map(x => ({ ...x }));
      case "installed_apps": return [{ id: "org.mozilla.firefox.desktop", name: "Firefox", comment: "Navegador" }, { id: "discord.desktop", name: "Discord", comment: "Chat" }, { id: "org.gnome.Terminal.desktop", name: "Terminal", comment: "" }];
      case "startup_set": {
        const it = this.sysState().startup.find(x => x.id === a.id), before = this.sysGet(`st|${a.id}`);
        this.sysPut(`st|${a.id}`, a.on ? "on" : "off");
        if (it.origin === "system") it.origin = "both";
        this.sysRec(`Inicialização: ${it.name} ${a.on ? "ligado" : "desligado"}`, [`Inicialização · ${it.name}: ${a.on ? "não abre → abre no login" : "abre no login → não abre"}`], [{ key: `st|${a.id}`, before, after: a.on ? "on" : "off" }]);
        return `${it.name}: ${a.on ? "abre no login" : "não abre mais no login"}`;
      }
      case "startup_add": {
        const app = { "org.mozilla.firefox.desktop": "Firefox", "discord.desktop": "Discord", "org.gnome.Terminal.desktop": "Terminal" }[a.id];
        this.sysState().startup.push({ id: a.id, name: app, comment: "", exec: app.toLowerCase(), enabled: true, origin: "user", applies: true });
        this.sysRec(`Inicialização: ${app} adicionado`, [`Inicialização · ${app}: adicionado (abre no login)`], [{ key: `st|${a.id}`, before: null, after: "on" }]);
        return `${app} vai abrir no login`;
      }
      case "startup_remove": {
        const st = this.sysState(), it = st.startup.find(x => x.id === a.id);
        st.startup = st.startup.filter(x => x.id !== a.id);
        this.sysRec(`Inicialização: ${it.name} removido`, [`Inicialização · ${it.name}: removido`], [{ key: `st|${a.id}`, before: "on", after: null }]);
        return `${it.name} saiu da inicialização`;
      }
      case "services_list": {
        if (a.system) return [{ unit: "NetworkManager.service", description: "Network Manager", state: "enabled", active: "active", sub: "running", hiraku: false }, { unit: "cups.service", description: "CUPS Scheduler", state: "enabled", active: "inactive", sub: "dead", hiraku: false }];
        return this.sysState().services.map(x => ({ ...x }));
      }
      case "service_action": {
        const u = this.sysState().services.find(x => x.unit === a.unit), name = a.unit.replace(/\.service$/, "");
        if (a.action === "restart") return `${name} reiniciado`;
        const field = ["start", "stop"].includes(a.action) ? "active" : "state", val = { start: "active", stop: "inactive", enable: "enabled", disable: "disabled" }[a.action];
        const key = `sv|${a.unit}|${field}`, before = this.sysGet(key);
        this.sysPut(key, val);
        const title = field === "active" ? `Serviço ${name} ${a.action === "start" ? "iniciado" : "parado"}` : `Serviço ${name}: ${a.action === "enable" ? "liga" : "não liga"} no login`;
        this.sysRec(title, [`Serviço ${name} · ${field === "active" ? "rodando" : "liga no login"}: ${before === "active" || before === "enabled" ? "sim" : "não"} → ${val === "active" || val === "enabled" ? "sim" : "não"}`], [{ key, before, after: val }]);
        void u;
        return title;
      }
      case "apps_overview": {
        // máquina de exemplo: Ubuntu (apt) com Flathub; GIMP pelo Flathub com
        // atualização, VLC duplicado (apt e Flathub) e uma calculadora fora do catálogo
        const st = this.appsState ||= {
          "org.gimp.GIMP": { kind: "flatpak", version: "3.0.2", size: 412e6, update: "3.0.4" },
          "org.videolan.VLC": { kind: "flatpak", version: "3.0.21", size: 180e6 },
          "vlc": { kind: "native", version: "3.0.20-3", size: 9e6 },
          "org.gnome.Calculator": { kind: "flatpak", version: "47.1", size: 6e6, name: "Calculadora", update: "48.0" },
        };
        const cat = window.MOCK_EXTRA?.apps || [{ id: "gimp", name: "GIMP", category: "Design", description: "Editor de imagens.", homepage: "https://www.gimp.org/", recommended: true, flatpak: "org.gimp.GIMP", apt: "gimp" }];
        const label = k => k === "flatpak" ? "Flathub" : "Distro (apt)";
        const trust = k => k === "flatpak" ? "Flatpak do Flathub: roda isolado (sandbox)." : "Repositório oficial da sua distro. Pede a senha do sudo.";
        const inst = (k, pkg) => { const x = st[pkg]; return x && x.kind === k ? { kind: k, package: pkg, label: label(k), version: x.version, size: x.size, system: false, update: x.update ?? null, pinned: !!x.pinned, can_pin: true } : null; };
        const apps = cat.map(a => {
          const sources = [a.flatpak && ["flatpak", a.flatpak], a.apt && ["native", a.apt]].filter(Boolean).map(([kind, package_]) => ({ kind, package: package_, label: label(kind), trust: trust(kind), needs_root: kind === "native" }));
          const installed = [a.flatpak && inst("flatpak", a.flatpak), a.apt && inst("native", a.apt)].filter(Boolean);
          return { id: a.id, name: a.name, category: a.category, description: a.description, homepage: a.homepage, recommended: !!a.recommended, sources, installed, duplicate: installed.length > 1 };
        }).filter(a => a.sources.length);
        const known = new Set(cat.map(a => a.flatpak));
        const others = Object.entries(st).filter(([id, x]) => x.kind === "flatpak" && !known.has(id)).map(([id, x]) => ({ id, name: x.name || id, installed: inst("flatpak", id) }));
        const cats = ["Navegadores", "Produtividade", "Desenvolvimento", "Design", "Multimídia", "Comunicação", "Jogos", "Utilitários"].filter(c => apps.some(a => a.category === c));
        const updates = apps.filter(a => a.installed.some(i => i.update != null && !i.pinned)).length + others.filter(o => o.installed.update != null && !o.installed.pinned).length;
        return { flatpak_setup: null, apps, others, categories: cats, flatpak: true, flathub: true, pm: "apt", root: false, remotes: [{ name: "flathub", url: "https://dl.flathub.org/repo/", installation: "user" }], updates };
      }
      case "apps_search": return /krita|pintura/i.test(a.query) ? [{ id: "org.kde.krita", name: "Krita", description: "Pintura digital", version: "5.2", remotes: "flathub" }] : [{ id: "io.github.exemplo.Teste", name: "Teste", description: "Um app do Flathub", version: "1.0", remotes: "flathub" }];
      case "app_detail": return a.kind === "flatpak"
        ? { permissions: ["Pastas: Imagens", "Internet", "Janela na tela"], permissions_note: "do Flathub (o que ele vai pedir ao instalar)", dependencies: ["runtime org.gnome.Platform/x86_64/47"] }
        : { permissions: [], permissions_note: "pacote da distro: roda com as mesmas permissões que você, sem sandbox", dependencies: ["libc6", "libgtk-3-0"] };
      case "apps_need_root": return a.jobs.filter(j => j.kind === "native").map(j => j.name);
      case "apps_run": {
        const st = this.appsState, errors = [];
        this.appsRuns = [...(this.appsRuns || []), ...a.jobs];
        for (const [index, j] of a.jobs.entries()) {
          const p = { index, total: a.jobs.length, name: j.name };
          this.listeners["apps://progress"]?.({ ...p, status: "running", message: "" });
          await new Promise(r => setTimeout(r, 60));
          if (j.package.includes("falha")) { const e = `${j.name}: \`flatpak install\` falhou: sem internet`; errors.push(e); this.listeners["apps://progress"]?.({ ...p, status: "error", message: e }); continue; }
          if (j.action === "install") st[j.package] = { kind: j.kind, version: "1.0", size: 50e6, name: j.name };
          if (j.action === "remove") delete st[j.package];
          if (j.action === "update" && st[j.package]) { st[j.package].version = st[j.package].update; st[j.package].update = undefined; }
          if (j.action === "pin" || j.action === "unpin") st[j.package].pinned = j.action === "pin";
          this.listeners["apps://progress"]?.({ ...p, status: "ok", message: `${j.name} ok` });
        }
        return errors;
      }
      case "apps_add_flathub": return "Flathub adicionado";
      case "apps_repair": return "Flatpaks conferidos: tudo íntegro";
      case "global_themes": {
        // os temas reais (gerados por mock_data); o "em uso" segue as preferências simuladas
        const real = window.MOCK_EXTRA?.global_themes;
        if (real) return real.map(t => ({ ...t, current: s.options.kitty?.palette === t.id && (!t.nvim || s.options.nvim?.colorscheme === t.nvim) }));
        const c = { background: "#2e3440", foreground: "#d8dee9", color1: "#bf616a", color2: "#a3be8c", color3: "#ebcb8b", color4: "#81a1c1", color5: "#b48ead", color6: "#88c0d0" };
        return [{ id: "nord", name: "Nord", tag: null, swatches: ["background", "foreground", "color1", "color2", "color3", "color4", "color5", "color6"].map(k => c[k]), light: false, nvim: "kanagawa", nvim_name: "Me dê motivo", vim: "soares", vim_name: "Soares", tmux: [c.color4, "#3b4252", c.foreground], current: s.options.kitty?.palette === "nord" }];
      }
      case "apply_global_theme": {
        const cur = this.clone(s), t = (await this.call_("global_themes", {})).find(x => x.id === a.id);
        s.options.kitty = { ...(s.options.kitty || {}), palette: t.id }; s.options.nvim = { ...(s.options.nvim || {}), colorscheme: t.nvim };
        s.options.vim = { ...(s.options.vim || {}), colorscheme: t.vim }; s.options.tmux = { ...(s.options.tmux || {}), accent: t.tmux[0], status_bg: t.tmux[1], status_fg: t.tmux[2] };
        const r = this.rec("settings", cur, s, `Tema global «${t.name}»`);
        return { message: `Tema «${t.name}» em tudo: kitty, Neovim, Vim e tmux.`, modules: r.modules.filter(m => s.modules.includes(m)) };
      }
      case "fonts": {
        const fam = s.options.kitty?.font_family || "JetBrainsMono Nerd Font";
        return [["font-jetbrains-mono", "JetBrainsMono Nerd Font", true], ["font-fira-code", "FiraCode Nerd Font", false], ["font-caskaydia-cove", "CaskaydiaCove Nerd Font", false]]
          .map(([module, family, installed]) => ({ module, family, installed, enabled: s.modules.includes(module), active: fam === family, description: "Fonte com ícones (Nerd Font)" }));
      }
      case "apply_font": {
        const cur = this.clone(s), mod = { "JetBrainsMono Nerd Font": "font-jetbrains-mono", "FiraCode Nerd Font": "font-fira-code", "CaskaydiaCove Nerd Font": "font-caskaydia-cove" }[a.family];
        if (!s.modules.includes(mod)) s.modules.push(mod);
        s.options.kitty = { ...(s.options.kitty || {}), font_family: a.family };
        this.rec("settings", cur, s, `Fonte «${a.family}»`);
        return { message: `Fonte do terminal: ${a.family} (instala no próximo sync)`, modules: ["kitty", mod] };
      }
      case "set_icons": {
        const cur = this.clone(s), v = a.on ? "true" : "false";
        s.options.nvim = { ...(s.options.nvim || {}), nerd_font: v, tab_icons: v }; s.options.vim = { ...(s.options.vim || {}), nerd_font: v };
        this.rec("settings", cur, s, a.on ? "Ícones ligados nos editores" : "Ícones desligados nos editores");
        return { message: `Ícones ${a.on ? "ligados" : "desligados"} no Neovim e no Vim.`, modules: ["nvim"] };
      }
      case "history_file_diff": return "--- antes\n+++ depois\n@@ -1,3 +1,3 @@\n # gerado pelo hiraku\n-background_opacity 1.0\n+background_opacity 0.85\n include palettes/nord.conf";
      case "history_restore_file": {
        const id = (this.hist[0]?.id || 0) + 1;
        this.hist.unshift({ id, at: Math.floor(Date.now() / 1000), kind: "file", title: "Arquivo restaurado: " + a.path.split("/").pop(), source: "app", changes: [`${a.path} voltou ao conteúdo de antes da entrada ${a.id}`], modules: [], files: [{ path: a.path, before: "x", after: "y" }], restores: a.id });
        return this.hist[0].title;
      }
      case "info": return { version: "0.1.0", env_label: "linux · fedora · x86_64 · sudo disponível", os: "linux", can_root: true, is_root: false, sudo_saved: !!this.sudoSaved, pkg_needs_root: true, first_run: this.first && !new URLSearchParams(location.search).has("hub"), registry_version: 1, registry_source: "embedded", settings_file: "/home/icaro/.config/hiraku/settings.toml", state_dir: "/home/icaro/.local/state/hiraku", home: "/home/icaro", running: false };
      case "snapshot": {
        if (new URLSearchParams(location.search).has("hub") && !s.modules.length) { s.modules = ["kitty", "font-jetbrains-mono", "shell", "nvim", "tmux"]; s.options = { kitty: { palette: "nord" } }; this.first = false; this.report = this.fakeReport(); }
        const cat = this.cat();
        return {
          catalog: cat, settings: JSON.parse(JSON.stringify(s)), scheduled: this.sched || false, report: this.report,
          conflicts: s.modules.includes("shell") ? [{ path: "/home/icaro/.bashrc", module: "shell" }] : [],
          modules: cat.map(m => ({ id: m.id, description: m.description, enabled: s.modules.includes(m.id), installed: this.report && s.modules.includes(m.id) ? ({ kitty: "0.39.1", tmux: "3.5a", nvim: "0.11.2" }[m.id] || "configs") : null, pin: s.pins[m.id] || null, supported: true })),
        };
      }
      case "previews": if (window.MOCK_EXTRA && window.MOCK_EXTRA.previews[a.module + "." + a.key]) return window.MOCK_EXTRA.previews[a.module + "." + a.key];
        return Object.fromEntries(Object.entries(this.pal).map(([k, [bg, fg, c]]) => [k, Object.assign({ background: bg, foreground: fg }, ...c.map((x, i) => ({ ["color" + i]: x })))]));
      case "toggle_module": { const on = !s.modules.includes(a.id); s.modules = on ? [...s.modules, a.id] : s.modules.filter(m => m !== a.id); return on; }
      case "save_settings": this.settings = a.settings; this.first = false; return null;
      case "vim_alias": return new URLSearchParams(location.search).has("alias") && !this.aliasFixed ? [{ file: "/home/icaro/.bashrc", line: 142, text: "alias vim='nvim'" }] : [];
      case "fix_vim_alias": this.aliasFixed = true; return ["/home/icaro/.bashrc: desativei `alias vim='nvim'`"];
      case "apply_preset": {
        const m = this.cat().find(x => x.id === a.module), p = m && (m.presets || []).find(x => x.id === a.preset);
        if (!p) throw `estilo '${a.preset}' não existe em ${a.module}`;
        const o = s.options[a.module] = s.options[a.module] || {};
        if (!p.module) m.presets.filter(q => (q.group || "recursos") === (p.group || "recursos")).forEach(q => Object.keys(q.options || {}).forEach(k => delete o[k]));
        Object.assign(o, p.options);
        const target = p.module || a.module, other = target === "vim" ? "vim-classico" : target === "vim-classico" ? "vim" : null;
        if (!s.modules.includes(target)) s.modules.push(target);
        if (other) s.modules = s.modules.filter(x => x !== other);
        return target;
      }
      case "set_option": { s.options[a.module] = s.options[a.module] || {}; if (a.value === null) delete s.options[a.module][a.key]; else s.options[a.module][a.key] = a.value; return null; }
      case "set_pin": if (a.pin) s.pins[a.module] = a.pin; else delete s.pins[a.module]; return null;
      case "set_mode": s.mode = a.mode || undefined; return null;
      case "set_schedule": this.sched = !!a.every; return a.every ? `atualização automática a cada ${a.every / 3600}h` : "atualização manual";
      case "diff": return "--- atual\n+++ nova\n@@ -1,4 +1,4 @@\n # >>> ícaro-lira >>>\n-alias ll='ls -la'\n+alias ll='eza -la --icons'\n source ~/.config/dotfiles-shell/shellrc.sh\n # <<< ícaro-lira <<<";
      case "resolve": return null;
      case "needs_root": return [];
      case "sudo_auth": return null;
      case "uninstall": { const ids = a.ids.length ? a.ids : this.settings.modules.slice(); this.settings.modules = this.settings.modules.filter(m => !ids.includes(m));
        return ids.map(id => ({ module: id, removed: [`/home/icaro/.config/${id}/a.conf`, `/home/icaro/.local/share/hiraku/${id}`], restored: id === "vim" ? ["/home/icaro/.vimrc"] : [], backed_up: [], kept: id === "vim" ? ["/home/icaro/.vim/config/local.vim"] : [], notes: id === "tmux" ? ["tmux veio do dnf e continua no sistema (outros programas podem usar). Para tirar: sudo dnf remove tmux"] : [] })); }
      case "uninstall_app": return { reports: [{ module: "vim", removed: ["/home/icaro/.vim/config/hiraku.vim"], restored: ["/home/icaro/.vimrc"], backed_up: [], kept: [], notes: [] }], app: { kind: "rpm", done: false, command: "sudo dnf remove hiraku-setup-manager", message: "Falta só tirar o app: isso pede a senha de administrador." } };
      case "quit": return null;
      case "health": return { problems: this.repaired ? 0 : 3, fixable: this.repaired ? 0 : 2,
        general: [{ level: "ok", title: "Último sync", detail: "há 3 min, registry v6 (remote)", fixable: false }],
        modules: [
          { id: "vim", name: "Vim", ok_files: this.repaired ? 41 : 39, items: this.repaired ? [{ level: "ok", title: "Vim completo", detail: "/usr/bin/vim (via /home/icaro/.local/bin/vim)", fixable: false }] : [
            { level: "error", title: "Arquivo antigo no lugar", detail: "Já existia um arquivo seu (de uma instalação antiga?) e o do hiraku nunca foi gravado. Enquanto ele estiver aí, nada do app vale.", path: "/home/icaro/.vimrc", fixable: true },
            { level: "error", title: "Arquivo desatualizado", detail: "As opções mudaram no app, mas a versão nova não chegou a ser gravada (o último sync parou antes ou falhou).", path: "/home/icaro/.vim/hiraku.json", fixable: true },
            { level: "error", title: "O último sync deu erro aqui", detail: "release coc.nvim: sha256 não confere", fixable: false },
            { level: "ok", title: "Vim completo", detail: "/usr/bin/vim (via /home/icaro/.local/bin/vim)", fixable: false }] },
          { id: "tmux", name: "tmux", ok_files: 3, items: [] }] };
      case "sudo_remember": this.sudoSaved = a.on; this.sudoWide = false; return a.on ? "Pronto: 9 pacote(s) do hiraku instalam sem pedir senha. O resto do sudo continua pedindo." : "Regra apagada: o sudo volta a pedir senha para instalar.";
      case "sudo_status": {
        const q = new URLSearchParams(location.search), packages = ["btop", "gcc", "git", "kitty", "make", "tealdeer", "tmux", "unzip", "vim-enhanced"];
        if (q.has("sudowide") && this.sudoWide !== false) { this.sudoSaved = true; this.sudoWide = true; }
        const on = !!this.sudoSaved, wide = !!this.sudoWide, missing = on && !wide && q.has("sudomissing") ? ["vim-enhanced"] : on ? [] : packages;
        const rule = "# Gerado pelo Hiraku Setup Manager. Deixa icaro instalar SEM SENHA só os pacotes\n# abaixo, os que os módulos do hiraku usam: um comando exato por pacote, sem curinga.\n# Atenção: instalar um pacote roda os scripts de instalação dele como root.\n# Para desfazer: desligue em Configurações > Sistema, rode  hiraku sudo forget\n# ou apague este arquivo:  sudo rm /etc/sudoers.d/hiraku-icaro\nCmnd_Alias HIRAKU_ICARO = \\\n    " + packages.map(p => "/usr/bin/dnf install -y " + p).join(", \\\n    ") + "\nicaro ALL=(root) NOPASSWD: HIRAKU_ICARO\n";
        return { available: true, pm: "dnf", file: "/etc/sudoers.d/hiraku-icaro", rule, packages, status: { on, wide, covered: on ? packages.filter(p => !missing.includes(p)) : [], missing } };
      }
      case "root_log": return this.sudoSaved ? ["2026-12-09 14:02:11Z  ok     [lembrar o sudo] sudo visudo -cf /home/icaro/.local/share/hiraku/sudoers.tmp", "2026-12-09 14:02:11Z  ok     [lembrar o sudo] sudo install -m 0440 -o root -g root /home/icaro/.local/share/hiraku/sudoers.tmp /etc/sudoers.d/hiraku-icaro", "2026-12-09 14:05:40Z  ok     [tmux] sudo dnf install -y tmux"] : [];
      case "refresh_registry": return null;
      case "open_config_dir": return null;
      case "open_url": this.opened = a.url; return null;
      case "start_sync": {
        this.syncs = (this.syncs || 0) + 1;
        if (a.repair) this.repaired = true;
        const mods = a.only ? [a.only] : s.modules;
        let i = 0;
        const emit = l => this.listeners["sync://line"]?.(l);
        const fail = new URLSearchParams(location.search).get("falha"); // ?falha=nvim simula erro de rede nesse módulo
        emit({ kind: "begin", module: "", modules: mods, line: `sync de ${mods.length} módulo(s)` });
        const tick = () => {
          if (i < mods.length) {
            const m = mods[i];
            emit({ kind: "started", module: m, what: "aplicando configs", line: `${m}: aplicando configs` });
            if (m === "kitty") emit({ kind: "progress", module: m, done: 12 * 1048576, total: 30 * 1048576, line: "" });
            emit({ kind: "log", module: m, line: `${m}: Updated: /home/icaro/.config/${m}/a.conf` });
            const st = m === fail ? "failed" : m === "kitty" ? "updated" : m === "tmux" ? "installed" : "config_only";
            emit({ kind: "module_done", module: m, status: st, line: `${m}: ${st}` });
            i++; setTimeout(tick, 250);
          } else {
            this.report = this.fakeReport(mods);
            if (fail) this.report.modules.filter(x => x.id === fail).forEach(x => Object.assign(x, { status: "failed", error: "falha no download de https://github.com/neovim/neovim/releases/download/v0.11.2/nvim-linux-x86_64.tar.gz: Dns Failed: resolve dns name", advice: { text: "Sem conexão com a internet, ou o site não respondeu. Confira a rede e tente de novo.", actions: ["retry"] } }));
            this.synced = this.synced || {};
            mods.forEach(m => { this.synced[m] = JSON.stringify(s.options[m] || {}); });
            const files = mods.filter(m => ["kitty", "tmux", "nvim", "vim", "shell"].includes(m)).map(m => ({ path: { kitty: "/home/icaro/.config/kitty/kitty.conf", tmux: "/home/icaro/.tmux.conf", nvim: "/home/icaro/.config/nvim/hiraku.json", vim: "/home/icaro/.vim/hiraku.json", shell: "/home/icaro/.bashrc" }[m], module: m, before: "b", after: "a" }));
            if (files.length) {
              const id = (this.hist[0]?.id || 0) + 1;
              this.hist.unshift({ id, at: Math.floor(Date.now() / 1000), kind: "sync", title: `Sync: ${files.length} ${files.length === 1 ? "arquivo de config" : "arquivos de config"}`, source: "sync", changes: files.map(f => `${f.path} atualizado`), modules: files.map(f => f.module), files });
            }
            this.listeners["sync://done"]?.({ report: this.report, notes: [], only: a.only });
          }
        };
        setTimeout(tick, 200);
        return null;
      }
    }
    throw new Error("mock: comando desconhecido " + cmd);
  },
  fakeReport(mods) {
    mods = mods || this.settings.modules;
    return { started_at: Date.now() / 1000 - 40, finished_at: Date.now() / 1000 - 30, registry_version: 1, registry_source: "embedded", notes: [], modules: mods.map(id => ({ id, status: id === "kitty" ? "updated" : id === "tmux" ? "installed" : "config_only", detail: id === "kitty" ? "0.38.0 -> 0.39.1" : null, major: false, error: null, configs: id === "kitty" ? [{ dest: "/home/icaro/.config/kitty/current-theme.conf", outcome: "Updated" }] : [], hooks: id === "kitty" ? [{ name: "reload-config", outcome: "ran" }] : [] })) };
  },
};
window.MOCK = MOCK; // os testes de interface leem o estado simulado por aqui
