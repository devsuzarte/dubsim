//! Onde está o FFmpeg (contratos-mvp §3.4). Lógica pura, testável sem mexer no ambiente.

use std::ffi::OsString;
use std::path::{Path, PathBuf};

use crate::MediaError;

/// Variável de ambiente que aponta para o ffmpeg (usada também por `scripts/verificar.ps1`).
pub const VARIAVEL_FFMPEG: &str = "DUBSIM_FFMPEG";
/// Nome do sidecar do Tauri no Windows x64 (`externalBin` + target triple).
pub const NOME_SIDECAR_WINDOWS: &str = "ffmpeg-x86_64-pc-windows-msvc.exe";

fn nome_no_path() -> String {
    format!("ffmpeg{}", std::env::consts::EXE_SUFFIX)
}

fn nomes_ao_lado() -> Vec<String> {
    let mut v = vec!["ffmpeg.exe".to_string(), NOME_SIDECAR_WINDOWS.to_string()];
    let local = nome_no_path();
    if !v.contains(&local) {
        v.push(local);
    }
    v
}

/// Ordem: `var` (DUBSIM_FFMPEG); `dir_exe` (pasta do executável); `path` (PATH).
pub(crate) fn localizar_em(
    var: Option<OsString>,
    dir_exe: Option<&Path>,
    path: Option<OsString>,
) -> Result<PathBuf, MediaError> {
    if let Some(v) = var.filter(|v| !v.is_empty()) {
        let p = PathBuf::from(v);
        return if p.is_file() {
            Ok(p)
        } else {
            Err(MediaError::VariavelInvalida(p))
        };
    }
    if let Some(dir) = dir_exe {
        for n in nomes_ao_lado() {
            let p = dir.join(n);
            if p.is_file() {
                return Ok(p);
            }
        }
    }
    if let Some(path) = path {
        for dir in std::env::split_paths(&path) {
            let p = dir.join(nome_no_path());
            if p.is_file() {
                return Ok(p);
            }
        }
    }
    Err(MediaError::FfmpegNaoEncontrado)
}

/// ffprobe ao lado do ffmpeg: primeiro o nome do ffmpeg com "ffmpeg" trocado por
/// "ffprobe" (mantém o sufixo do target triple do sidecar), depois `ffprobe.exe`/`ffprobe`.
pub(crate) fn ffprobe_ao_lado(ffmpeg: &Path) -> Option<PathBuf> {
    let dir = ffmpeg.parent()?;
    let nome = ffmpeg.file_name()?.to_string_lossy().to_string();
    let mut candidatos = Vec::new();
    if let Some(i) = nome.to_ascii_lowercase().find("ffmpeg") {
        candidatos.push(format!("{}ffprobe{}", &nome[..i], &nome[i + 6..]));
    }
    candidatos.push(format!("ffprobe{}", std::env::consts::EXE_SUFFIX));
    candidatos.push("ffprobe.exe".into());
    candidatos.push("ffprobe".into());
    candidatos
        .into_iter()
        .map(|n| dir.join(n))
        .find(|p| p.is_file() && p != ffmpeg)
}

#[cfg(test)]
mod testes {
    use super::*;

    fn criar(p: &Path) {
        std::fs::write(p, b"").unwrap();
    }

    #[test]
    fn rf_edt_10_ordem_variavel_ao_lado_do_executavel_e_path() {
        let raiz = tempfile::tempdir().unwrap();
        let exe = raiz.path().join("app");
        let bin = raiz.path().join("bin");
        std::fs::create_dir_all(&exe).unwrap();
        std::fs::create_dir_all(&bin).unwrap();
        let no_path = bin.join(nome_no_path());
        criar(&no_path);
        let path = std::env::join_paths([&bin]).unwrap();
        // só no PATH
        assert_eq!(
            localizar_em(None, Some(&exe), Some(path.clone())).unwrap(),
            no_path
        );
        // ao lado do executável (nome do sidecar) ganha do PATH
        let sidecar = exe.join(NOME_SIDECAR_WINDOWS);
        criar(&sidecar);
        assert_eq!(
            localizar_em(None, Some(&exe), Some(path.clone())).unwrap(),
            sidecar
        );
        // ffmpeg.exe ao lado ganha do sidecar
        let instalado = exe.join("ffmpeg.exe");
        criar(&instalado);
        assert_eq!(
            localizar_em(None, Some(&exe), Some(path.clone())).unwrap(),
            instalado
        );
        // a variável ganha de tudo; vazia é ignorada
        let var = raiz.path().join("meu-ffmpeg");
        criar(&var);
        assert_eq!(
            localizar_em(Some(var.clone().into()), Some(&exe), Some(path.clone())).unwrap(),
            var
        );
        assert_eq!(
            localizar_em(Some(OsString::new()), Some(&exe), Some(path)).unwrap(),
            instalado
        );
    }

    #[test]
    fn rf_edt_10_erros_de_localizacao_em_portugues() {
        let raiz = tempfile::tempdir().unwrap();
        let e = localizar_em(Some(raiz.path().join("nada").into()), None, None).unwrap_err();
        assert!(matches!(e, MediaError::VariavelInvalida(_)));
        assert!(e.to_string().contains("DUBSIM_FFMPEG"));
        let e = localizar_em(None, Some(raiz.path()), Some(OsString::new())).unwrap_err();
        assert!(matches!(e, MediaError::FfmpegNaoEncontrado));
        assert!(e.to_string().starts_with("FFmpeg não encontrado"));
    }

    #[test]
    fn rf_edt_10_ffprobe_ao_lado_com_o_mesmo_sufixo_do_sidecar() {
        let raiz = tempfile::tempdir().unwrap();
        let d = raiz.path();
        let ffmpeg = d.join(NOME_SIDECAR_WINDOWS);
        criar(&ffmpeg);
        assert_eq!(ffprobe_ao_lado(&ffmpeg), None);
        let simples = d.join("ffprobe.exe");
        criar(&simples);
        assert_eq!(ffprobe_ao_lado(&ffmpeg), Some(simples));
        let triple = d.join("ffprobe-x86_64-pc-windows-msvc.exe");
        criar(&triple);
        assert_eq!(ffprobe_ao_lado(&ffmpeg), Some(triple));
    }
}
