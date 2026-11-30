//! Execução do FFmpeg com progresso (`-progress pipe:1`), cancelamento e temp + rename.

use std::ffi::OsString;
use std::io::{BufRead, BufReader, Read};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

use dubsim_domain::Ms;

use crate::MediaError;

/// Comando para o executável dado, sem janela de console no Windows.
pub(crate) fn comando(programa: &Path) -> Command {
    #[allow(unused_mut)]
    let mut c = Command::new(programa);
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        c.creation_flags(CREATE_NO_WINDOW);
    }
    c
}

/// Arquivo temporário ao lado do destino; só vira o destino quando o FFmpeg termina bem.
pub(crate) fn caminho_parcial(destino: &Path) -> PathBuf {
    let mut nome = destino
        .file_name()
        .map(|n| n.to_os_string())
        .unwrap_or_default();
    nome.push(".parcial");
    destino.with_file_name(nome)
}

/// Lê uma linha de `-progress` e devolve o tempo de saída em microssegundos.
pub(crate) fn tempo_progresso_us(linha: &str) -> Option<f64> {
    let (k, v) = linha.trim().split_once('=')?;
    match k {
        // `out_time_ms` também está em microssegundos (nome histórico do FFmpeg)
        "out_time_us" | "out_time_ms" => v.trim().parse::<f64>().ok().filter(|x| *x >= 0.0),
        "out_time" => {
            let mut p = v.trim().split(':');
            let h: f64 = p.next()?.parse().ok()?;
            let m: f64 = p.next()?.parse().ok()?;
            let s: f64 = p.next()?.parse().ok()?;
            Some(((h * 60.0 + m) * 60.0 + s) * 1e6)
        }
        _ => None,
    }
}

fn resumo_erro(stderr: &str) -> String {
    let linhas: Vec<&str> = stderr
        .lines()
        .map(str::trim)
        .filter(|l| !l.is_empty())
        .collect();
    let ini = linhas.len().saturating_sub(8);
    let r = linhas[ini..].join(" | ");
    if r.is_empty() {
        "sem mensagem".into()
    } else {
        r
    }
}

/// Roda o FFmpeg escrevendo em `temp` e, se tudo der certo, renomeia para `destino`.
pub(crate) fn executar(
    ffmpeg: &Path,
    args: &[OsString],
    duracao_ms: Ms,
    temp: &Path,
    destino: &Path,
    progresso: &dyn Fn(f32),
    cancelar: &AtomicBool,
) -> Result<(), MediaError> {
    let _ = std::fs::remove_file(temp);
    if cancelar.load(Ordering::SeqCst) {
        return Err(MediaError::Cancelado);
    }
    let mut filho = comando(ffmpeg)
        .args(args)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|erro| MediaError::Executar {
            programa: ffmpeg.to_path_buf(),
            erro,
        })?;
    let stdout = filho.stdout.take().expect("stdout do ffmpeg");
    let mut stderr = filho.stderr.take().expect("stderr do ffmpeg");
    let (tx, rx) = std::sync::mpsc::channel();
    let leitor = std::thread::spawn(move || {
        for l in BufReader::new(stdout).lines().map_while(Result::ok) {
            if tx.send(l).is_err() {
                break;
            }
        }
    });
    let erros = std::thread::spawn(move || {
        let mut s = String::new();
        let _ = stderr.read_to_string(&mut s);
        s
    });
    let mut ultimo = 0.0f32;
    let status = loop {
        while let Ok(l) = rx.try_recv() {
            if let Some(us) = tempo_progresso_us(&l) {
                if duracao_ms > 0 {
                    let p = ((us / 1000.0) / duracao_ms as f64).clamp(0.0, 1.0) as f32;
                    if p > ultimo {
                        ultimo = p;
                        progresso(p);
                    }
                }
            }
        }
        if cancelar.load(Ordering::SeqCst) {
            let _ = filho.kill();
            let _ = filho.wait();
            let _ = leitor.join();
            let _ = erros.join();
            let _ = std::fs::remove_file(temp);
            return Err(MediaError::Cancelado);
        }
        match filho.try_wait() {
            Ok(Some(st)) => break st,
            Ok(None) => std::thread::sleep(Duration::from_millis(20)),
            Err(e) => {
                let _ = filho.kill();
                let _ = std::fs::remove_file(temp);
                return Err(MediaError::Io(e));
            }
        }
    };
    let _ = leitor.join();
    let stderr = erros.join().unwrap_or_default();
    if !status.success() {
        let _ = std::fs::remove_file(temp);
        return Err(MediaError::Falhou {
            codigo: status
                .code()
                .map(|c| c.to_string())
                .unwrap_or_else(|| "interrompido".into()),
            detalhe: resumo_erro(&stderr),
        });
    }
    if let Err(e) = std::fs::rename(temp, destino) {
        let _ = std::fs::remove_file(temp);
        return Err(MediaError::Io(e));
    }
    progresso(1.0);
    Ok(())
}

#[cfg(test)]
mod testes {
    use super::*;

    #[test]
    fn rf_prj_06_parcial_fica_ao_lado_do_destino() {
        assert_eq!(
            caminho_parcial(Path::new("/x/y/cena.mp4")),
            PathBuf::from("/x/y/cena.mp4.parcial")
        );
    }

    #[test]
    fn rf_prj_06_linhas_de_progresso() {
        assert_eq!(tempo_progresso_us("out_time_us=1500000"), Some(1.5e6));
        assert_eq!(tempo_progresso_us("out_time_ms=2000000"), Some(2e6));
        assert_eq!(tempo_progresso_us("out_time=00:01:02.500000"), Some(62.5e6));
        assert_eq!(tempo_progresso_us("out_time_us=N/A"), None);
        assert_eq!(tempo_progresso_us("progress=end"), None);
        assert_eq!(tempo_progresso_us("out_time_us=-9"), None);
    }
}
