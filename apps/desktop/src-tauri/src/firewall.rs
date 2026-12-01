//! Firewall do Windows para a sala na rede (bug de 30/11/2026: "o anfitrião não responde").
//!
//! Na primeira vez que o app abre a sala, o Windows pergunta se libera a rede. Se a pessoa
//! fecha o aviso, ou se a rede está como "Pública", o Windows cria regras de **bloqueio**
//! para o app, e o amigo não acha a sala nem conecta. Aqui o anfitrião troca essas regras
//! por uma regra de entrada liberada para este executável, com a confirmação do Windows
//! (UAC). Só o anfitrião precisa: quem entra só faz conexões de saída e recebe a resposta
//! da busca pelo código, que o Windows aceita por padrão.

use crate::app::Resultado;

/// Nome da regra criada no Firewall do Windows.
/// Sem espaços nem parênteses, para não depender de aspas no `netsh`.
pub const NOME_REGRA: &str = "Simulador-de-Dublagem-sala";

/// `Some(true)` se a regra de entrada já existe; `Some(false)` se não; `None` fora do Windows
/// ou se não foi possível consultar.
pub fn liberado() -> Option<bool> {
    #[cfg(windows)]
    {
        let saida = comando("netsh")
            .args(["advfirewall", "firewall", "show", "rule"])
            .arg(format!("name={NOME_REGRA}"))
            .output()
            .ok()?;
        Some(saida.status.success())
    }
    #[cfg(not(windows))]
    {
        None
    }
}

/// Apaga as regras (inclusive de bloqueio) deste executável e cria uma regra de entrada
/// liberada para todas as redes. Pede a confirmação do Windows (UAC).
pub fn liberar(pasta_temp: &std::path::Path) -> Resultado<()> {
    #[cfg(windows)]
    {
        let exe = std::env::current_exe().map_err(|e| e.to_string())?;
        let exe = exe.display().to_string();
        std::fs::create_dir_all(pasta_temp).map_err(|e| e.to_string())?;
        let script = pasta_temp.join("liberar-firewall.cmd");
        let conteudo = format!(
            "@echo off\r\n\
             chcp 65001 >nul\r\n\
             netsh advfirewall firewall delete rule name=all program=\"{exe}\" >nul 2>&1\r\n\
             netsh advfirewall firewall delete rule name=\"{NOME_REGRA}\" >nul 2>&1\r\n\
             netsh advfirewall firewall add rule name=\"{NOME_REGRA}\" dir=in action=allow program=\"{exe}\" enable=yes profile=any\r\n"
        );
        std::fs::write(&script, conteudo).map_err(|e| e.to_string())?;
        let ps = format!(
            "try {{ Start-Process -FilePath '{}' -Verb RunAs -Wait -WindowStyle Hidden -ErrorAction Stop; exit 0 }} catch {{ exit 1 }}",
            script.display().to_string().replace('\'', "''")
        );
        let status = comando("powershell")
            .args(["-NoProfile", "-ExecutionPolicy", "Bypass", "-Command", &ps])
            .status()
            .map_err(|e| format!("Não foi possível abrir o PowerShell: {e}"))?;
        let _ = std::fs::remove_file(&script);
        if !status.success() {
            return Err("O Windows não liberou: a confirmação foi cancelada.".into());
        }
        match liberado() {
            Some(true) => Ok(()),
            _ => Err("A regra não apareceu no Firewall. Tente de novo ou libere o app manualmente em Segurança do Windows > Firewall.".into()),
        }
    }
    #[cfg(not(windows))]
    {
        let _ = pasta_temp;
        Err("Só é preciso no Windows.".into())
    }
}

#[cfg(windows)]
fn comando(programa: &str) -> std::process::Command {
    use std::os::windows::process::CommandExt;
    const CREATE_NO_WINDOW: u32 = 0x0800_0000;
    let mut c = std::process::Command::new(programa);
    c.creation_flags(CREATE_NO_WINDOW);
    c
}
