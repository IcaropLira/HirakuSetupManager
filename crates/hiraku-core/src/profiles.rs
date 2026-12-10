//! Perfis: um conjunto inteiro de preferências (módulos, opções, estilos, versões
//! fixadas) com nome, para trocar de setup de uma vez — "Competição", "Escrita",
//! "Minimalista" — ou só pegar uma parte ("só o Neovim desse perfil").
//!
//! - Ficam em `<config>/profiles/<slug>.toml`; o ativo, em `profiles/.ativo`.
//! - Os perfis prontos (`builtin`) vêm embutidos e usam estilos do registry, então
//!   continuam valendo quando as opções mudam.
//! - Aplicar um perfil grava o settings por `history::save_settings`: dá para desfazer.
//! - Exportar/importar é o próprio arquivo TOML (com `hiraku_profile = 1`), validado
//!   ao importar.
//! - O modo de instalação (user/system) e o endereço do registry são da máquina:
//!   nunca entram num perfil.

use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::error::{io_err, Error, Result};
use crate::history;
use crate::lockfile::now_secs;
use crate::manifest::Manifest;
use crate::settings::Settings;

/// Maior arquivo aceito na importação.
pub const MAX_IMPORT: usize = 512 * 1024;

/// Um estilo do registry que o perfil aplica (por cima das opções dele).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PresetRef {
    pub module: String,
    pub id: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Profile {
    /// Marca o arquivo como perfil do hiraku (exportação/importação).
    #[serde(default = "one")]
    pub hiraku_profile: u32,
    pub name: String,
    #[serde(default)]
    pub description: String,
    #[serde(default)]
    pub icon: String,
    #[serde(default)]
    pub created_at: u64,
    #[serde(default)]
    pub updated_at: u64,
    #[serde(default)]
    pub modules: Vec<String>,
    #[serde(default)]
    pub pins: BTreeMap<String, String>,
    #[serde(default)]
    pub options: BTreeMap<String, BTreeMap<String, String>>,
    /// Estilos aplicados depois das opções (perfis prontos usam isso).
    #[serde(default, rename = "preset", skip_serializing_if = "Vec::is_empty")]
    pub presets: Vec<PresetRef>,
}

fn one() -> u32 {
    1
}

impl Profile {
    /// Perfil com as preferências atuais (sem modo nem registry, que são da máquina).
    pub fn from_settings(name: &str, description: &str, icon: &str, s: &Settings) -> Profile {
        let now = now_secs();
        Profile {
            hiraku_profile: 1,
            name: name.trim().to_string(),
            description: description.trim().to_string(),
            icon: icon.trim().to_string(),
            created_at: now,
            updated_at: now,
            modules: s.modules.clone(),
            pins: s.pins.clone(),
            options: s.options.clone(),
            presets: Vec::new(),
        }
    }

    /// As preferências que este perfil dá, a partir de `current` (que fornece o modo e
    /// o registry). `only` = só estes módulos (perfil parcial): o resto fica como está.
    pub fn settings_from(&self, current: &Settings, manifests: &[&Manifest], only: Option<&[String]>) -> Settings {
        let mut full = Settings { modules: Vec::new(), pins: BTreeMap::new(), options: BTreeMap::new(), ..current.clone() };
        for m in &self.modules {
            full.enable(m);
        }
        full.pins = self.pins.clone();
        full.options = self.options.clone();
        for p in &self.presets {
            // estilo que não existe mais no registry: ignora (o resto do perfil vale)
            let _ = full.apply_preset(manifests, &p.module, &p.id);
        }
        let Some(only) = only else { return full };
        let mut out = current.clone();
        for m in only {
            if full.modules.contains(m) {
                out.enable(m);
            } else {
                out.disable(m);
            }
            match full.options.get(m) {
                Some(o) => {
                    out.options.insert(m.clone(), o.clone());
                }
                None => {
                    out.options.remove(m);
                }
            }
            match full.pins.get(m) {
                Some(v) => {
                    out.pins.insert(m.clone(), v.clone());
                }
                None => {
                    out.pins.remove(m);
                }
            }
        }
        out
    }

    /// Módulos que o perfil toca (habilita ou tem opção/pin/estilo).
    pub fn touched(&self) -> Vec<String> {
        let set: BTreeSet<String> = self
            .modules
            .iter()
            .chain(self.options.keys())
            .chain(self.pins.keys())
            .chain(self.presets.iter().map(|p| &p.module))
            .cloned()
            .collect();
        set.into_iter().collect()
    }
}

/// Resumo para listas (app e CLI).
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct ProfileInfo {
    pub slug: String,
    pub name: String,
    pub description: String,
    pub icon: String,
    pub modules: Vec<String>,
    pub builtin: bool,
    pub active: bool,
    pub updated_at: u64,
}

// ------------------------------------------------------------------ perfis prontos

fn builtin(slug: &str, name: &str, icon: &str, description: &str, modules: &[&str], presets: &[(&str, &str)], options: &[(&str, &str, &str)]) -> (String, Profile) {
    let mut opts: BTreeMap<String, BTreeMap<String, String>> = BTreeMap::new();
    for (m, k, v) in options {
        opts.entry(m.to_string()).or_default().insert(k.to_string(), v.to_string());
    }
    (
        slug.to_string(),
        Profile {
            hiraku_profile: 1,
            name: name.to_string(),
            description: description.to_string(),
            icon: icon.to_string(),
            created_at: 0,
            updated_at: 0,
            modules: modules.iter().map(|s| s.to_string()).collect(),
            pins: BTreeMap::new(),
            options: opts,
            presets: presets.iter().map(|(m, id)| PresetRef { module: m.to_string(), id: id.to_string() }).collect(),
        },
    )
}

/// Perfis que vêm com o app (não dá para apagar; dá para duplicar e mudar).
pub fn builtins() -> Vec<(String, Profile)> {
    vec![
        builtin(
            "pronto-competicao",
            "Programação competitiva",
            "⚔",
            "Vim e Neovim afiados para maratona (C++/Python, compilar e testar com um atalho), kitty, tmux e a fonte JetBrains Mono.",
            &["kitty", "tmux", "shell", "vim", "nvim", "font-jetbrains-mono", "fzf", "ripgrep"],
            &[("nvim", "competicao"), ("vim", "competicao"), ("nvim", "classico"), ("vim", "classico")],
            &[],
        ),
        builtin(
            "pronto-desenvolvimento",
            "Desenvolvimento",
            "⌘",
            "Neovim de projeto (LSP, git, explorador), lazygit, ferramentas de terminal modernas e starship.",
            &["kitty", "tmux", "shell", "nvim", "dev-prereqs", "font-jetbrains-mono", "fzf", "ripgrep", "fd", "bat", "eza", "zoxide", "lazygit", "starship"],
            &[("nvim", "projeto"), ("nvim", "inclinado")],
            &[],
        ),
        builtin(
            "pronto-escrita",
            "Escrita",
            "✎",
            "Editor limpo para texto e Markdown: modo foco, quebra de linha suave, aparência de papel e glow para ler.",
            &["kitty", "shell", "nvim", "glow", "font-fira-code"],
            &[("nvim", "escrita"), ("nvim", "papel"), ("nvim", "sem-barras")],
            &[],
        ),
        builtin(
            "pronto-minimalista",
            "Minimalista",
            "○",
            "O mínimo que funciona bem: Neovim leve, barras enxutas, kitty e tmux.",
            &["kitty", "tmux", "shell", "nvim"],
            &[("nvim", "leve"), ("nvim", "enxuto"), ("nvim", "zen")],
            &[],
        ),
    ]
}

// ------------------------------------------------------------------ armazenamento

pub struct Profiles {
    dir: PathBuf,
}

/// Nome de arquivo seguro a partir do nome do perfil.
pub fn slugify(name: &str) -> String {
    let mut out = String::new();
    for c in name.trim().chars().flat_map(char::to_lowercase) {
        let c = match c {
            'á' | 'à' | 'â' | 'ã' | 'ä' => 'a',
            'é' | 'è' | 'ê' | 'ë' => 'e',
            'í' | 'ì' | 'î' | 'ï' => 'i',
            'ó' | 'ò' | 'ô' | 'õ' | 'ö' => 'o',
            'ú' | 'ù' | 'û' | 'ü' => 'u',
            'ç' => 'c',
            'ñ' => 'n',
            c => c,
        };
        if c.is_ascii_alphanumeric() {
            out.push(c);
        } else if !out.ends_with('-') && !out.is_empty() {
            out.push('-');
        }
    }
    let out = out.trim_end_matches('-').chars().take(48).collect::<String>();
    if out.is_empty() { "perfil".to_string() } else { out }
}

fn valid_slug(slug: &str) -> bool {
    !slug.is_empty() && slug.len() <= 64 && slug.chars().all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-') && !slug.starts_with('-')
}

impl Profiles {
    pub fn new(config_dir: &Path) -> Profiles {
        Profiles { dir: config_dir.join("profiles") }
    }

    fn path(&self, slug: &str) -> Result<PathBuf> {
        if !valid_slug(slug) {
            return Err(Error::Unsupported(format!("nome de perfil inválido: '{slug}'")));
        }
        Ok(self.dir.join(format!("{slug}.toml")))
    }

    pub fn active(&self) -> Option<String> {
        fs::read_to_string(self.dir.join(".ativo")).ok().map(|s| s.trim().to_string()).filter(|s| valid_slug(s))
    }

    fn set_active(&self, slug: Option<&str>) -> Result<()> {
        let f = self.dir.join(".ativo");
        match slug {
            Some(s) => {
                fs::create_dir_all(&self.dir).map_err(io_err(&self.dir))?;
                fs::write(&f, s).map_err(io_err(&f))
            }
            None => {
                let _ = fs::remove_file(&f);
                Ok(())
            }
        }
    }

    /// Um perfil pelo slug (os do usuário primeiro, depois os prontos).
    pub fn get(&self, slug: &str) -> Result<(Profile, bool)> {
        let path = self.path(slug)?;
        if path.exists() {
            let text = fs::read_to_string(&path).map_err(io_err(&path))?;
            let p: Profile = toml::from_str(&text).map_err(|source| Error::Parse { origin: path.display().to_string(), source })?;
            return Ok((p, false));
        }
        builtins()
            .into_iter()
            .find(|(s, _)| s == slug)
            .map(|(_, p)| (p, true))
            .ok_or_else(|| Error::Unsupported(format!("o perfil '{slug}' não existe (veja hiraku profile list)")))
    }

    /// Acha pelo slug ou pelo nome (sem diferenciar maiúscula).
    pub fn find(&self, name_or_slug: &str) -> Result<String> {
        let wanted = name_or_slug.trim();
        let all = self.list();
        all.iter()
            .find(|p| p.slug == wanted)
            .or_else(|| all.iter().find(|p| p.name.eq_ignore_ascii_case(wanted)))
            .or_else(|| all.iter().find(|p| p.slug == slugify(wanted)))
            .map(|p| p.slug.clone())
            .ok_or_else(|| Error::Unsupported(format!("o perfil '{wanted}' não existe (veja hiraku profile list)")))
    }

    /// Os do usuário (mais novos primeiro) e depois os prontos.
    pub fn list(&self) -> Vec<ProfileInfo> {
        let active = self.active();
        let info = |slug: &str, p: &Profile, builtin: bool| ProfileInfo {
            slug: slug.to_string(),
            name: p.name.clone(),
            description: p.description.clone(),
            icon: p.icon.clone(),
            modules: p.modules.clone(),
            builtin,
            active: active.as_deref() == Some(slug),
            updated_at: p.updated_at,
        };
        let mut mine = Vec::new();
        if let Ok(rd) = fs::read_dir(&self.dir) {
            for e in rd.flatten() {
                let name = e.file_name().to_string_lossy().to_string();
                let Some(slug) = name.strip_suffix(".toml") else { continue };
                if let Ok((p, _)) = self.get(slug) {
                    mine.push(info(slug, &p, false));
                }
            }
        }
        mine.sort_by(|a, b| b.updated_at.cmp(&a.updated_at).then(a.name.cmp(&b.name)));
        let builtin: Vec<ProfileInfo> = builtins().iter().filter(|(s, _)| !self.dir.join(format!("{s}.toml")).exists()).map(|(s, p)| info(s, p, true)).collect();
        mine.into_iter().chain(builtin).collect()
    }

    fn unique_slug(&self, name: &str) -> String {
        let base = slugify(name);
        let taken = |s: &str| self.dir.join(format!("{s}.toml")).exists() || builtins().iter().any(|(b, _)| b == s);
        if !taken(&base) {
            return base;
        }
        (2..).map(|n| format!("{base}-{n}")).find(|s| !taken(s)).unwrap()
    }

    /// Grava um perfil. `slug = None` cria um novo (nome único).
    pub fn put(&self, slug: Option<&str>, mut profile: Profile) -> Result<String> {
        if profile.name.trim().is_empty() {
            return Err(Error::Unsupported("o perfil precisa de um nome".to_string()));
        }
        let slug = match slug {
            Some(s) => s.to_string(),
            None => self.unique_slug(&profile.name),
        };
        let path = self.path(&slug)?;
        profile.hiraku_profile = 1;
        profile.updated_at = now_secs();
        if profile.created_at == 0 {
            profile.created_at = profile.updated_at;
        }
        fs::create_dir_all(&self.dir).map_err(io_err(&self.dir))?;
        let text = toml::to_string_pretty(&profile).map_err(|e| Error::Serialize(e.to_string()))?;
        let tmp = path.with_extension("tmp");
        fs::write(&tmp, text).map_err(io_err(&tmp))?;
        fs::rename(&tmp, &path).map_err(io_err(&path))?;
        Ok(slug)
    }

    /// Salva as preferências atuais como perfil (novo, ou por cima de `slug`).
    pub fn save_current(&self, current: &Settings, name: &str, description: &str, icon: &str, slug: Option<&str>) -> Result<String> {
        if let Some(s) = slug {
            if builtins().iter().any(|(b, _)| b == s) && !self.dir.join(format!("{s}.toml")).exists() {
                return Err(Error::Unsupported("perfis prontos não mudam: duplique e mude a cópia".to_string()));
            }
        }
        let mut p = Profile::from_settings(name, description, icon, current);
        if let Some(Ok((old, _))) = slug.map(|s| self.get(s)) {
            p.created_at = old.created_at;
        }
        let slug = self.put(slug, p)?;
        self.set_active(Some(&slug))?;
        Ok(slug)
    }

    pub fn duplicate(&self, slug: &str, new_name: Option<&str>) -> Result<String> {
        let (mut p, _) = self.get(slug)?;
        p.name = new_name.map(str::to_string).unwrap_or_else(|| format!("{} (cópia)", p.name));
        p.created_at = 0;
        self.put(None, p)
    }

    pub fn rename(&self, slug: &str, name: &str, description: Option<&str>, icon: Option<&str>) -> Result<()> {
        let (mut p, builtin) = self.get(slug)?;
        if builtin {
            return Err(Error::Unsupported("perfis prontos não mudam: duplique e mude a cópia".to_string()));
        }
        p.name = name.trim().to_string();
        if let Some(d) = description {
            p.description = d.trim().to_string();
        }
        if let Some(i) = icon {
            p.icon = i.trim().to_string();
        }
        self.put(Some(slug), p).map(|_| ())
    }

    pub fn delete(&self, slug: &str) -> Result<()> {
        let path = self.path(slug)?;
        if !path.exists() {
            return Err(Error::Unsupported(if builtins().iter().any(|(b, _)| b == slug) {
                "perfis prontos não podem ser apagados".to_string()
            } else {
                format!("o perfil '{slug}' não existe")
            }));
        }
        fs::remove_file(&path).map_err(io_err(&path))?;
        if self.active().as_deref() == Some(slug) {
            self.set_active(None)?;
        }
        Ok(())
    }

    /// Aplica o perfil (inteiro ou `only` alguns módulos): grava o settings com
    /// histórico (desfazível) e devolve a entrada e os módulos que precisam de sync.
    pub fn apply(
        &self,
        slug: &str,
        only: Option<&[String]>,
        settings_file: &Path,
        state_dir: &Path,
        manifests: &[&Manifest],
        source: &str,
    ) -> Result<(Option<history::Entry>, Vec<String>)> {
        let (p, _) = self.get(slug)?;
        let current = Settings::load(settings_file)?;
        let target = p.settings_from(&current, manifests, only);
        let (_, modules) = history::describe(&current, &target, manifests);
        let title = match only {
            Some(m) => format!("Perfil «{}»: só {}", p.name, m.join(", ")),
            None => format!("Perfil «{}» aplicado", p.name),
        };
        let entry = history::save_settings(settings_file, state_dir, &target, manifests, Some(&title), source)?;
        if only.is_none() {
            self.set_active(Some(slug))?;
        }
        Ok((entry, modules))
    }

    /// O que mudaria de `a` para `b`. "atual" = as preferências de agora.
    pub fn compare(&self, a: &str, b: &str, current: &Settings, manifests: &[&Manifest]) -> Result<Vec<String>> {
        let load = |s: &str| -> Result<Settings> {
            if s == "atual" {
                Ok(current.clone())
            } else {
                Ok(self.get(s)?.0.settings_from(current, manifests, None))
            }
        };
        let (lines, _) = history::describe(&load(a)?, &load(b)?, manifests);
        Ok(lines)
    }

    /// Texto para exportar (o arquivo do perfil).
    pub fn export(&self, slug: &str) -> Result<String> {
        let (p, _) = self.get(slug)?;
        let head = format!(
            "# Perfil do Hiraku Setup Manager: {}\n# Importe no app (Perfis › Importar) ou com: hiraku profile import <arquivo>\n",
            p.name.replace('\n', " ")
        );
        Ok(head + &toml::to_string_pretty(&p).map_err(|e| Error::Serialize(e.to_string()))?)
    }

    /// Importa um perfil exportado. Devolve o slug novo e avisos (módulos que este
    /// registry não conhece ficam no arquivo, mas não fazem nada).
    pub fn import(&self, text: &str, known: &[&Manifest]) -> Result<(String, Vec<String>)> {
        if text.len() > MAX_IMPORT {
            return Err(Error::Unsupported("arquivo grande demais para ser um perfil".to_string()));
        }
        let p: Profile = toml::from_str(text).map_err(|source| Error::Parse { origin: "perfil importado".to_string(), source })?;
        if p.hiraku_profile != 1 {
            return Err(Error::Unsupported(format!("versão de perfil desconhecida: {}", p.hiraku_profile)));
        }
        if p.name.trim().is_empty() {
            return Err(Error::Unsupported("o perfil não tem nome".to_string()));
        }
        let mut warnings = Vec::new();
        let unknown: Vec<String> = p.touched().into_iter().filter(|m| !known.iter().any(|k| &k.id == m)).collect();
        if !unknown.is_empty() {
            warnings.push(format!("módulos que este registry não tem (ficam guardados, mas não fazem nada): {}", unknown.join(", ")));
        }
        for pr in &p.presets {
            if let Some(m) = known.iter().find(|k| k.id == pr.module) {
                if !m.presets.iter().any(|x| x.id == pr.id) {
                    warnings.push(format!("o estilo '{}' do {} não existe mais aqui", pr.id, pr.module));
                }
            }
        }
        let p = Profile { created_at: 0, ..p };
        let slug = self.put(None, p)?;
        Ok((slug, warnings))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn s(modules: &[&str], opts: &[(&str, &str, &str)]) -> Settings {
        let mut out = Settings::default();
        for m in modules {
            out.enable(m);
        }
        for (m, k, v) in opts {
            out.set_option(m, k, v);
        }
        out
    }

    #[test]
    fn slugs() {
        assert_eq!(slugify("Programação Competitiva!"), "programacao-competitiva");
        assert_eq!(slugify("  "), "perfil");
        assert_eq!(slugify("../../etc"), "etc");
        assert!(!valid_slug("../x"));
        assert!(!valid_slug("A"));
    }

    #[test]
    fn save_apply_full_and_partial_with_undo() {
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("settings.toml");
        let ps = Profiles::new(dir.path());
        let mut work = s(&["kitty", "nvim", "tmux"], &[("nvim", "colorscheme", "nord"), ("kitty", "palette", "dracula")]);
        work.mode = Some(crate::settings::Mode::User);
        work.save(&file).unwrap();
        let slug = ps.save_current(&work, "Trabalho", "do dia a dia", "★", None).unwrap();
        assert_eq!(slug, "trabalho");
        assert_eq!(ps.active().as_deref(), Some("trabalho"));

        let other = s(&["nvim"], &[("nvim", "colorscheme", "kanagawa")]);
        other.save(&file).unwrap();
        let casa = ps.save_current(&other, "Casa", "", "", None).unwrap();

        // inteiro: volta tudo, mas o modo é da máquina e fica
        let mut machine = other.clone();
        machine.mode = Some(crate::settings::Mode::System);
        machine.save(&file).unwrap();
        let (entry, modules) = ps.apply(&slug, None, &file, dir.path(), &[], "app").unwrap();
        let now = Settings::load(&file).unwrap();
        assert_eq!(now.modules, ["kitty", "nvim", "tmux"]);
        assert_eq!(now.options["kitty"]["palette"], "dracula");
        assert_eq!(now.mode, Some(crate::settings::Mode::System), "modo não vem do perfil");
        assert!(modules.contains(&"kitty".to_string()));
        assert_eq!(entry.as_ref().unwrap().title, "Perfil «Trabalho» aplicado");
        assert_eq!(ps.active().as_deref(), Some("trabalho"));

        // parcial: só o nvim do "Casa"; kitty e tmux ficam
        ps.apply(&casa, Some(&["nvim".to_string()]), &file, dir.path(), &[], "app").unwrap();
        let now = Settings::load(&file).unwrap();
        assert_eq!(now.options["nvim"]["colorscheme"], "kanagawa");
        assert_eq!(now.options["kitty"]["palette"], "dracula");
        assert!(now.modules.contains(&"tmux".to_string()));
        assert_eq!(ps.active().as_deref(), Some("trabalho"), "parcial não troca o ativo");

        // aplicar é desfazível pelo histórico
        let last = history::History::new(dir.path()).entries().pop().unwrap();
        assert!(last.title.contains("só nvim"));
        history::restore_settings(&file, dir.path(), last.id, history::Restore::Undo, &[], "app").unwrap();
        assert_eq!(Settings::load(&file).unwrap().options["nvim"]["colorscheme"], "nord");

        // comparar
        let diff = ps.compare(&slug, &casa, &now, &[]).unwrap();
        assert!(diff.iter().any(|l| l.contains("kitty desabilitado")), "{diff:?}");
        assert!(ps.compare("atual", "atual", &now, &[]).unwrap().is_empty());
    }

    #[test]
    fn export_import_duplicate_delete_and_builtins() {
        let dir = tempfile::tempdir().unwrap();
        let ps = Profiles::new(dir.path());
        let slug = ps.save_current(&s(&["nvim", "sumiu"], &[("nvim", "colorscheme", "nord")]), "Meu", "", "", None).unwrap();
        let text = ps.export(&slug).unwrap();
        assert!(text.starts_with("# Perfil do Hiraku"));
        let nvim = Manifest::from_toml_str("schema = 1\nid = \"nvim\"\nname = \"Neovim\"\n", "nvim").unwrap();
        let (copy, warnings) = ps.import(&text, &[&nvim]).unwrap();
        assert_eq!(copy, "meu-2");
        assert!(warnings[0].contains("sumiu"));
        assert_eq!(ps.get(&copy).unwrap().0.options, ps.get(&slug).unwrap().0.options);
        assert!(ps.import("nao = [é toml", &[]).is_err());
        assert!(ps.import("hiraku_profile = 9\nname = \"x\"", &[]).is_err());
        assert!(ps.import(&"x".repeat(MAX_IMPORT + 1), &[]).is_err());

        let dup = ps.duplicate("pronto-escrita", None).unwrap();
        assert_eq!(ps.get(&dup).unwrap().0.name, "Escrita (cópia)");
        assert!(ps.delete("pronto-escrita").is_err());
        assert!(ps.rename("pronto-escrita", "x", None, None).is_err());
        ps.delete(&slug).unwrap();
        assert!(ps.get(&slug).is_err());
        let list = ps.list();
        assert!(list.iter().any(|p| p.slug == "pronto-competicao" && p.builtin));
        assert_eq!(ps.find("escrita").unwrap(), "pronto-escrita");
    }

    /// Os perfis prontos só usam módulos e estilos que existem no registry.
    #[test]
    fn builtins_match_the_registry() {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../registry/modules");
        let all = crate::registry::load_dir(&root).unwrap();
        for (slug, p) in builtins() {
            for m in &p.modules {
                assert!(all.iter().any(|x| &x.id == m), "{slug}: módulo {m} não existe");
            }
            for pr in &p.presets {
                let m = all.iter().find(|x| x.id == pr.module).unwrap();
                assert!(m.presets.iter().any(|x| x.id == pr.id), "{slug}: estilo {}/{} não existe", pr.module, pr.id);
            }
            let refs: Vec<&Manifest> = all.iter().collect();
            let got = p.settings_from(&Settings::default(), &refs, None);
            assert_eq!(got.options["nvim"]["perfil"].is_empty(), false, "{slug}: estilo aplicado");
        }
    }
}
