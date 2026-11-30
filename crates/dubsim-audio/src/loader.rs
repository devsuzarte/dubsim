//! Carregamento das fontes de áudio do projeto (contratos-mvp §3.3).
//!
//! [`FolderLoader`] lê `<pasta>/<MediaSource.file>` e guarda o resultado em cache
//! (`Arc<Audio>`, compartilhado entre renders). Decisão sobre a taxa: toda fonte é
//! entregue a **48 kHz** ([`TAXA_PROJETO`]); um WAV em outra taxa é reamostrado na carga
//! com interpolação linear ([`crate::reamostragem`]). Os canais são mantidos (mono ou
//! estéreo; o render usa os dois primeiros se houver mais).

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

use dubsim_project::{MediaSource, Project, SourceId};

use crate::reamostragem::reamostrar;
use crate::wav::read_wav;
use crate::{Audio, AudioError, TAXA_PROJETO};

/// Fonte de áudio por id (CONTRATO §3.3).
pub trait SourceLoader: Send + Sync {
    fn load(&self, id: &SourceId) -> Result<Arc<Audio>, AudioError>;
}

/// Carrega os arquivos de uma pasta de projeto, com cache.
pub struct FolderLoader {
    dir: PathBuf,
    sources: Mutex<HashMap<SourceId, MediaSource>>,
    cache: Mutex<HashMap<SourceId, Arc<Audio>>>,
}

impl FolderLoader {
    pub fn new(dir: impl Into<PathBuf>, sources: impl IntoIterator<Item = MediaSource>) -> Self {
        Self {
            dir: dir.into(),
            sources: Mutex::new(sources.into_iter().map(|s| (s.id.clone(), s)).collect()),
            cache: Mutex::new(HashMap::new()),
        }
    }

    /// Todas as fontes do projeto (`Project.sources`).
    pub fn from_project(dir: impl Into<PathBuf>, project: &Project) -> Self {
        Self::new(dir, project.sources.iter().cloned())
    }

    pub fn dir(&self) -> &Path {
        &self.dir
    }

    /// Acrescenta ou substitui uma fonte (por exemplo, um take recém-gravado).
    pub fn add_source(&self, source: MediaSource) {
        let id = source.id.clone();
        self.sources.lock().unwrap().insert(id.clone(), source);
        self.cache.lock().unwrap().remove(&id);
    }

    /// Esquece o cache de uma fonte (o arquivo será relido na próxima carga).
    pub fn invalidate(&self, id: &SourceId) {
        self.cache.lock().unwrap().remove(id);
    }

    /// Esvazia o cache inteiro.
    pub fn clear_cache(&self) {
        self.cache.lock().unwrap().clear();
    }
}

impl SourceLoader for FolderLoader {
    fn load(&self, id: &SourceId) -> Result<Arc<Audio>, AudioError> {
        if let Some(a) = self.cache.lock().unwrap().get(id) {
            return Ok(a.clone());
        }
        let file = self
            .sources
            .lock()
            .unwrap()
            .get(id)
            .map(|s| s.file.clone())
            .ok_or_else(|| AudioError::FonteDesconhecida(id.clone()))?;
        // a leitura acontece fora das travas
        let mut audio = read_wav(&self.dir.join(&file))?;
        if audio.sample_rate != TAXA_PROJETO {
            audio = reamostrar(&audio, TAXA_PROJETO);
        }
        let audio = Arc::new(audio);
        self.cache.lock().unwrap().insert(id.clone(), audio.clone());
        Ok(audio)
    }
}

#[cfg(test)]
mod testes {
    use super::*;
    use crate::wav::write_wav;

    fn fonte(id: &str, file: &str) -> MediaSource {
        MediaSource {
            id: SourceId::new(id),
            file: file.into(),
            duration_ms: 1000,
            sample_rate: 44_100,
            channels: 1,
        }
    }

    #[test]
    fn rf_prj_04_folder_loader_reamostra_para_48k_e_usa_cache() {
        let dir = tempfile::tempdir().unwrap();
        write_wav(&dir.path().join("a.wav"), 44_100, 1, &vec![0.1; 44_100]).unwrap();
        let l = FolderLoader::new(dir.path(), [fonte("a", "a.wav")]);
        let a = l.load(&SourceId::new("a")).unwrap();
        assert_eq!((a.sample_rate, a.frames()), (48_000, 48_000));
        let b = l.load(&SourceId::new("a")).unwrap();
        assert!(Arc::ptr_eq(&a, &b));
        l.invalidate(&SourceId::new("a"));
        let c = l.load(&SourceId::new("a")).unwrap();
        assert!(!Arc::ptr_eq(&a, &c));
    }

    #[test]
    fn folder_loader_erro_claro_para_fonte_desconhecida_e_arquivo_faltando() {
        let dir = tempfile::tempdir().unwrap();
        let l = FolderLoader::new(dir.path(), [fonte("a", "nao-existe.wav")]);
        let e = l.load(&SourceId::new("x")).unwrap_err().to_string();
        assert!(e.contains("não está no projeto"), "{e}");
        let e = l.load(&SourceId::new("a")).unwrap_err().to_string();
        assert!(e.contains("nao-existe.wav"), "{e}");
    }
}
