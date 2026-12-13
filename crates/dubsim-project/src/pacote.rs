//! Pacote de cena `.dub` (RF-PRJ-09, RF-PRJ-10): um arquivo único com tudo o que o app
//! precisa para jogar a cena, para levar a cena a outro computador.
//!
//! Formato (versão 1): arquivo ZIP com
//! - `dub.json`: manifesto ([`Manifesto`]), sempre a primeira entrada;
//! - `projeto.json`: o [`Project`] no formato de [`crate::persist`];
//! - os arquivos referenciados pelo projeto (vídeo e áudios), nos mesmos caminhos
//!   relativos da pasta do projeto.
//!
//! Mídia vai sem compressão (MP4 e WAV pouco ganham e ficam mais rápidos de ler); os
//! JSON vão comprimidos. Gravações só entram com `incluir_gravacoes` (padrão: não).

use std::collections::BTreeSet;
use std::fs;
use std::io::{self, Read, Write};
use std::path::{Component, Path, PathBuf};

use serde::{Deserialize, Serialize};
use zip::write::SimpleFileOptions;
use zip::{CompressionMethod, ZipArchive, ZipWriter};

use crate::model::Project;
use crate::persist::{self, PROJECT_FILE};

/// Extensão do pacote.
pub const EXTENSAO_PACOTE: &str = "dub";
/// Nome do manifesto dentro do pacote.
pub const MANIFESTO: &str = "dub.json";
/// Versão do formato do pacote.
pub const VERSAO_PACOTE: u32 = 1;

/// Manifesto do pacote (`dub.json`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Manifesto {
    /// Sempre `"dub"`.
    pub formato: String,
    pub versao: u32,
    pub nome: String,
    pub projeto_id: String,
    pub inclui_gravacoes: bool,
    pub personagens: usize,
    pub falas: usize,
    pub duracao_ms: u64,
    /// Pacote "só gravações" (estreia na rede): leva o projeto e os arquivos das
    /// gravações, sem o vídeo e as mídias da cena, que quem recebe já tem.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub so_gravacoes: bool,
}

#[derive(Debug, thiserror::Error)]
pub enum PacoteError {
    #[error("Não foi possível ler ou gravar «{}»: {source}", caminho.display())]
    Io {
        caminho: PathBuf,
        #[source]
        source: io::Error,
    },
    #[error("O arquivo «{}» não é um pacote .dub válido: {detalhe}", caminho.display())]
    Invalido { caminho: PathBuf, detalhe: String },
    #[error("O pacote foi feito numa versão mais nova do DUBSIM (formato {encontrada}; esta versão lê até {suportada}). Atualize o app.")]
    VersaoFutura { encontrada: u32, suportada: u32 },
    #[error("O pacote não contém o arquivo «{0}» usado pela cena.")]
    ArquivoFaltando(String),
    #[error("O projeto dentro do pacote não pôde ser aberto: {0}")]
    Projeto(#[from] persist::PersistError),
}

fn io_err(caminho: &Path) -> impl FnOnce(io::Error) -> PacoteError + '_ {
    move |source| PacoteError::Io {
        caminho: caminho.to_path_buf(),
        source,
    }
}

fn invalido(caminho: &Path, detalhe: impl std::fmt::Display) -> PacoteError {
    PacoteError::Invalido {
        caminho: caminho.to_path_buf(),
        detalhe: detalhe.to_string(),
    }
}

/// Caminho relativo seguro (sem `..`, raiz ou letra de unidade), com `/`.
fn relativo_seguro(rel: &str) -> Option<String> {
    let p = Path::new(rel);
    let mut partes = Vec::new();
    for c in p.components() {
        match c {
            Component::Normal(s) => partes.push(s.to_str()?.to_string()),
            Component::CurDir => {}
            _ => return None,
        }
    }
    (!partes.is_empty()).then(|| partes.join("/"))
}

/// Projeto como vai no pacote: sem gravações, a menos que pedidas.
pub fn projeto_para_pacote(p: &Project, incluir_gravacoes: bool) -> Project {
    let mut q = p.clone();
    if !incluir_gravacoes {
        let fontes_de_takes: BTreeSet<_> = q.takes.iter().map(|t| t.source.clone()).collect();
        let usadas_em_camadas: BTreeSet<_> = q
            .layers
            .iter()
            .flat_map(|l| l.clips.iter().map(|c| c.source.clone()))
            .collect();
        q.sources
            .retain(|s| !fontes_de_takes.contains(&s.id) || usadas_em_camadas.contains(&s.id));
        q.takes.clear();
        q.active_takes.clear();
    }
    q
}

/// Arquivos (relativos à pasta do projeto) que o pacote precisa levar.
pub fn arquivos_do_projeto(p: &Project) -> Vec<String> {
    let mut v: BTreeSet<String> = p.sources.iter().map(|s| s.file.clone()).collect();
    if let Some(video) = &p.video {
        v.insert(video.file.clone());
    }
    v.into_iter().collect()
}

/// Capas aceitas na pasta da cena (RF-PRJ-14); vão no pacote se existirem.
const CAPAS: [&str; 5] = ["capa.png", "capa.jpg", "capa.jpeg", "capa.webp", "capa.gif"];

/// RF-PRJ-09: grava o pacote `.dub` do projeto da pasta `dir` em `destino`
/// (arquivo temporário + rename).
pub fn exportar_pacote(
    dir: &Path,
    projeto: &Project,
    destino: &Path,
    incluir_gravacoes: bool,
) -> Result<Manifesto, PacoteError> {
    let p = projeto_para_pacote(projeto, incluir_gravacoes);
    let arquivos = arquivos_do_projeto(&p);
    for a in &arquivos {
        let seguro = relativo_seguro(a).ok_or_else(|| PacoteError::ArquivoFaltando(a.clone()))?;
        if !dir.join(&seguro).is_file() {
            return Err(PacoteError::ArquivoFaltando(a.clone()));
        }
    }
    let manifesto = Manifesto {
        formato: EXTENSAO_PACOTE.into(),
        versao: VERSAO_PACOTE,
        nome: p.name.clone(),
        projeto_id: p.id.to_string(),
        inclui_gravacoes: incluir_gravacoes,
        personagens: p.characters.len(),
        falas: p.lines.len(),
        duracao_ms: p.duration_ms,
        so_gravacoes: false,
    };
    let temp = destino.with_extension("dub.parcial");
    let resultado = (|| -> Result<(), PacoteError> {
        let arquivo = fs::File::create(&temp).map_err(io_err(&temp))?;
        let mut zip = ZipWriter::new(io::BufWriter::new(arquivo));
        let json = SimpleFileOptions::default()
            .compression_method(CompressionMethod::Deflated)
            .large_file(false);
        let midia = SimpleFileOptions::default()
            .compression_method(CompressionMethod::Stored)
            .large_file(true);
        let z = |e: zip::result::ZipError| invalido(&temp, e);
        zip.start_file(MANIFESTO, json).map_err(z)?;
        zip.write_all(&serde_json::to_vec_pretty(&manifesto).expect("manifesto serializável"))
            .map_err(io_err(&temp))?;
        zip.start_file(PROJECT_FILE, json).map_err(z)?;
        zip.write_all(&serde_json::to_vec_pretty(&p).expect("projeto serializável"))
            .map_err(io_err(&temp))?;
        for a in &arquivos {
            let seguro = relativo_seguro(a).expect("verificado acima");
            let origem = dir.join(&seguro);
            zip.start_file(seguro.as_str(), midia).map_err(z)?;
            let mut f = fs::File::open(&origem).map_err(io_err(&origem))?;
            io::copy(&mut f, &mut zip).map_err(io_err(&origem))?;
        }
        // a capa escolhida (opcional) vai junto
        if let Some(capa) = CAPAS.iter().find(|c| dir.join(c).is_file()) {
            let origem = dir.join(capa);
            zip.start_file(*capa, midia).map_err(z)?;
            let mut f = fs::File::open(&origem).map_err(io_err(&origem))?;
            io::copy(&mut f, &mut zip).map_err(io_err(&origem))?;
        }
        let escritor = zip.finish().map_err(z)?;
        let arquivo = escritor.into_inner().map_err(|e| PacoteError::Io {
            caminho: temp.clone(),
            source: e.into_error(),
        })?;
        arquivo.sync_all().map_err(io_err(&temp))?;
        Ok(())
    })();
    if let Err(e) = resultado {
        let _ = fs::remove_file(&temp);
        return Err(e);
    }
    fs::rename(&temp, destino).map_err(io_err(destino))?;
    Ok(manifesto)
}

/// Lê só o manifesto do pacote (para mostrar antes de importar).
pub fn ler_manifesto(pacote: &Path) -> Result<Manifesto, PacoteError> {
    let f = fs::File::open(pacote).map_err(io_err(pacote))?;
    let mut zip = ZipArchive::new(f).map_err(|e| invalido(pacote, e))?;
    let mut entrada = zip
        .by_name(MANIFESTO)
        .map_err(|_| invalido(pacote, "falta o manifesto dub.json"))?;
    let mut texto = String::new();
    entrada.read_to_string(&mut texto).map_err(io_err(pacote))?;
    let m: Manifesto = serde_json::from_str(&texto)
        .map_err(|e| invalido(pacote, format!("manifesto ilegível: {e}")))?;
    if m.formato != EXTENSAO_PACOTE {
        return Err(invalido(pacote, "o manifesto não é de um pacote .dub"));
    }
    if m.versao > VERSAO_PACOTE {
        return Err(PacoteError::VersaoFutura {
            encontrada: m.versao,
            suportada: VERSAO_PACOTE,
        });
    }
    Ok(m)
}

/// RF-PRJ-10: extrai o pacote para a pasta nova `destino` (que não pode existir) e
/// devolve o projeto já carregado e conferido. Só são extraídos o projeto e os arquivos
/// que ele usa; caminhos perigosos são recusados. Em erro, nada fica em `destino`.
pub fn importar_pacote(pacote: &Path, destino: &Path) -> Result<Project, PacoteError> {
    ler_manifesto(pacote)?;
    if destino.exists() {
        return Err(PacoteError::Io {
            caminho: destino.to_path_buf(),
            source: io::Error::new(io::ErrorKind::AlreadyExists, "a pasta já existe"),
        });
    }
    let resultado = (|| -> Result<Project, PacoteError> {
        let f = fs::File::open(pacote).map_err(io_err(pacote))?;
        let mut zip = ZipArchive::new(f).map_err(|e| invalido(pacote, e))?;
        let projeto: Project = {
            let mut e = zip
                .by_name(PROJECT_FILE)
                .map_err(|_| invalido(pacote, "falta projeto.json"))?;
            let mut b = Vec::new();
            e.read_to_end(&mut b).map_err(io_err(pacote))?;
            fs::create_dir_all(destino).map_err(io_err(destino))?;
            fs::write(destino.join(PROJECT_FILE), &b).map_err(io_err(destino))?;
            // passa pela leitura normal: confere a versão do formato do projeto
            persist::load(destino)?
        };
        for rel in arquivos_do_projeto(&projeto) {
            let seguro = relativo_seguro(&rel)
                .ok_or_else(|| invalido(pacote, format!("caminho inválido: {rel}")))?;
            let mut e = zip
                .by_name(&seguro)
                .map_err(|_| PacoteError::ArquivoFaltando(rel.clone()))?;
            let alvo = destino.join(&seguro);
            if let Some(pai) = alvo.parent() {
                fs::create_dir_all(pai).map_err(io_err(pai))?;
            }
            let mut saida = fs::File::create(&alvo).map_err(io_err(&alvo))?;
            io::copy(&mut e, &mut saida).map_err(io_err(&alvo))?;
            saida.sync_all().map_err(io_err(&alvo))?;
        }
        // capa (opcional): pacotes antigos não têm
        for capa in CAPAS {
            if let Ok(mut e) = zip.by_name(capa) {
                let alvo = destino.join(capa);
                let mut saida = fs::File::create(&alvo).map_err(io_err(&alvo))?;
                io::copy(&mut e, &mut saida).map_err(io_err(&alvo))?;
                break;
            }
        }
        Ok(projeto)
    })();
    if resultado.is_err() {
        let _ = fs::remove_dir_all(destino);
    }
    resultado
}

/// Arquivos das gravações (takes) do projeto.
pub fn arquivos_das_gravacoes(p: &Project) -> Vec<String> {
    let fontes: BTreeSet<_> = p.takes.iter().map(|t| t.source.clone()).collect();
    p.sources
        .iter()
        .filter(|s| fontes.contains(&s.id))
        .map(|s| s.file.clone())
        .collect::<BTreeSet<_>>()
        .into_iter()
        .collect()
}

/// Pacote "só gravações" da dublagem final (estreia na rede): o projeto completo, com as
/// gravações de todos, e só os arquivos das gravações. Quem recebe já tem a cena (vídeo e
/// mídias) e monta a dublagem por cima da própria cópia com [`aplicar_gravacoes`]. Fica
/// do tamanho das vozes, não do vídeo.
pub fn exportar_gravacoes(
    dir: &Path,
    projeto: &Project,
    destino: &Path,
) -> Result<Manifesto, PacoteError> {
    let arquivos = arquivos_das_gravacoes(projeto);
    for a in &arquivos {
        let seguro = relativo_seguro(a).ok_or_else(|| PacoteError::ArquivoFaltando(a.clone()))?;
        if !dir.join(&seguro).is_file() {
            return Err(PacoteError::ArquivoFaltando(a.clone()));
        }
    }
    let manifesto = Manifesto {
        formato: EXTENSAO_PACOTE.into(),
        versao: VERSAO_PACOTE,
        nome: projeto.name.clone(),
        projeto_id: projeto.id.to_string(),
        inclui_gravacoes: true,
        personagens: projeto.characters.len(),
        falas: projeto.lines.len(),
        duracao_ms: projeto.duration_ms,
        so_gravacoes: true,
    };
    let temp = destino.with_extension("dub.parcial");
    let resultado = (|| -> Result<(), PacoteError> {
        let arquivo = fs::File::create(&temp).map_err(io_err(&temp))?;
        let mut zip = ZipWriter::new(io::BufWriter::new(arquivo));
        let json = SimpleFileOptions::default().compression_method(CompressionMethod::Deflated);
        let midia = SimpleFileOptions::default()
            .compression_method(CompressionMethod::Deflated)
            .large_file(true);
        let z = |e: zip::result::ZipError| invalido(&temp, e);
        zip.start_file(MANIFESTO, json).map_err(z)?;
        zip.write_all(&serde_json::to_vec_pretty(&manifesto).expect("manifesto serializável"))
            .map_err(io_err(&temp))?;
        zip.start_file(PROJECT_FILE, json).map_err(z)?;
        zip.write_all(&serde_json::to_vec_pretty(projeto).expect("projeto serializável"))
            .map_err(io_err(&temp))?;
        for a in &arquivos {
            let seguro = relativo_seguro(a).expect("verificado acima");
            let origem = dir.join(&seguro);
            zip.start_file(seguro.as_str(), midia).map_err(z)?;
            let mut f = fs::File::open(&origem).map_err(io_err(&origem))?;
            io::copy(&mut f, &mut zip).map_err(io_err(&origem))?;
        }
        let escritor = zip.finish().map_err(z)?;
        let arquivo = escritor.into_inner().map_err(|e| PacoteError::Io {
            caminho: temp.clone(),
            source: e.into_error(),
        })?;
        arquivo.sync_all().map_err(io_err(&temp))?;
        Ok(())
    })();
    if let Err(e) = resultado {
        let _ = fs::remove_file(&temp);
        return Err(e);
    }
    fs::rename(&temp, destino).map_err(io_err(destino))?;
    Ok(manifesto)
}

/// Copia `origem` para `destino` (que não pode existir), arquivo por arquivo. Tenta um
/// link físico antes de copiar: o vídeo da cena não precisa ocupar o disco duas vezes.
fn copiar_pasta(origem: &Path, destino: &Path) -> Result<(), PacoteError> {
    fs::create_dir_all(destino).map_err(io_err(destino))?;
    for e in fs::read_dir(origem).map_err(io_err(origem))? {
        let e = e.map_err(io_err(origem))?;
        let de = e.path();
        let para = destino.join(e.file_name());
        let tipo = e.file_type().map_err(io_err(&de))?;
        if tipo.is_dir() {
            copiar_pasta(&de, &para)?;
        } else if tipo.is_file() && fs::hard_link(&de, &para).is_err() {
            fs::copy(&de, &para).map_err(io_err(&de))?;
        }
    }
    Ok(())
}

/// Monta em `destino` (que não pode existir) a dublagem final recebida em um pacote "só
/// gravações" ([`exportar_gravacoes`]), por cima da cena que já está em `base`.
///
/// # Erros
/// Pacote que não é "só gravações", de outra cena, ou sem algum arquivo das gravações.
pub fn aplicar_gravacoes(
    pacote: &Path,
    base: &Path,
    destino: &Path,
) -> Result<Project, PacoteError> {
    let manifesto = ler_manifesto(pacote)?;
    if !manifesto.so_gravacoes {
        return Err(invalido(pacote, "não é um pacote só com as gravações"));
    }
    let da_base = persist::load(base)?;
    if da_base.id.to_string() != manifesto.projeto_id {
        return Err(invalido(
            pacote,
            "as gravações são de outra cena (baixe a cena da sala de novo)",
        ));
    }
    if destino.exists() {
        return Err(PacoteError::Io {
            caminho: destino.to_path_buf(),
            source: io::Error::new(io::ErrorKind::AlreadyExists, "a pasta já existe"),
        });
    }
    let resultado = (|| -> Result<Project, PacoteError> {
        copiar_pasta(base, destino)?;
        let f = fs::File::open(pacote).map_err(io_err(pacote))?;
        let mut zip = ZipArchive::new(f).map_err(|e| invalido(pacote, e))?;
        let mut b = Vec::new();
        zip.by_name(PROJECT_FILE)
            .map_err(|_| invalido(pacote, "falta projeto.json"))?
            .read_to_end(&mut b)
            .map_err(io_err(pacote))?;
        let projeto: Project = serde_json::from_slice(&b)
            .map_err(|e| invalido(pacote, format!("projeto ilegível: {e}")))?;
        for rel in arquivos_das_gravacoes(&projeto) {
            let seguro = relativo_seguro(&rel)
                .ok_or_else(|| invalido(pacote, format!("caminho inválido: {rel}")))?;
            let mut e = zip
                .by_name(&seguro)
                .map_err(|_| PacoteError::ArquivoFaltando(rel.clone()))?;
            let alvo = destino.join(&seguro);
            if let Some(pai) = alvo.parent() {
                fs::create_dir_all(pai).map_err(io_err(pai))?;
            }
            // pode ser um link físico para a cena da biblioteca: troca, não sobrescreve
            let _ = fs::remove_file(&alvo);
            let mut saida = fs::File::create(&alvo).map_err(io_err(&alvo))?;
            io::copy(&mut e, &mut saida).map_err(io_err(&alvo))?;
            saida.sync_all().map_err(io_err(&alvo))?;
        }
        let alvo = destino.join(PROJECT_FILE);
        let _ = fs::remove_file(&alvo);
        fs::write(&alvo, &b).map_err(io_err(&alvo))?;
        let _ = fs::remove_file(destino.join(persist::AUTOSAVE_FILE));
        let projeto = persist::load(destino)?;
        for rel in arquivos_do_projeto(&projeto) {
            if !relativo_seguro(&rel).is_some_and(|r| destino.join(r).is_file()) {
                return Err(PacoteError::ArquivoFaltando(rel));
            }
        }
        Ok(projeto)
    })();
    if resultado.is_err() {
        let _ = fs::remove_dir_all(destino);
    }
    resultado
}

#[cfg(test)]
mod tests {
    use super::relativo_seguro;

    #[test]
    fn rf_prj_10_recusa_caminhos_perigosos() {
        assert_eq!(
            relativo_seguro("midia/video.mp4").as_deref(),
            Some("midia/video.mp4")
        );
        assert_eq!(
            relativo_seguro("./midia/a.wav").as_deref(),
            Some("midia/a.wav")
        );
        assert!(relativo_seguro("../fora.wav").is_none());
        assert!(relativo_seguro("/etc/passwd").is_none());
        assert!(relativo_seguro("").is_none());
    }
}
