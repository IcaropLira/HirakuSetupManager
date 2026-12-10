//! Aparência de tudo junto: um tema global (kitty, Neovim, Vim e tmux combinando de
//! uma vez), a fonte com ícones (Nerd Font) e os ícones nos editores.
//!
//! O tema global parte das paletas do kitty. Para o Neovim e o Vim escolhe o tema com
//! as cores mais parecidas (fundo, texto e as cores de destaque das prévias), ou o de
//! mesmo nome quando existe (Tokyo Night, Catppuccin, Kanagawa). O tmux pega o
//! destaque, o fundo e o texto da própria paleta.

use std::collections::BTreeMap;
use std::path::Path;

use hiraku_core::settings::Settings;
use serde::Serialize;

use crate::services::{Colors, Services};

type Rgb = (u8, u8, u8);

/// Um tema global, pronto para mostrar e aplicar.
#[derive(Debug, Clone, Serialize)]
pub struct GlobalTheme {
    /// A paleta do kitty que dá nome e cores.
    pub id: String,
    pub name: String,
    /// Fundo, texto e 6 cores (vermelho, verde, amarelo, azul, magenta, ciano).
    pub swatches: Vec<String>,
    pub light: bool,
    pub nvim: Option<String>,
    pub nvim_name: Option<String>,
    pub vim: Option<String>,
    pub vim_name: Option<String>,
    /// tmux: destaque, fundo e texto da barra.
    pub tmux: [String; 3],
    /// As preferências já estão com este tema (kitty e editores).
    pub current: bool,
    /// Etiqueta de destaque (ex.: "Popular"); os destacados vêm primeiro na lista.
    pub tag: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
pub struct FontInfo {
    /// Módulo que instala a fonte.
    pub module: String,
    /// Nome da família (o que vai no kitty).
    pub family: String,
    pub description: String,
    /// Arquivos da fonte presentes nesta máquina.
    pub installed: bool,
    /// O módulo está habilitado (instala/atualiza no sync).
    pub enabled: bool,
    /// É a fonte do kitty agora.
    pub active: bool,
}

fn hex(c: Rgb) -> String {
    format!("#{:02x}{:02x}{:02x}", c.0, c.1, c.2)
}

fn get(colors: &Colors, key: &str) -> Option<Rgb> {
    colors.iter().find(|(k, _)| k == key).map(|(_, c)| *c)
}

fn dist(a: Rgb, b: Rgb) -> f64 {
    // distância "redmean": mais perto do que o olho vê do que a euclidiana pura
    let rm = (a.0 as f64 + b.0 as f64) / 2.0;
    let (dr, dg, db) = (a.0 as f64 - b.0 as f64, a.1 as f64 - b.1 as f64, a.2 as f64 - b.2 as f64);
    ((2.0 + rm / 256.0) * dr * dr + 4.0 * dg * dg + (2.0 + (255.0 - rm) / 256.0) * db * db).sqrt()
}

fn luma(c: Rgb) -> f64 {
    0.2126 * c.0 as f64 + 0.7152 * c.1 as f64 + 0.0722 * c.2 as f64
}

/// (chave na paleta do kitty, chave nas prévias dos editores, peso)
const PAIRS: [(&str, &str, f64); 7] = [
    ("background", "bg0", 4.0),
    ("foreground", "fg0", 2.0),
    ("color1", "red", 1.0),
    ("color2", "green", 1.0),
    ("color3", "amber", 0.7),
    ("color4", "blue", 1.0),
    ("color6", "cyan", 0.7),
];

/// Nomes que existem nos dois lados: a escolha é direta.
const SAME: [(&str, &str); 4] = [
    ("tokyo", "tokyonight-night"),
    ("catppuccin", "catppuccin-mocha"),
    ("kanagawa", "kanagawa"),
    // Iogurte: a paleta "indigo" do kitty e o colorscheme "sassa" do Neovim/Vim
    ("indigo", "sassa"),
];

/// Temas globais em destaque: (paleta do kitty, nome, etiqueta). Vêm primeiro, na ordem daqui.
const FEATURED: [(&str, &str, &str); 1] = [("indigo", "Iogurte", "Popular")];

/// O tema do editor mais parecido com a paleta do kitty.
pub fn closest(palette_id: &str, palette: &Colors, schemes: &BTreeMap<String, Colors>) -> Option<String> {
    if let Some((_, s)) = SAME.iter().find(|(p, s)| *p == palette_id && schemes.contains_key(*s)) {
        return Some(s.to_string());
    }
    schemes
        .iter()
        .filter(|(id, _)| id.as_str() != "auto")
        .filter_map(|(id, c)| {
            let mut total = 0.0;
            for (k, e, w) in PAIRS {
                let (Some(a), Some(b)) = (get(palette, k), get(c, e)) else { continue };
                total += w * dist(a, b);
            }
            // claro com claro, escuro com escuro
            if let (Some(a), Some(b)) = (get(palette, "background"), get(c, "bg0")) {
                if (luma(a) > 140.0) != (luma(b) > 140.0) {
                    total += 5000.0;
                }
            }
            Some((id.clone(), total))
        })
        .min_by(|a, b| a.1.total_cmp(&b.1))
        .map(|(id, _)| id)
}

/// "solarized_dark" -> "Solarized dark", "onedark" -> "Onedark" (quando a paleta não tem rótulo).
fn pretty(s: &str) -> String {
    let t = s.replace('_', " ");
    let mut c = t.chars();
    c.next().map(|f| f.to_uppercase().collect::<String>() + c.as_str()).unwrap_or_default()
}

fn label(services: &Services, module: &str, key: &str, value: &str) -> String {
    services
        .manifests
        .iter()
        .find(|(m, _)| m.id == module)
        .and_then(|(m, _)| m.options.get(key))
        .and_then(|d| match &d.kind {
            hiraku_core::manifest::OptionKind::Choice { labels, .. } => labels.get(value).cloned(),
            _ => None,
        })
        .unwrap_or_else(|| value.to_string())
}

/// A fonte está nesta máquina? (`fc-list` se houver; senão, a pasta que o módulo usa)
fn font_installed(family: &str, dest: Option<&Path>) -> bool {
    if let Ok(out) = std::process::Command::new("fc-list").args([":", "family"]).output() {
        if out.status.success() {
            let text = String::from_utf8_lossy(&out.stdout);
            return text.lines().any(|l| l.split(',').any(|f| f.trim() == family));
        }
    }
    dest.is_some_and(|d| d.is_dir() && std::fs::read_dir(d).map_or(false, |mut r| r.next().is_some()))
}

impl Services {
    fn settings_now(&self) -> Result<Settings, String> {
        Settings::load(&self.settings_file).map_err(|e| e.to_string())
    }

    /// Os temas globais (um por paleta do kitty), com o que cada programa recebe.
    pub fn global_themes(&self) -> Vec<GlobalTheme> {
        let palettes = self.all_previews("kitty", "palette");
        let nvim = self.all_previews("nvim", "colorscheme");
        let vim = self.all_previews("vim", "colorscheme");
        let settings = self.settings_now().unwrap_or_default();
        let opt = |m: &str, k: &str| settings.options.get(m).and_then(|o| o.get(k)).cloned();
        let order: Vec<String> = self
            .manifests
            .iter()
            .find(|(m, _)| m.id == "kitty")
            .and_then(|(m, _)| m.options.get("palette"))
            .and_then(|d| match &d.kind {
                hiraku_core::manifest::OptionKind::Choice { values, .. } => Some(values.clone()),
                _ => None,
            })
            .unwrap_or_else(|| palettes.keys().cloned().collect());
        let mut themes: Vec<GlobalTheme> = order
            .iter()
            .filter_map(|id| palettes.get(id).map(|c| (id, c)))
            .map(|(id, c)| {
                let pick = |k: &str| get(c, k).map(hex).unwrap_or_default();
                let n = closest(id, c, &nvim);
                let v = closest(id, c, &vim);
                let bg = get(c, "background").unwrap_or((0, 0, 0));
                let accent = get(c, "active_border_color").or_else(|| get(c, "color4")).map(hex).unwrap_or_default();
                let bar = get(c, "inactive_tab_background").or_else(|| get(c, "color0")).map(hex).unwrap_or_else(|| hex(bg));
                let featured = FEATURED.iter().find(|(p, ..)| p == id);
                let current = opt("kitty", "palette").as_deref() == Some(id.as_str())
                    && n.as_ref().map_or(true, |n| opt("nvim", "colorscheme").as_ref() == Some(n) || !settings.modules.iter().any(|m| m == "nvim"));
                GlobalTheme {
                    id: id.clone(),
                    name: featured.map(|(_, n, _)| n.to_string()).unwrap_or_else(|| pretty(&label(self, "kitty", "palette", id))),
                    swatches: ["background", "foreground", "color1", "color2", "color3", "color4", "color5", "color6"].iter().map(|k| pick(k)).collect(),
                    light: luma(bg) > 140.0,
                    nvim_name: n.as_ref().map(|x| label(self, "nvim", "colorscheme", x)),
                    vim_name: v.as_ref().map(|x| label(self, "vim", "colorscheme", x)),
                    nvim: n,
                    vim: v,
                    tmux: [accent, bar, pick("foreground")],
                    current,
                    tag: featured.map(|(.., t)| t.to_string()),
                }
            })
            .collect();
        // destacados primeiro (ordenação estável: o resto mantém a ordem do kitty)
        themes.sort_by_key(|t| FEATURED.iter().position(|(p, ..)| *p == t.id).unwrap_or(usize::MAX));
        themes
    }

    /// Aplica o tema global: kitty, Neovim, Vim e tmux juntos (desfazível no histórico).
    /// Devolve o recado e os módulos habilitados que mudaram (para sincronizar).
    pub fn apply_global_theme(&self, id: &str) -> Result<(String, Vec<String>), String> {
        let t = self.global_themes().into_iter().find(|t| t.id == id).ok_or_else(|| format!("tema '{id}' não existe"))?;
        let mut s = self.settings_now()?;
        let before = s.clone();
        s.set_option("kitty", "palette", &t.id);
        if let Some(n) = &t.nvim {
            s.set_option("nvim", "colorscheme", n);
        }
        if let Some(v) = &t.vim {
            s.set_option("vim", "colorscheme", v);
        }
        s.set_option("tmux", "accent", &t.tmux[0]);
        s.set_option("tmux", "status_bg", &t.tmux[1]);
        s.set_option("tmux", "status_fg", &t.tmux[2]);
        self.commit(&s, Some(&format!("Tema global «{}»", t.name)))?;
        let changed = changed_enabled(&before, &s);
        Ok((format!("Tema «{}» em tudo: kitty, Neovim, Vim e tmux.", t.name), changed))
    }

    /// As Nerd Fonts que o registry instala.
    pub fn fonts(&self) -> Vec<FontInfo> {
        let settings = self.settings_now().unwrap_or_default();
        let active = settings.options.get("kitty").and_then(|o| o.get("font_family")).cloned().or_else(|| {
            self.manifests.iter().find(|(m, _)| m.id == "kitty").and_then(|(m, _)| m.options.get("font_family")).map(|d| d.default_text())
        });
        let families: Vec<String> = self
            .manifests
            .iter()
            .find(|(m, _)| m.id == "kitty")
            .and_then(|(m, _)| m.options.get("font_family"))
            .and_then(|d| match &d.kind {
                hiraku_core::manifest::OptionKind::Choice { values, .. } => Some(values.clone()),
                _ => None,
            })
            .unwrap_or_default();
        let home = self.env.home.clone();
        families
            .into_iter()
            .filter_map(|family| {
                // "JetBrainsMono Nerd Font" -> módulo font-jetbrains-mono (pelo nome da pasta de destino)
                let key = family.split(' ').next().unwrap_or("").to_lowercase();
                let (m, _) = self.manifests.iter().find(|(m, _)| {
                    m.id.starts_with("font-") && m.install.iter().any(|i| match &i.method {
                        hiraku_core::manifest::Method::Release { dest, .. } => dest.to_lowercase().contains(&key),
                        hiraku_core::manifest::Method::Pkg { names, .. } => names.values().any(|n| n.replace('-', "").contains(&key.replace('-', ""))),
                        _ => false,
                    })
                })?;
                let dest = m.install.iter().find_map(|i| match &i.method {
                    hiraku_core::manifest::Method::Release { dest, .. } => hiraku_core::paths::expand_tilde(dest, home.as_deref()).ok(),
                    _ => None,
                });
                Some(FontInfo {
                    module: m.id.clone(),
                    description: m.description.clone(),
                    installed: font_installed(&family, dest.as_deref()),
                    enabled: settings.modules.contains(&m.id),
                    active: active.as_deref() == Some(family.as_str()),
                    family,
                })
            })
            .collect()
    }

    /// Usa a fonte: habilita o módulo dela (se preciso) e põe no kitty.
    pub fn apply_font(&self, family: &str) -> Result<(String, Vec<String>), String> {
        let f = self.fonts().into_iter().find(|f| f.family == family).ok_or_else(|| format!("fonte '{family}' não existe no registry"))?;
        let mut s = self.settings_now()?;
        let before = s.clone();
        s.enable(&f.module);
        s.set_option("kitty", "font_family", &f.family);
        self.commit(&s, Some(&format!("Fonte «{}»", f.family)))?;
        let mut changed = changed_enabled(&before, &s);
        if !changed.contains(&f.module) && !f.installed {
            changed.push(f.module.clone());
        }
        Ok((format!("Fonte do terminal: {}{}", f.family, if f.installed { "" } else { " (instala no próximo sync)" }), changed))
    }

    /// Liga/desliga os ícones (Nerd Font) no Neovim e no Vim juntos.
    pub fn set_icons(&self, on: bool) -> Result<(String, Vec<String>), String> {
        let mut s = self.settings_now()?;
        let before = s.clone();
        let v = if on { "true" } else { "false" };
        for (m, k) in [("nvim", "nerd_font"), ("nvim", "tab_icons"), ("vim", "nerd_font")] {
            s.set_option(m, k, v);
        }
        self.commit(&s, Some(if on { "Ícones ligados nos editores" } else { "Ícones desligados nos editores" }))?;
        Ok((format!("Ícones {} no Neovim e no Vim.", if on { "ligados" } else { "desligados" }), changed_enabled(&before, &s)))
    }
}

/// Módulos habilitados cujas preferências mudaram (os que precisam de sync).
fn changed_enabled(before: &Settings, after: &Settings) -> Vec<String> {
    after
        .modules
        .iter()
        .filter(|m| before.options.get(*m) != after.options.get(*m) || !before.modules.contains(m))
        .cloned()
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn colors(pairs: &[(&str, Rgb)]) -> Colors {
        pairs.iter().map(|(k, c)| (k.to_string(), *c)).collect()
    }

    #[test]
    fn picks_same_name_then_closest_colors_and_keeps_light_with_light() {
        let mut schemes = BTreeMap::new();
        schemes.insert("auto".to_string(), colors(&[("bg0", (0, 0, 0))]));
        schemes.insert("escuro-azul".to_string(), colors(&[("bg0", (20, 24, 40)), ("fg0", (220, 220, 230)), ("blue", (90, 140, 255))]));
        schemes.insert("escuro-verde".to_string(), colors(&[("bg0", (10, 30, 12)), ("fg0", (200, 230, 200)), ("blue", (90, 200, 120))]));
        schemes.insert("claro".to_string(), colors(&[("bg0", (250, 250, 245)), ("fg0", (30, 30, 30)), ("blue", (40, 80, 200))]));
        schemes.insert("tokyonight-night".to_string(), colors(&[("bg0", (200, 0, 0))]));

        let navy = colors(&[("background", (22, 26, 44)), ("foreground", (230, 230, 240)), ("color4", (100, 150, 255))]);
        assert_eq!(closest("navy", &navy, &schemes).as_deref(), Some("escuro-azul"));
        let forest = colors(&[("background", (12, 28, 14)), ("foreground", (210, 230, 210)), ("color4", (80, 190, 110))]);
        assert_eq!(closest("forest", &forest, &schemes).as_deref(), Some("escuro-verde"));
        let paper = colors(&[("background", (240, 240, 230)), ("foreground", (40, 40, 40)), ("color4", (60, 90, 200))]);
        assert_eq!(closest("solarized_light", &paper, &schemes).as_deref(), Some("claro"));
        // mesmo nome nos dois lados: direto, mesmo com cores diferentes
        assert_eq!(closest("tokyo", &navy, &schemes).as_deref(), Some("tokyonight-night"));
        // "auto" nunca é escolhido
        assert_ne!(closest("x", &colors(&[("background", (0, 0, 0))]), &schemes).as_deref(), Some("auto"));
    }

    #[test]
    fn iogurte_is_featured_first_with_its_editor_theme() {
        use hiraku_core::env::{Arch, Environment, Os, Privilege};
        let tmp = tempfile::tempdir().unwrap();
        let reg = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../registry/modules");
        let services = Services {
            env: Environment { os: Os::Linux, arch: Some(Arch::X86_64), distro: None, pkg_manager: None, privilege: Privilege::None, use_root: false, home: Some(tmp.path().to_path_buf()) },
            state_dir: tmp.path().join("state"),
            settings_file: tmp.path().join("cfg/settings.toml"),
            manifests: hiraku_core::registry::load_dir_with_paths(&reg).unwrap(),
            registry_version: 0,
            registry_source: "local".to_string(),
            registry_override: Some(reg),
            extensions: Vec::new(),
            origin: "app".to_string(),
        };
        let themes = services.global_themes();
        let first = &themes[0];
        assert_eq!((first.id.as_str(), first.name.as_str(), first.tag.as_deref()), ("indigo", "Iogurte", Some("Popular")));
        assert_eq!(first.nvim.as_deref(), Some("sassa"));
        assert_eq!(first.vim.as_deref(), Some("sassa"));
        assert_eq!(first.nvim_name.as_deref(), Some("Iogurte"));
        assert!(themes[1..].iter().all(|t| t.tag.is_none()));
    }
}
