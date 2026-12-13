//! Objetos enviados à interface. CONTRATO: espelhos em `src/tipos/projeto.ts` e
//! `src/tipos/estudio.ts` (campos em snake_case). Ver `docs/dev/contratos-mvp.md` §4.

use std::collections::BTreeMap;

use dubsim_project::{Project, StoredScore, Take};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize)]
pub struct ProjetoAberto {
    pub pasta: String,
    pub projeto: Project,
    pub pode_desfazer: bool,
    pub pode_refazer: bool,
    pub alterado: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ProjetoResumo {
    pub pasta: String,
    pub nome: String,
    pub duracao_ms: u64,
    pub personagens: usize,
    pub falas: usize,
    pub classificacao: Option<String>,
    pub atualizado_em_ms: u64,
    /// Código da cena (fica o mesmo depois de editada) e revisão do conteúdo (RF-LAN-14).
    #[serde(default)]
    pub cena_id: String,
    #[serde(default)]
    pub versao: String,
    /// Capa da cena (caminho absoluto): a escolhida ou o primeiro quadro do vídeo.
    #[serde(default)]
    pub capa: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub struct Relogio {
    pub posicao_ms: u64,
    pub tocando: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Dispositivo {
    pub id: String,
    pub nome: String,
    pub padrao: bool,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
pub struct Dispositivos {
    pub entradas: Vec<Dispositivo>,
    pub saidas: Vec<Dispositivo>,
}

#[derive(Debug, Clone, Serialize)]
pub struct NivelEntrada {
    pub participante: String,
    pub rms_db: f32,
    pub pico_db: f32,
}

#[derive(Debug, Clone, Serialize)]
pub struct EstadoGravacao {
    pub participante: String,
    pub fala: String,
    /// "contagem" | "gravando" | "concluida" | "erro"
    pub fase: &'static str,
    pub contagem: Option<u8>,
    pub mensagem: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
pub struct TakeGravado {
    pub take: Take,
    pub nota: StoredScore,
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
pub struct JogadorLocal {
    pub id: String,
    pub nome: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct InfoSalaLan {
    pub codigo: String,
    /// Endereço mais provável deste PC na rede local.
    pub endereco: String,
    /// Todos os endereços que os amigos podem tentar (o primeiro é `endereco`).
    pub enderecos: Vec<String>,
    pub porta: u16,
    /// Id deste PC na sala (participante da sessão). Os perfis são locais: dois PCs podem
    /// ter "perfil-1", então a interface usa este id para saber quem é ela.
    pub eu: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
pub struct ResultadoFala {
    pub fala: String,
    pub personagem: String,
    pub participante: Option<String>,
    pub take: Option<String>,
    pub nota: Option<StoredScore>,
}

#[derive(Debug, Clone, Serialize)]
pub struct Desafio {
    pub id: String,
    pub nome: String,
    pub concluido: bool,
}

#[derive(Debug, Clone, Serialize)]
pub struct ResultadoCena {
    pub nota: u8,
    pub classificacao: String,
    pub componentes: BTreeMap<String, u8>,
    pub falas: Vec<ResultadoFala>,
    pub xp_ganho: u32,
    pub desafios: Vec<Desafio>,
    pub regras_versao: u32,
}

#[derive(Debug, Clone, Serialize)]
pub struct ProgressoExportacao {
    /// "mixando" | "codificando" | "concluida" | "cancelada" | "erro"
    pub fase: &'static str,
    pub fracao: f32,
    pub destino: String,
    pub mensagem: Option<String>,
}

/// Sala da rede em que este PC estava (para voltar depois de fechar o app ou cair).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, serde::Deserialize)]
pub struct SalaRecente {
    /// Endereço do anfitrião (ip:porta), usado para entrar de novo.
    pub alvo: String,
    pub codigo: String,
    pub nome: String,
    pub quando_ms: u64,
}
