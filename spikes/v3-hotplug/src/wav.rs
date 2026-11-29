//! Gravador WAV incremental (float 32), finalizado mesmo quando o fluxo cai.
//! Mostra o comportamento pedido por RF-AUD-04: o áudio já capturado fica salvo.

use std::fs::File;
use std::io::{BufWriter, Seek, SeekFrom, Write};
use std::path::Path;

pub struct GravadorWav {
    arq: BufWriter<File>,
    bytes_dados: u32,
    pub taxa: u32,
    pub canais: u16,
}

impl GravadorWav {
    pub fn criar(p: &Path, taxa: u32, canais: u16) -> std::io::Result<Self> {
        let mut arq = BufWriter::new(File::create(p)?);
        arq.write_all(&cabecalho(taxa, canais, 0))?;
        Ok(Self {
            arq,
            bytes_dados: 0,
            taxa,
            canais,
        })
    }

    pub fn escrever(&mut self, amostras: &[f32]) -> std::io::Result<()> {
        for a in amostras {
            self.arq.write_all(&a.to_le_bytes())?;
        }
        self.bytes_dados += (amostras.len() * 4) as u32;
        Ok(())
    }

    pub fn segundos(&self) -> f64 {
        self.bytes_dados as f64 / (4.0 * self.canais as f64 * self.taxa as f64)
    }

    /// Reescreve o cabeçalho com o tamanho final e fecha o arquivo.
    pub fn finalizar(mut self) -> std::io::Result<f64> {
        let s = self.segundos();
        self.arq.flush()?;
        let mut f = self.arq.into_inner().map_err(|e| e.into_error())?;
        f.seek(SeekFrom::Start(0))?;
        f.write_all(&cabecalho(self.taxa, self.canais, self.bytes_dados))?;
        f.sync_all()?;
        Ok(s)
    }
}

fn cabecalho(taxa: u32, canais: u16, bytes_dados: u32) -> Vec<u8> {
    let mut b = Vec::with_capacity(44);
    b.extend_from_slice(b"RIFF");
    b.extend_from_slice(&(36 + bytes_dados).to_le_bytes());
    b.extend_from_slice(b"WAVEfmt ");
    b.extend_from_slice(&16u32.to_le_bytes());
    b.extend_from_slice(&3u16.to_le_bytes()); // IEEE float
    b.extend_from_slice(&canais.to_le_bytes());
    b.extend_from_slice(&taxa.to_le_bytes());
    b.extend_from_slice(&(taxa * 4 * canais as u32).to_le_bytes());
    b.extend_from_slice(&(4 * canais).to_le_bytes());
    b.extend_from_slice(&32u16.to_le_bytes());
    b.extend_from_slice(b"data");
    b.extend_from_slice(&bytes_dados.to_le_bytes());
    b
}

#[cfg(test)]
mod testes {
    use super::*;

    #[test]
    fn rf_aud_04_take_incompleto_fica_valido_apos_finalizar() {
        let dir = std::env::temp_dir().join(format!("v3-wav-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let p = dir.join("take.wav");
        let mut g = GravadorWav::criar(&p, 48_000, 1).unwrap();
        g.escrever(&vec![0.25; 24_000]).unwrap();
        let s = g.finalizar().unwrap();
        assert!((s - 0.5).abs() < 1e-9);
        let b = std::fs::read(&p).unwrap();
        assert_eq!(b.len(), 44 + 24_000 * 4);
        assert_eq!(&b[0..4], b"RIFF");
        assert_eq!(u32::from_le_bytes(b[40..44].try_into().unwrap()), 96_000);
        assert_eq!(u32::from_le_bytes(b[4..8].try_into().unwrap()), 36 + 96_000);
        std::fs::remove_dir_all(dir).unwrap();
    }
}
