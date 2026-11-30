//! Leitura e escrita de WAV e gravação incremental durável (RF-DUB-08, RF-PRJ-04).
//!
//! - Leitura ([`read_wav`]): PCM inteiro de 8, 16, 24 e 32 bits e float de 32 bits, com
//!   qualquer número de canais, pela crate `hound`. Devolve `f32` intercalado.
//! - Escrita ([`write_wav`], [`WavRecorder`]): PCM inteiro de **24 bits**, cabeçalho
//!   canônico de 44 bytes (`RIFF`/`fmt `/`data`). Valores fora de ±1,0 são limitados.
//!
//! Durabilidade do [`WavRecorder`]: a cada no máximo 1 s (de áudio gravado ou de relógio,
//! o que vier primeiro) ele descarrega o buffer, reescreve os tamanhos do cabeçalho e chama
//! `sync_all`. Se o processo morrer, o arquivo continua um WAV válido com tudo o que foi
//! sincronizado (perda máxima de ~1 s); [`recover_wav`] ainda acerta o cabeçalho para
//! incluir os bytes que chegaram ao disco depois do último sincronismo.

use std::fs::File;
use std::io::{self, BufWriter, Read, Seek, SeekFrom, Write};
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use dubsim_domain::Ms;

use crate::{Audio, AudioError};

/// Bits por amostra dos WAV escritos por esta crate.
pub const BITS_ESCRITA: u16 = 24;
/// Intervalo máximo entre sincronismos do [`WavRecorder`] (RF-DUB-08).
pub const INTERVALO_SYNC: Duration = Duration::from_secs(1);
const TAMANHO_CABECALHO: u64 = 44;
const MAX_24: f32 = 8_388_607.0;

/// Lê um WAV inteiro (PCM 8/16/24/32 bits inteiro ou 32 bits float).
pub fn read_wav(path: &Path) -> Result<Audio, AudioError> {
    let erro = |detalhe: String| AudioError::Wav {
        arquivo: path.to_path_buf(),
        detalhe,
    };
    let mut r = hound::WavReader::open(path).map_err(|e| erro(e.to_string()))?;
    let spec = r.spec();
    let samples: Vec<f32> = match (spec.sample_format, spec.bits_per_sample) {
        (hound::SampleFormat::Float, 32) => r
            .samples::<f32>()
            .collect::<Result<_, _>>()
            .map_err(|e| erro(e.to_string()))?,
        (hound::SampleFormat::Int, b @ (8 | 16 | 24 | 32)) => {
            let escala = 1.0 / (1i64 << (b - 1)) as f32;
            r.samples::<i32>()
                .map(|s| s.map(|v| v as f32 * escala))
                .collect::<Result<_, _>>()
                .map_err(|e| erro(e.to_string()))?
        }
        (f, b) => {
            return Err(erro(format!(
                "formato {f:?} com {b} bits por amostra não é suportado"
            )))
        }
    };
    if spec.channels == 0 || spec.sample_rate == 0 {
        return Err(erro(
            "cabeçalho sem canais ou sem taxa de amostragem".into(),
        ));
    }
    Ok(Audio {
        sample_rate: spec.sample_rate,
        channels: spec.channels,
        samples,
    })
}

/// Escreve um WAV PCM 24 bits com as amostras intercaladas dadas.
pub fn write_wav(path: &Path, sample_rate: u32, channels: u16, samples: &[f32]) -> io::Result<()> {
    let bytes = bytes_dados(samples.len())?;
    let mut w = BufWriter::new(File::create(path)?);
    w.write_all(&cabecalho(sample_rate, channels, bytes))?;
    escrever_amostras(&mut w, samples)?;
    let f = w.into_inner().map_err(|e| e.into_error())?;
    f.sync_all()
}

fn bytes_dados(amostras: usize) -> io::Result<u32> {
    let b = amostras as u64 * 3;
    if b > (u32::MAX as u64 - TAMANHO_CABECALHO) {
        return Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            "áudio longo demais para um arquivo WAV (limite de 4 GB)",
        ));
    }
    Ok(b as u32)
}

fn escrever_amostras(w: &mut impl Write, samples: &[f32]) -> io::Result<()> {
    let mut buf = Vec::with_capacity(samples.len().min(16_384) * 3);
    for bloco in samples.chunks(16_384) {
        buf.clear();
        for &s in bloco {
            let v = (s.clamp(-1.0, 1.0) * MAX_24).round() as i32;
            buf.extend_from_slice(&v.to_le_bytes()[..3]);
        }
        w.write_all(&buf)?;
    }
    Ok(())
}

/// Cabeçalho canônico PCM inteiro de 24 bits com `bytes` bytes de dados.
fn cabecalho(taxa: u32, canais: u16, bytes: u32) -> [u8; 44] {
    let bloco = canais as u32 * 3;
    let mut b = [0u8; 44];
    b[0..4].copy_from_slice(b"RIFF");
    b[4..8].copy_from_slice(&(36 + bytes).to_le_bytes());
    b[8..16].copy_from_slice(b"WAVEfmt ");
    b[16..20].copy_from_slice(&16u32.to_le_bytes());
    b[20..22].copy_from_slice(&1u16.to_le_bytes()); // PCM inteiro
    b[22..24].copy_from_slice(&canais.to_le_bytes());
    b[24..28].copy_from_slice(&taxa.to_le_bytes());
    b[28..32].copy_from_slice(&(taxa * bloco).to_le_bytes());
    b[32..34].copy_from_slice(&(bloco as u16).to_le_bytes());
    b[34..36].copy_from_slice(&BITS_ESCRITA.to_le_bytes());
    b[36..40].copy_from_slice(b"data");
    b[40..44].copy_from_slice(&bytes.to_le_bytes());
    b
}

/// Gravador WAV incremental e durável (RF-DUB-08). PCM 24 bits.
pub struct WavRecorder {
    arq: BufWriter<File>,
    path: PathBuf,
    sample_rate: u32,
    channels: u16,
    bytes: u64,
    bytes_no_sync: u64,
    ultimo_sync: Instant,
    intervalo: Duration,
    finalizado: bool,
}

impl WavRecorder {
    /// Cria o arquivo (sobrescreve) com cabeçalho válido de 0 amostras, já sincronizado.
    pub fn create(path: &Path, sample_rate: u32, channels: u16) -> io::Result<Self> {
        if sample_rate == 0 || channels == 0 {
            return Err(io::Error::new(
                io::ErrorKind::InvalidInput,
                "taxa de amostragem e canais precisam ser maiores que zero",
            ));
        }
        let f = File::create(path)?;
        let mut arq = BufWriter::with_capacity(64 * 1024, f);
        arq.write_all(&cabecalho(sample_rate, channels, 0))?;
        arq.flush()?;
        arq.get_ref().sync_all()?;
        Ok(Self {
            arq,
            path: path.to_path_buf(),
            sample_rate,
            channels,
            bytes: 0,
            bytes_no_sync: 0,
            ultimo_sync: Instant::now(),
            intervalo: INTERVALO_SYNC,
            finalizado: false,
        })
    }

    /// Muda o intervalo máximo entre sincronismos (o padrão é [`INTERVALO_SYNC`]).
    pub fn with_sync_interval(mut self, intervalo: Duration) -> Self {
        self.intervalo = intervalo.min(INTERVALO_SYNC);
        self
    }

    pub fn path(&self) -> &Path {
        &self.path
    }

    pub fn sample_rate(&self) -> u32 {
        self.sample_rate
    }

    pub fn channels(&self) -> u16 {
        self.channels
    }

    /// Quadros gravados até agora.
    pub fn frames(&self) -> u64 {
        self.bytes / (3 * self.channels as u64)
    }

    /// Duração gravada até agora, em ms.
    pub fn duration_ms(&self) -> Ms {
        self.frames() * 1000 / self.sample_rate as u64
    }

    /// Acrescenta amostras intercaladas. Sincroniza quando passou o intervalo.
    pub fn write(&mut self, samples: &[f32]) -> io::Result<()> {
        bytes_dados(samples.len() + (self.bytes / 3) as usize)?;
        escrever_amostras(&mut self.arq, samples)?;
        self.bytes += samples.len() as u64 * 3;
        let bytes_intervalo =
            (self.sample_rate as f64 * self.channels as f64 * 3.0 * self.intervalo.as_secs_f64())
                as u64;
        if self.bytes - self.bytes_no_sync >= bytes_intervalo.max(1)
            || self.ultimo_sync.elapsed() >= self.intervalo
        {
            self.sync()?;
        }
        Ok(())
    }

    /// Descarrega o buffer, atualiza o cabeçalho e chama `sync_all`.
    pub fn sync(&mut self) -> io::Result<()> {
        self.arq.flush()?;
        let f = self.arq.get_mut();
        let bytes = self.bytes as u32;
        f.seek(SeekFrom::Start(4))?;
        f.write_all(&(36 + bytes).to_le_bytes())?;
        f.seek(SeekFrom::Start(40))?;
        f.write_all(&bytes.to_le_bytes())?;
        f.seek(SeekFrom::End(0))?;
        f.sync_all()?;
        self.bytes_no_sync = self.bytes;
        self.ultimo_sync = Instant::now();
        Ok(())
    }

    /// Fecha o arquivo com o cabeçalho final e devolve a duração em ms.
    pub fn finish(mut self) -> io::Result<Ms> {
        self.sync()?;
        self.finalizado = true;
        Ok(self.duration_ms())
    }
}

impl Drop for WavRecorder {
    fn drop(&mut self) {
        if !self.finalizado {
            let _ = self.sync();
        }
    }
}

/// Acerta o cabeçalho de um WAV escrito por [`WavRecorder`] que não foi finalizado
/// (queda do processo): passa a valer todo quadro completo presente no disco.
/// Devolve a duração em ms. Recusa arquivos que não tenham o cabeçalho canônico.
pub fn recover_wav(path: &Path) -> io::Result<Ms> {
    let mut f = std::fs::OpenOptions::new()
        .read(true)
        .write(true)
        .open(path)?;
    let mut h = [0u8; 44];
    f.read_exact(&mut h)?;
    let canonico = &h[0..4] == b"RIFF"
        && &h[8..16] == b"WAVEfmt "
        && u32::from_le_bytes(h[16..20].try_into().unwrap()) == 16
        && &h[36..40] == b"data";
    if !canonico {
        return Err(io::Error::new(
            io::ErrorKind::InvalidData,
            "o arquivo não tem o cabeçalho WAV gravado pelo Simulador de Dublagem",
        ));
    }
    let taxa = u32::from_le_bytes(h[24..28].try_into().unwrap()) as u64;
    let bloco = u16::from_le_bytes(h[32..34].try_into().unwrap()) as u64;
    if taxa == 0 || bloco == 0 {
        return Err(io::Error::new(
            io::ErrorKind::InvalidData,
            "cabeçalho WAV sem taxa ou sem tamanho de quadro",
        ));
    }
    let tamanho = f.metadata()?.len();
    let dados = (tamanho.saturating_sub(TAMANHO_CABECALHO) / bloco * bloco)
        .min((u32::MAX as u64 - TAMANHO_CABECALHO) / bloco * bloco);
    f.set_len(TAMANHO_CABECALHO + dados)?;
    f.seek(SeekFrom::Start(4))?;
    f.write_all(&(36 + dados as u32).to_le_bytes())?;
    f.seek(SeekFrom::Start(40))?;
    f.write_all(&(dados as u32).to_le_bytes())?;
    f.sync_all()?;
    Ok(dados / bloco * 1000 / taxa)
}

#[cfg(test)]
mod testes {
    use super::*;

    #[test]
    fn rf_prj_04_wav_24_bits_ida_e_volta() {
        let dir = tempfile::tempdir().unwrap();
        let p = dir.path().join("a.wav");
        let x = vec![0.25, -0.5, 0.0, 1.0, -1.0, 0.125];
        write_wav(&p, 48_000, 2, &x).unwrap();
        let a = read_wav(&p).unwrap();
        assert_eq!((a.sample_rate, a.channels, a.frames()), (48_000, 2, 3));
        for (u, v) in a.samples.iter().zip(&x) {
            assert!((u - v).abs() < 1e-6, "{u} vs {v}");
        }
    }

    #[test]
    fn rf_prj_04_le_pcm16_e_float32() {
        let dir = tempfile::tempdir().unwrap();
        for (bits, fmt) in [
            (16, hound::SampleFormat::Int),
            (32, hound::SampleFormat::Int),
            (32, hound::SampleFormat::Float),
        ] {
            let p = dir.path().join(format!("{bits}-{fmt:?}.wav"));
            let spec = hound::WavSpec {
                channels: 1,
                sample_rate: 44_100,
                bits_per_sample: bits,
                sample_format: fmt,
            };
            let mut w = hound::WavWriter::create(&p, spec).unwrap();
            match fmt {
                hound::SampleFormat::Float => w.write_sample(0.5f32).unwrap(),
                _ => w.write_sample(1i32 << (bits - 2)).unwrap(),
            }
            w.finalize().unwrap();
            let a = read_wav(&p).unwrap();
            assert_eq!((a.sample_rate, a.channels), (44_100, 1));
            assert!((a.samples[0] - 0.5).abs() < 1e-6, "{bits} {fmt:?}");
        }
    }

    #[test]
    fn rf_dub_08_wav_recorder_valido_sem_finish_apos_queda_simulada() {
        let dir = tempfile::tempdir().unwrap();
        let p = dir.path().join("take.wav");
        let mut r = WavRecorder::create(&p, 48_000, 1).unwrap();
        // 2,5 s de áudio em blocos de 10 ms; sincroniza a cada 1 s de áudio
        let bloco: Vec<f32> = (0..480).map(|i| (i as f32 / 480.0) - 0.5).collect();
        for _ in 0..250 {
            r.write(&bloco).unwrap();
        }
        // "queda": o processo morre sem finish e sem Drop
        std::mem::forget(r);
        let a = read_wav(&p).expect("arquivo válido mesmo sem finish");
        let s = a.frames() as f64 / 48_000.0;
        assert!((2.0..=2.5).contains(&s), "duração lida {s}");
        assert!((a.samples[100] - bloco[100]).abs() < 1e-6);
        // recuperação acerta o cabeçalho com tudo que chegou ao disco
        let ms = recover_wav(&p).unwrap();
        assert!((2000..=2500).contains(&ms), "{ms}");
        let b = read_wav(&p).unwrap();
        assert!(b.frames() >= a.frames());
    }

    #[test]
    fn rf_dub_08_wav_recorder_finish_devolve_duracao_e_cabecalho_final() {
        let dir = tempfile::tempdir().unwrap();
        let p = dir.path().join("take.wav");
        let mut r = WavRecorder::create(&p, 48_000, 1).unwrap();
        r.write(&vec![0.1; 24_000]).unwrap();
        r.write(&vec![0.1; 12_000]).unwrap();
        assert_eq!(r.finish().unwrap(), 750);
        let b = std::fs::read(&p).unwrap();
        assert_eq!(b.len(), 44 + 36_000 * 3);
        assert_eq!(read_wav(&p).unwrap().frames(), 36_000);
    }

    #[test]
    fn rf_dub_08_wav_recorder_sincroniza_pelo_relogio_mesmo_com_pouco_audio() {
        let dir = tempfile::tempdir().unwrap();
        let p = dir.path().join("take.wav");
        let mut r = WavRecorder::create(&p, 48_000, 1)
            .unwrap()
            .with_sync_interval(Duration::from_millis(20));
        r.write(&[0.2; 48]).unwrap();
        std::thread::sleep(Duration::from_millis(30));
        r.write(&[0.2; 48]).unwrap();
        std::mem::forget(r);
        assert_eq!(read_wav(&p).unwrap().frames(), 96);
    }

    #[test]
    fn recover_wav_recusa_arquivo_estranho() {
        let dir = tempfile::tempdir().unwrap();
        let p = dir.path().join("x.wav");
        std::fs::write(&p, vec![0u8; 100]).unwrap();
        assert!(recover_wav(&p).is_err());
    }
}
