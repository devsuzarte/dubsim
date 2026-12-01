//! Perfis locais, experiência, níveis, medalhas e histórico (RF-SCO-06 a 08).
//!
//! Os perfis ficam em `<pasta>/perfis.json`. Toda gravação escreve um arquivo
//! temporário, força a escrita em disco e o renomeia por cima do anterior,
//! para que uma queda no meio não deixe o arquivo pela metade.
//!
//! Modo convidado (RF-SCO-06): o convidado não tem perfil; a integração
//! simplesmente não chama [`ProfileStore::record`] para ele.

use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::error::ScoringError;
use crate::rules::Rules;

/// Nome do arquivo de perfis dentro da pasta.
pub const PROFILES_FILE: &str = "perfis.json";
/// Versão do formato do arquivo de perfis.
pub const PROFILES_FORMAT_VERSION: u32 = 1;
/// Tamanho máximo do nome de um perfil (em caracteres).
pub const MAX_NAME_CHARS: usize = 40;

/// Medalha: primeira cena concluída.
pub const MEDAL_FIRST_SCENE: &str = "Primeira cena";
/// Medalha: cena com classificação S.
pub const MEDAL_GRADE_S: &str = "Nota S";
/// Medalha: dez cenas concluídas.
pub const MEDAL_TEN_SCENES: &str = "Dez cenas";
/// Medalha: nível 5 alcançado.
pub const MEDAL_LEVEL_5: &str = "Nível 5";

/// Resumo de uma cena no histórico (campos de `ResultadoResumo` em
/// `tipos/estudio.ts`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct HistoryEntry {
    /// Nome ou identificador do projeto/cena.
    pub projeto: String,
    /// Nota da cena, 0 a 100.
    pub nota: u8,
    /// Classificação ("S" a "D").
    pub classificacao: String,
    /// Momento da conclusão (ms desde 1970, UTC).
    pub em_ms: u64,
}

/// Perfil de jogador (campos de `Perfil` em `tipos/estudio.ts`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Profile {
    /// Identificador estável ("perfil-1", "perfil-2", ...).
    pub id: String,
    /// Nome mostrado.
    pub nome: String,
    /// Foto do perfil (imagem ou GIF, caminho absoluto no PC); `None` mostra as iniciais.
    #[serde(default)]
    pub avatar: Option<String>,
    /// Imagem original da foto (para ajustar o recorte de novo).
    #[serde(default)]
    pub avatar_original: Option<String>,
    /// Nível atual (começa em 1).
    pub nivel: u32,
    /// XP total acumulado.
    pub xp: u64,
    /// XP total exigido pelo nível atual.
    pub xp_nivel_atual: u64,
    /// XP total exigido pelo próximo nível.
    pub xp_proximo_nivel: u64,
    /// Medalhas conquistadas, na ordem em que vieram.
    pub medalhas: Vec<String>,
    /// Cenas concluídas, da mais antiga para a mais nova.
    pub historico: Vec<HistoryEntry>,
}

impl Profile {
    fn new(id: String, nome: String, rules: &Rules) -> Self {
        let mut p = Self {
            id,
            nome,
            avatar: None,
            avatar_original: None,
            nivel: 1,
            xp: 0,
            xp_nivel_atual: 0,
            xp_proximo_nivel: 0,
            medalhas: Vec::new(),
            historico: Vec::new(),
        };
        p.refresh_level(rules);
        p
    }

    fn refresh_level(&mut self, rules: &Rules) {
        self.nivel = rules.level_for_xp(self.xp);
        self.xp_nivel_atual = rules.xp_for_level(self.nivel);
        self.xp_proximo_nivel = rules.xp_for_level(self.nivel.saturating_add(1));
    }

    /// Melhor nota já registrada para `projeto` (RF-SCO-08).
    pub fn best_score(&self, projeto: &str) -> Option<u8> {
        self.historico
            .iter()
            .filter(|h| h.projeto == projeto)
            .map(|h| h.nota)
            .max()
    }

    /// Notas de `projeto` na ordem em que foram obtidas (evolução, RF-SCO-08).
    pub fn scores_over_time(&self, projeto: &str) -> Vec<u8> {
        self.historico
            .iter()
            .filter(|h| h.projeto == projeto)
            .map(|h| h.nota)
            .collect()
    }
}

/// Resultado de uma cena concluída a registrar no perfil.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ResultEntry {
    /// Nome ou identificador do projeto/cena.
    pub projeto: String,
    /// Nota da cena.
    pub nota: u8,
    /// Classificação.
    pub classificacao: String,
    /// Momento da conclusão (ms desde 1970, UTC).
    pub em_ms: u64,
    /// Quantos desafios foram cumpridos.
    pub desafios_cumpridos: u32,
}

/// Efeito de [`ProfileStore::record`] no perfil.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct XpGain {
    /// XP recebido por este resultado.
    pub xp_ganho: u64,
    /// Nível antes do resultado.
    pub nivel_antes: u32,
    /// Nível depois do resultado (maior que `nivel_antes` = subiu de nível).
    pub nivel_depois: u32,
    /// Medalhas conquistadas com este resultado.
    pub medalhas_novas: Vec<String>,
}

/// XP de uma cena concluída: fixo por cena, mais um tanto a cada 10 pontos
/// da nota, mais um tanto por desafio cumprido (RF-SCO-07).
pub fn xp_for_result(rules: &Rules, nota: u8, desafios_cumpridos: u32) -> u64 {
    let p = &rules.progression;
    u64::from(p.xp_per_scene)
        + u64::from(nota.min(100) / 10) * u64::from(p.xp_per_10_points)
        + u64::from(desafios_cumpridos) * u64::from(p.xp_per_challenge)
}

#[derive(Debug, Clone, Serialize, Deserialize)]
struct ProfilesFile {
    versao: u32,
    proximo_id: u64,
    perfis: Vec<Profile>,
}

impl Default for ProfilesFile {
    fn default() -> Self {
        Self {
            versao: PROFILES_FORMAT_VERSION,
            proximo_id: 1,
            perfis: Vec::new(),
        }
    }
}

/// Perfis locais guardados em uma pasta (CONTRATO §3.5).
#[derive(Debug)]
pub struct ProfileStore {
    dir: PathBuf,
    data: ProfilesFile,
    rules: Rules,
}

impl ProfileStore {
    /// Abre (ou cria, se não existir) a pasta de perfis, com as regras v1.
    ///
    /// # Erros
    /// Falha de disco, arquivo corrompido ou de versão futura.
    pub fn open(dir: &Path) -> Result<Self, ScoringError> {
        Self::open_with_rules(dir, Rules::v1())
    }

    /// Como [`ProfileStore::open`], com regras escolhidas.
    ///
    /// # Erros
    /// Os de [`ProfileStore::open`].
    pub fn open_with_rules(dir: &Path, rules: Rules) -> Result<Self, ScoringError> {
        fs::create_dir_all(dir).map_err(|origem| ScoringError::Io {
            caminho: dir.to_path_buf(),
            origem,
        })?;
        let path = dir.join(PROFILES_FILE);
        let data = match fs::read(&path) {
            Ok(bytes) => {
                let data: ProfilesFile =
                    serde_json::from_slice(&bytes).map_err(|origem| ScoringError::Json {
                        caminho: path.clone(),
                        origem,
                    })?;
                if data.versao > PROFILES_FORMAT_VERSION {
                    return Err(ScoringError::VersaoFutura {
                        encontrada: data.versao,
                        suportada: PROFILES_FORMAT_VERSION,
                    });
                }
                data
            }
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => ProfilesFile::default(),
            Err(origem) => {
                return Err(ScoringError::Io {
                    caminho: path,
                    origem,
                })
            }
        };
        Ok(Self {
            dir: dir.to_path_buf(),
            data,
            rules,
        })
    }

    /// Pasta dos perfis.
    pub fn dir(&self) -> &Path {
        &self.dir
    }

    /// Todos os perfis, na ordem de criação.
    pub fn list(&self) -> Vec<Profile> {
        self.data.perfis.clone()
    }

    /// Perfil pelo identificador.
    pub fn get(&self, id: &str) -> Option<Profile> {
        self.data.perfis.iter().find(|p| p.id == id).cloned()
    }

    /// Cria um perfil no nível 1 e grava.
    ///
    /// # Erros
    /// [`ScoringError::NomeInvalido`] para nome vazio (após tirar espaços) ou
    /// com mais de [`MAX_NAME_CHARS`] caracteres; falha de disco.
    pub fn create(&mut self, name: &str) -> Result<Profile, ScoringError> {
        let nome = name.trim();
        if nome.is_empty() || nome.chars().count() > MAX_NAME_CHARS {
            return Err(ScoringError::NomeInvalido {
                max: MAX_NAME_CHARS,
            });
        }
        let id = format!("perfil-{}", self.data.proximo_id);
        let profile = Profile::new(id, nome.to_string(), &self.rules);
        let mut next = self.data.clone();
        next.proximo_id += 1;
        next.perfis.push(profile.clone());
        self.persist(&next)?;
        self.data = next;
        Ok(profile)
    }

    /// Muda o nome do perfil e grava.
    ///
    /// # Erros
    /// Os de [`ProfileStore::create`] para o nome; [`ScoringError::PerfilInexistente`].
    pub fn rename(&mut self, id: &str, name: &str) -> Result<Profile, ScoringError> {
        let nome = name.trim();
        if nome.is_empty() || nome.chars().count() > MAX_NAME_CHARS {
            return Err(ScoringError::NomeInvalido {
                max: MAX_NAME_CHARS,
            });
        }
        self.update(id, |p| p.nome = nome.to_string())
    }

    /// Troca (ou tira, com `None`) a foto do perfil e grava.
    ///
    /// # Erros
    /// [`ScoringError::PerfilInexistente`]; falha de disco.
    pub fn set_avatar(
        &mut self,
        id: &str,
        avatar: Option<String>,
        original: Option<String>,
    ) -> Result<Profile, ScoringError> {
        self.update(id, |p| {
            p.avatar = avatar;
            p.avatar_original = original;
        })
    }

    fn update(&mut self, id: &str, f: impl FnOnce(&mut Profile)) -> Result<Profile, ScoringError> {
        let mut next = self.data.clone();
        let profile = next
            .perfis
            .iter_mut()
            .find(|p| p.id == id)
            .ok_or_else(|| ScoringError::PerfilInexistente(id.to_string()))?;
        f(profile);
        let out = profile.clone();
        self.persist(&next)?;
        self.data = next;
        Ok(out)
    }

    /// Registra uma cena concluída: soma XP, recalcula o nível, concede
    /// medalhas e acrescenta ao histórico; grava antes de devolver.
    ///
    /// # Erros
    /// [`ScoringError::PerfilInexistente`]; falha de disco (nesse caso nada
    /// muda em memória).
    pub fn record(&mut self, id: &str, entry: ResultEntry) -> Result<XpGain, ScoringError> {
        let mut next = self.data.clone();
        let profile = next
            .perfis
            .iter_mut()
            .find(|p| p.id == id)
            .ok_or_else(|| ScoringError::PerfilInexistente(id.to_string()))?;
        let nivel_antes = profile.nivel;
        let xp_ganho = xp_for_result(&self.rules, entry.nota, entry.desafios_cumpridos);
        profile.xp += xp_ganho;
        profile.refresh_level(&self.rules);
        profile.historico.push(HistoryEntry {
            projeto: entry.projeto,
            nota: entry.nota,
            classificacao: entry.classificacao.clone(),
            em_ms: entry.em_ms,
        });

        let mut medalhas_novas = Vec::new();
        let earned = [
            (MEDAL_FIRST_SCENE, !profile.historico.is_empty()),
            (MEDAL_GRADE_S, entry.classificacao == "S"),
            (MEDAL_TEN_SCENES, profile.historico.len() >= 10),
            (MEDAL_LEVEL_5, profile.nivel >= 5),
        ];
        for (medal, ok) in earned {
            if ok && !profile.medalhas.iter().any(|m| m == medal) {
                profile.medalhas.push(medal.to_string());
                medalhas_novas.push(medal.to_string());
            }
        }
        let gain = XpGain {
            xp_ganho,
            nivel_antes,
            nivel_depois: profile.nivel,
            medalhas_novas,
        };
        self.persist(&next)?;
        self.data = next;
        Ok(gain)
    }

    fn persist(&self, data: &ProfilesFile) -> Result<(), ScoringError> {
        let path = self.dir.join(PROFILES_FILE);
        let tmp = self.dir.join(format!("{PROFILES_FILE}.tmp"));
        let io = |caminho: &Path| {
            let caminho = caminho.to_path_buf();
            move |origem| ScoringError::Io { caminho, origem }
        };
        let json = serde_json::to_vec_pretty(data).map_err(|origem| ScoringError::Json {
            caminho: path.clone(),
            origem,
        })?;
        let mut f = fs::File::create(&tmp).map_err(io(&tmp))?;
        f.write_all(&json).map_err(io(&tmp))?;
        f.sync_all().map_err(io(&tmp))?;
        drop(f);
        fs::rename(&tmp, &path).map_err(io(&path))?;
        Ok(())
    }
}
