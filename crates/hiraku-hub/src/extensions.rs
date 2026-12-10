//! Extensões locais no app e no terminal: listar com o que cada uma pode fazer,
//! permitir (com Desfazer no Histórico), revogar e criar uma nova a partir do esqueleto.

use std::path::Path;

use hiraku_core::extensions::{self as ext, ExtState, Permissions, Trust};
use hiraku_core::history::{History, SystemChange};
use serde::Serialize;

use crate::services::Services;

#[derive(Debug, Clone, Serialize)]
pub struct ExtInfo {
    pub id: String,
    pub name: String,
    pub description: String,
    pub state: ExtState,
    pub problem: Option<String>,
    pub permissions: Permissions,
    pub dir: String,
    /// Habilitada no settings (entra no sync quando permitida).
    pub enabled: bool,
}

/// Chave do histórico: a permissão de uma extensão (o hash permitido, ou nada).
pub(crate) fn trust_key(state_dir: &Path, id: &str) -> String {
    format!("ext|{id}|{}", state_dir.display())
}

pub(crate) fn read_trust_key(id: &str, state_dir: &str) -> Option<String> {
    Trust::load(&ext::trust_path(Path::new(state_dir))).allowed.get(id).cloned()
}

pub(crate) fn write_trust_key(id: &str, state_dir: &str, value: Option<&str>) -> Result<(), String> {
    let path = ext::trust_path(Path::new(state_dir));
    let mut t = Trust::load(&path);
    match value {
        Some(d) => t.allowed.insert(id.to_string(), d.to_string()),
        None => t.allowed.remove(id),
    };
    t.save(&path).map_err(|e| format!("não consegui gravar {}: {e}", path.display()))
}

impl Services {
    pub fn extensions_dir(&self) -> std::path::PathBuf {
        ext::extensions_dir(&self.config_dir())
    }

    pub fn extensions_list(&self) -> Vec<ExtInfo> {
        let enabled = hiraku_core::settings::Settings::load(&self.settings_file).map(|s| s.modules).unwrap_or_default();
        self.extensions
            .iter()
            .map(|e| ExtInfo {
                id: e.folder.clone(),
                name: e.manifest.as_ref().map_or_else(|| e.folder.clone(), |m| m.name.clone()),
                description: e.manifest.as_ref().map(|m| m.description.clone()).unwrap_or_default(),
                state: e.state,
                problem: e.problem.clone(),
                permissions: e.permissions.clone(),
                dir: e.dir.display().to_string(),
                enabled: enabled.contains(&e.folder),
            })
            .collect()
    }

    /// Permite a extensão como ela está agora (o hash dos arquivos). Vai para o
    /// Histórico: Desfazer volta à permissão de antes.
    pub fn extension_allow(&mut self, id: &str) -> Result<String, String> {
        self.reload_registry()?;
        let e = self.extensions.iter().find(|e| e.folder == id).ok_or_else(|| format!("extensão '{id}' não encontrada em {}", self.extensions_dir().display()))?;
        if e.state == ExtState::Broken {
            return Err(format!("{id} tem um problema: {}", e.problem.as_deref().unwrap_or("?")));
        }
        if e.state == ExtState::Allowed {
            return Ok(format!("{id} já estava permitida"));
        }
        let name = e.manifest.as_ref().map_or(id, |m| m.name.as_str()).to_string();
        let digest = e.digest.clone();
        self.set_trust(id, Some(&digest), &format!("Extensão «{name}» permitida"))?;
        Ok(format!("{name}: permitida. Habilite em Módulos para entrar no sync."))
    }

    pub fn extension_revoke(&mut self, id: &str) -> Result<String, String> {
        self.reload_registry()?;
        let name = self
            .extensions
            .iter()
            .find(|e| e.folder == id)
            .and_then(|e| e.manifest.as_ref().map(|m| m.name.clone()))
            .unwrap_or_else(|| id.to_string());
        if read_trust_key(id, &self.state_dir.display().to_string()).is_none() {
            return Ok(format!("{name} não estava permitida"));
        }
        self.set_trust(id, None, &format!("Extensão «{name}» sem permissão"))?;
        Ok(format!("{name}: permissão retirada; fica fora do sync (o que já instalou continua)."))
    }

    fn set_trust(&mut self, id: &str, digest: Option<&str>, title: &str) -> Result<(), String> {
        let key = trust_key(&self.state_dir, id);
        let sd = self.state_dir.display().to_string();
        let before = read_trust_key(id, &sd);
        write_trust_key(id, &sd, digest)?;
        History::new(&self.state_dir)
            .record_system(
                title,
                vec![format!("Extensões · {id}: {}", if digest.is_some() { "permitida" } else { "sem permissão" })],
                vec![SystemChange { key, before, after: digest.map(String::from) }],
                &self.origin,
                None,
            )
            .map_err(|e| e.to_string())?;
        self.reload_registry()
    }

    /// Cria o esqueleto de uma extensão nova e devolve a pasta.
    pub fn extension_new(&mut self, id: &str, name: &str) -> Result<String, String> {
        if self.manifests.iter().any(|(m, _)| m.id == id) {
            return Err(format!("já existe um módulo '{id}'"));
        }
        let dir = ext::scaffold(&self.extensions_dir(), id, name)?;
        self.reload_registry()?;
        Ok(dir.display().to_string())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use hiraku_core::env::Environment;
    use hiraku_core::settings::Settings;
    use std::path::PathBuf;

    fn services(root: &Path) -> Services {
        let reg = root.join("reg");
        std::fs::create_dir_all(reg.join("oficial")).unwrap();
        std::fs::write(reg.join("oficial/module.toml"), "schema = 1\nid = \"oficial\"\nname = \"O\"\n").unwrap();
        let mut s = Services {
            env: Environment::detect().unwrap(),
            state_dir: root.join("state"),
            settings_file: root.join("config/settings.toml"),
            manifests: Vec::new(),
            registry_version: 0,
            registry_source: String::new(),
            registry_override: Some(reg),
            extensions: Vec::new(),
            origin: "teste".to_string(),
        };
        s.reload_registry().unwrap();
        s
    }

    #[test]
    fn new_allow_undo_and_hold_back_from_sync() {
        let tmp = tempfile::tempdir().unwrap();
        let mut s = services(tmp.path());
        let dir = s.extension_new("minha", "Minha").unwrap();
        assert!(PathBuf::from(&dir).join("module.toml").is_file());
        assert!(s.extension_new("oficial", "").is_err(), "não pode ter o id de um oficial");
        assert_eq!(s.extensions_list()[0].state, ExtState::Pending);
        assert!(!s.manifests.iter().any(|(m, _)| m.id == "minha"), "sem permissão não entra");

        // habilitada sem permissão: o sync pula com uma nota, sem erro
        let mut st = Settings { modules: vec!["oficial".into(), "minha".into()], ..Default::default() };
        let notes = ext::hold_back(&mut st.modules, &s.extensions);
        assert_eq!(st.modules, ["oficial"]);
        assert!(notes[0].contains("ainda não foi permitida"));

        s.extension_allow("minha").unwrap();
        assert_eq!(s.extensions_list()[0].state, ExtState::Allowed);
        assert!(s.manifests.iter().any(|(m, _)| m.id == "minha"));
        let snap_local = hiraku_core::history::History::new(&s.state_dir).entries();
        let last = snap_local.iter().max_by_key(|e| e.id).unwrap();
        assert!(last.title.contains("permitida"));

        // Desfazer no Histórico tira a permissão
        s.system_undo(last.id).unwrap();
        s.reload_registry().unwrap();
        assert_eq!(s.extensions_list()[0].state, ExtState::Pending);

        s.extension_allow("minha").unwrap();
        s.extension_revoke("minha").unwrap();
        assert_eq!(s.extensions_list()[0].state, ExtState::Pending);
    }
}
