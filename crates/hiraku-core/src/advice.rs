//! O que fazer quando um módulo dá problema no sync: lê o erro (os textos do
//! `Error` e dos comandos) e devolve, em português, o que provavelmente aconteceu e
//! qual ação resolve. O app transforma as ações em botões; o CLI imprime o texto.

use serde::{Deserialize, Serialize};

/// Sugestão para um módulo que falhou, ficou com conflito ou foi pulado.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Advice {
    /// O que aconteceu e o que fazer.
    pub text: String,
    /// Ações oferecidas, na ordem: "retry", "sudo", "mode_user", "health", "conflicts",
    /// "registry", "pin", "log", "enable_prereqs", "disable".
    #[serde(default)]
    pub actions: Vec<String>,
}

fn advice(text: &str, actions: &[&str]) -> Advice {
    Advice { text: text.to_string(), actions: actions.iter().map(|a| a.to_string()).collect() }
}

fn has(s: &str, any: &[&str]) -> bool {
    any.iter().any(|p| s.contains(p))
}

const PKG_MANAGERS: [&str; 4] = ["`dnf", "`apt-get", "`pacman", "`zypper"];

/// Sugestão para um erro de módulo (o texto de `ModuleReport::error`).
pub fn for_error(error: &str) -> Advice {
    let e = error.to_lowercase();
    let pkg = PKG_MANAGERS.iter().any(|p| e.contains(p)) || e.contains("`sudo dnf") || e.contains("`sudo apt-get");

    if e.contains("outro hiraku já está em execução") {
        return advice("Outro sync do hiraku estava rodando (talvez o agendado). Espere ele terminar e tente de novo.", &["retry"]);
    }
    if has(&e, &["privilégio de root", "exige senha", "a password is required", "precisa de root", "a terminal is required"]) {
        return advice(
            "Instalar pelo gerenciador de pacotes precisa da senha do sudo. Sincronize de novo e digite a senha, ou use o modo \"Só no meu usuário\" (tudo em ~/.local, sem senha).",
            &["sudo", "mode_user"],
        );
    }
    if e.contains("checksum não confere") || e.contains("sha256 não confere") {
        return advice(
            "O arquivo baixado não bate com o registry: o download veio corrompido ou o projeto trocou o arquivo dessa versão. Tente de novo; se repetir, fixe a versão que você já tem até o registry ser corrigido.",
            &["retry", "pin"],
        );
    }
    if e.contains("falha no download") || (e.contains("`git") && has(&e, &["could not resolve", "unable to access", "connection"])) {
        if has(&e, &["status code 404", "http 404", ": 404", " 404 "]) {
            return advice("O arquivo não existe mais no site (a versão foi removida). Busque o registry novo: a versão nova deve resolver.", &["registry", "retry"]);
        }
        if has(&e, &["403", "429", "rate limit"]) {
            return advice("O site recusou o download agora (limite de acessos). Espere alguns minutos e tente de novo.", &["retry"]);
        }
        if has(&e, &["status code 5", "http 5", " 500", " 502", " 503", " 504"]) {
            return advice("O site de download está com problema agora. Tente mais tarde.", &["retry"]);
        }
        return advice("Sem conexão com a internet, ou o site não respondeu. Confira a rede e tente de novo.", &["retry"]);
    }
    if e.contains("falha ao extrair") {
        return advice("O arquivo baixado veio estragado ou num formato inesperado. Tente de novo; se repetir, o projeto pode ter mudado o pacote.", &["retry", "log"]);
    }
    if e.contains("git não encontrado") || e.contains("`git` não") {
        return advice("Falta o git para baixar os plugins. Habilite \"Pré-requisitos de build\" (git, gcc, make, unzip) ou instale o git.", &["enable_prereqs"]);
    }
    if pkg {
        if has(&e, &["could not get lock", "unable to lock", "is locked", "lock file", "waiting for cache lock", "another app is currently holding", "process is using it"]) {
            return advice("Outro programa está usando o gerenciador de pacotes (talvez a atualização automática do sistema). Espere terminar e tente de novo.", &["retry"]);
        }
        if has(&e, &["unable to locate package", "no match for argument", "target not found", "not found in package names", "no provider of", "has no installation candidate"]) {
            return advice(
                "O pacote não foi achado nos repositórios desta distro. Atualize a lista de pacotes (ex.: sudo apt update) ou use o modo \"Só no meu usuário\", que baixa a versão oficial.",
                &["mode_user", "retry"],
            );
        }
        return advice("O gerenciador de pacotes falhou. Veja o log; tentar de novo resolve falhas passageiras de rede.", &["retry", "log"]);
    }
    if e.contains("não tem passo de instalação compatível") || e.contains("nenhum passo de instalação compatível") {
        return advice(
            "Não há como instalar este programa neste sistema ou neste modo. Com sudo, o modo \"Sistema\" pode usar o pacote da distro.",
            &[],
        );
    }
    if has(&e, &["no space left", "sem espaço"]) {
        return advice("Disco cheio. Libere espaço e tente de novo.", &["retry"]);
    }
    if has(&e, &["permission denied", "permissão negada", "operation not permitted", "read-only file system"]) {
        return advice(
            "Sem permissão para gravar um arquivo ou pasta (pode ser de outro usuário ou do root). Verificar integridade mostra qual, e o Reparar tenta de novo.",
            &["health"],
        );
    }
    if e.contains("a validação") && e.contains("rejeitou") {
        return advice(
            "O arquivo gerado não passou na verificação do próprio programa, então nada foi alterado. Confira as opções avançadas (Extra) desse programa.",
            &["log"],
        );
    }
    if e.starts_with("hook '") {
        return advice(
            "O programa foi instalado, mas um script de ajuste depois da instalação falhou. Veja o log; Verificar integridade mostra se algo ficou faltando.",
            &["log", "health"],
        );
    }
    if e.contains("módulo não existe no registry") {
        return advice("Este módulo saiu do registry. Desabilite-o (o que já foi instalado continua).", &["disable"]);
    }
    if e.starts_with("configs:") || e.starts_with("opções:") || e.contains("toml inválido") {
        return advice("Uma configuração não pôde ser aplicada. Verificar integridade mostra o que está diferente.", &["health", "log"]);
    }
    advice("Algo deu errado. Veja o log; Verificar integridade costuma apontar o que falta.", &["log", "health"])
}

/// Sugestão para um módulo do relatório (`None` se está tudo bem).
pub fn for_module(status_failed: bool, error: Option<&str>, detail: Option<&str>, conflicts: usize, skipped: bool) -> Option<Advice> {
    if let Some(e) = error {
        return Some(for_error(e));
    }
    if status_failed {
        return Some(for_error(""));
    }
    if conflicts > 0 {
        return Some(advice(
            &format!(
                "{} seu{} foi editado e o hiraku também quer mudar: nada foi sobrescrito. Decida em Conflitos o que fica.",
                if conflicts == 1 { "Um arquivo" } else { "Arquivos" },
                if conflicts == 1 { "" } else { "s" }
            ),
            &["conflicts"],
        ));
    }
    if skipped {
        let d = detail.unwrap_or_default();
        if d.starts_with("dependência '") {
            let dep = d.split('\'').nth(1).unwrap_or("a dependência");
            return Some(advice(&format!("Depende de {dep}, que falhou. Resolva {dep} primeiro; as configurações deste já foram aplicadas."), &[]));
        }
        if has(&d.to_lowercase(), &["sudo", "root"]) {
            return Some(for_error(d));
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    fn actions(e: &str) -> Vec<String> {
        for_error(e).actions
    }

    #[test]
    fn classifies_common_failures() {
        assert_eq!(actions("falha no download de https://x/a.tar.gz: Dns Failed: resolve dns name"), ["retry"]);
        assert!(for_error("falha no download de https://x: Dns Failed").text.contains("internet"));
        assert_eq!(actions("falha no download de https://x: status code 404"), ["registry", "retry"]);
        assert_eq!(actions("checksum não confere: esperado aa, obtido bb"), ["retry", "pin"]);
        assert_eq!(actions("não foi possível obter privilégio de root: `sudo -v` terminou com exit status: 1"), ["sudo", "mode_user"]);
        assert_eq!(actions("comando `sudo apt-get install -y tmux` falhou: E: Could not get lock /var/lib/dpkg/lock-frontend"), ["retry"]);
        assert_eq!(actions("comando `sudo dnf install -y kitty` falhou: No match for argument: kitty"), ["mode_user", "retry"]);
        assert_eq!(actions("git não encontrado no PATH"), ["enable_prereqs"]);
        assert_eq!(actions("falha ao ler/escrever /home/x/.vimrc: Permission denied (os error 13)"), ["health"]);
        assert_eq!(actions("hook 'plugins': terminou com exit status: 1"), ["log", "health"]);
        assert_eq!(actions("outro hiraku já está em execução: pid 42"), ["retry"]);
        assert_eq!(actions("algo totalmente novo"), ["log", "health"]);
    }

    #[test]
    fn module_level_advice() {
        assert!(for_module(false, None, None, 0, false).is_none(), "tudo bem: nada a sugerir");
        let c = for_module(false, None, None, 2, false).unwrap();
        assert_eq!(c.actions, ["conflicts"]);
        assert!(c.text.starts_with("Arquivos seus"));
        let d = for_module(false, None, Some("dependência 'font-jetbrains-mono' falhou: instalação pulada"), 0, true).unwrap();
        assert!(d.text.contains("font-jetbrains-mono"));
        let s = for_module(false, None, Some("precisa de root e o sudo exige senha (modo não interativo)"), 0, true).unwrap();
        assert_eq!(s.actions, ["sudo", "mode_user"]);
    }
}
