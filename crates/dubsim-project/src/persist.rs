//! Persistência do projeto (RF-PRJ-01 a 05): `projeto.json` na pasta do projeto e
//! salvamento automático em `projeto.autosave.json`.
//!
//! Toda escrita vai para um arquivo temporário na mesma pasta, é sincronizada no disco
//! (`sync_all`) e só então renomeada por cima do arquivo final. Uma gravação
//! interrompida deixa, no máximo, o temporário para trás: o arquivo final continua
//! no último estado completo (RF-PRJ-03).

use std::fs::{self, File};
use std::io::{self, Write};
use std::path::{Path, PathBuf};

use thiserror::Error;

use crate::model::{Project, FORMAT_VERSION};

/// Nome do arquivo do projeto na pasta do projeto.
pub const PROJECT_FILE: &str = "projeto.json";
/// Nome do arquivo de salvamento automático na pasta do projeto.
pub const AUTOSAVE_FILE: &str = "projeto.autosave.json";

/// Falha ao salvar ou abrir. `Display` é a mensagem em português pronta para a
/// interface.
#[derive(Debug, Error)]
pub enum PersistError {
    #[error("Não foi encontrado o arquivo de projeto «{}».", path.display())]
    NotFound { path: PathBuf },
    #[error("Não foi possível acessar «{}»: {source}", path.display())]
    Io {
        path: PathBuf,
        #[source]
        source: io::Error,
    },
    #[error(
        "O arquivo «{}» está corrompido ou não é um projeto do Simulador de Dublagem ({detail}).",
        path.display()
    )]
    Corrupt { path: PathBuf, detail: String },
    #[error(
        "Este projeto foi salvo por uma versão mais nova do Simulador de Dublagem (formato {found}; esta versão abre até o formato {supported}). Atualize o aplicativo para abri-lo. O arquivo não foi alterado."
    )]
    FutureVersion { found: u64, supported: u32 },
    #[error("O arquivo «{}» usa um formato de projeto desconhecido ({found}).", path.display())]
    UnknownVersion { path: PathBuf, found: u64 },
    #[error("Não foi possível preparar o projeto para salvar: {0}")]
    Serialize(String),
}

fn io_err(path: &Path) -> impl FnOnce(io::Error) -> PersistError + '_ {
    move |source| PersistError::Io {
        path: path.to_path_buf(),
        source,
    }
}

/// Salva o projeto em `<dir>/projeto.json` (temporário + sync + rename). Cria a
/// pasta se ela não existir.
pub fn save(dir: &Path, p: &Project) -> Result<(), PersistError> {
    write_atomic(dir, PROJECT_FILE, p)
}

/// Salvamento automático em `<dir>/projeto.autosave.json` (RF-PRJ-02). Não mexe em
/// `projeto.json`.
pub fn save_autosave(dir: &Path, p: &Project) -> Result<(), PersistError> {
    write_atomic(dir, AUTOSAVE_FILE, p)
}

/// Abre `<dir>/projeto.json`. Recusa formato mais novo que [`FORMAT_VERSION`] sem
/// alterar o arquivo (RF-PRJ-05).
pub fn load(dir: &Path) -> Result<Project, PersistError> {
    read_project(&dir.join(PROJECT_FILE))
}

/// Projeto do salvamento automático, se ele for mais novo que `projeto.json` (ou se
/// `projeto.json` não existir), puder ser lido por esta versão e for diferente do
/// projeto salvo (RF-PRJ-03). Autosave ausente, corrompido ou de formato não suportado
/// dá `Ok(None)`.
pub fn recover(dir: &Path) -> Result<Option<Project>, PersistError> {
    let auto_path = dir.join(AUTOSAVE_FILE);
    let auto_meta = match fs::metadata(&auto_path) {
        Ok(m) => m,
        Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(None),
        Err(e) => return Err(io_err(&auto_path)(e)),
    };
    let main_path = dir.join(PROJECT_FILE);
    let main_meta = match fs::metadata(&main_path) {
        Ok(m) => Some(m),
        Err(e) if e.kind() == io::ErrorKind::NotFound => None,
        Err(e) => return Err(io_err(&main_path)(e)),
    };
    if let Some(main_meta) = &main_meta {
        let auto_time = auto_meta.modified().map_err(io_err(&auto_path))?;
        let main_time = main_meta.modified().map_err(io_err(&main_path))?;
        if auto_time <= main_time {
            return Ok(None);
        }
    }
    let recovered = match read_project(&auto_path) {
        Ok(p) => p,
        Err(
            PersistError::Corrupt { .. }
            | PersistError::FutureVersion { .. }
            | PersistError::UnknownVersion { .. },
        ) => return Ok(None),
        Err(e) => return Err(e),
    };
    if main_meta.is_some() {
        if let Ok(saved) = read_project(&main_path) {
            if saved == recovered {
                return Ok(None);
            }
        }
    }
    Ok(Some(recovered))
}

fn read_project(path: &Path) -> Result<Project, PersistError> {
    let bytes = match fs::read(path) {
        Ok(b) => b,
        Err(e) if e.kind() == io::ErrorKind::NotFound => {
            return Err(PersistError::NotFound {
                path: path.to_path_buf(),
            })
        }
        Err(e) => return Err(io_err(path)(e)),
    };
    let corrupt = |detail: String| PersistError::Corrupt {
        path: path.to_path_buf(),
        detail,
    };
    let value: serde_json::Value =
        serde_json::from_slice(&bytes).map_err(|e| corrupt(format!("JSON inválido: {e}")))?;
    let version = value
        .get("format_version")
        .and_then(serde_json::Value::as_u64)
        .ok_or_else(|| corrupt("sem o campo format_version".to_string()))?;
    if version > u64::from(FORMAT_VERSION) {
        return Err(PersistError::FutureVersion {
            found: version,
            supported: FORMAT_VERSION,
        });
    }
    let value = migrate(value, version).ok_or(PersistError::UnknownVersion {
        path: path.to_path_buf(),
        found: version,
    })?;
    serde_json::from_value(value).map_err(|e| corrupt(format!("conteúdo inválido: {e}")))
}

/// Migra o JSON de um formato anterior para [`FORMAT_VERSION`] (RF-PRJ-05). Hoje só
/// existe o formato 1; `None` para versões que nunca existiram (por exemplo 0).
fn migrate(value: serde_json::Value, version: u64) -> Option<serde_json::Value> {
    match version {
        1 => Some(value),
        _ => None,
    }
}

fn write_atomic(dir: &Path, name: &str, p: &Project) -> Result<(), PersistError> {
    fs::create_dir_all(dir).map_err(io_err(dir))?;
    let json = serde_json::to_vec_pretty(p).map_err(|e| PersistError::Serialize(e.to_string()))?;
    let final_path = dir.join(name);
    let tmp_path = dir.join(format!("{name}.tmp"));
    let result = (|| -> Result<(), PersistError> {
        let mut f = File::create(&tmp_path).map_err(io_err(&tmp_path))?;
        f.write_all(&json).map_err(io_err(&tmp_path))?;
        f.sync_all().map_err(io_err(&tmp_path))?;
        drop(f);
        fs::rename(&tmp_path, &final_path).map_err(io_err(&final_path))?;
        Ok(())
    })();
    if result.is_err() {
        let _ = fs::remove_file(&tmp_path);
    }
    result?;
    sync_dir(dir);
    Ok(())
}

/// Sincroniza a entrada da pasta (garante o rename no disco no Linux). No Windows
/// não é possível abrir pasta assim; o rename já é durável o bastante para o MVP
/// **[A verificar]** no Windows.
fn sync_dir(dir: &Path) {
    #[cfg(unix)]
    if let Ok(d) = File::open(dir) {
        let _ = d.sync_all();
    }
    #[cfg(not(unix))]
    let _ = dir;
}
