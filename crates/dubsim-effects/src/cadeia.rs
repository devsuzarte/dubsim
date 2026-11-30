//! Cadeia ordenada de efeitos (RF-FX-01) descrita como configuração serializável
//! (RF-FX-03, RF-FX-13): cada efeito é `tipo` + `parametros` + `estado` (ADR-0010).
//!
//! Formato JSON:
//! ```json
//! { "versao": 1,
//!   "efeitos": [
//!     { "id": "fx-1", "tipo": "autotune", "bypass": false,
//!       "parametros": { "tonica": "C", "escala": "maior", "velocidade": 1.0 } },
//!     { "id": "fx-2", "tipo": "plugin_externo", "bypass": false,
//!       "parametros": { "formato": "vst3", "identificador": "…", "nome": "…" },
//!       "estado": "<base64 opaco do plugin>" } ] }
//! ```
//! O tipo `plugin_externo` só existe para provar que o formato comporta plugins
//! (pós-MVP); esta cadeia não o executa: ele passa o sinal adiante sem alteração e é
//! listado em [`Cadeia::avisos`].

use serde::{Deserialize, Serialize};

use crate::autotune::{Autotune, AutotuneParams};
use crate::compressor::{Compressor, CompressorParams};
use crate::reverb::{Reverb, ReverbParams};
use crate::Processador;

pub const VERSAO_FORMATO: u32 = 1;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct CadeiaConfig {
    pub versao: u32,
    pub efeitos: Vec<EfeitoConfig>,
}

impl Default for CadeiaConfig {
    fn default() -> Self {
        Self {
            versao: VERSAO_FORMATO,
            efeitos: Vec::new(),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct EfeitoConfig {
    /// Identificador estável do efeito dentro da cadeia.
    pub id: String,
    /// Efeito desativado: parâmetros continuam salvos, sinal passa sem alteração.
    #[serde(default)]
    pub bypass: bool,
    #[serde(flatten)]
    pub tipo: TipoEfeito,
    /// Estado opaco (por exemplo, o "chunk" de um plugin externo). `None` nos nativos.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub estado: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "tipo", content = "parametros", rename_all = "snake_case")]
pub enum TipoEfeito {
    Compressor(CompressorParams),
    Reverb(ReverbParams),
    Autotune(AutotuneParams),
    /// Reservado para o pós-MVP (B1 do backlog). Não executado.
    PluginExterno(PluginExternoRef),
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct PluginExternoRef {
    /// "vst3" ou "clap".
    pub formato: String,
    pub identificador: String,
    #[serde(default)]
    pub nome: String,
}

impl EfeitoConfig {
    pub fn novo(id: &str, tipo: TipoEfeito) -> Self {
        Self {
            id: id.to_string(),
            bypass: false,
            tipo,
            estado: None,
        }
    }
}

impl CadeiaConfig {
    /// Cadeia de referência da validação, na ordem usual para voz:
    /// autotune -> compressor -> reverb.
    pub fn tres_efeitos() -> Self {
        Self {
            versao: VERSAO_FORMATO,
            efeitos: vec![
                EfeitoConfig::novo("autotune", TipoEfeito::Autotune(AutotuneParams::default())),
                EfeitoConfig::novo(
                    "compressor",
                    TipoEfeito::Compressor(CompressorParams::default()),
                ),
                EfeitoConfig::novo("reverb", TipoEfeito::Reverb(ReverbParams::default())),
            ],
        }
    }

    pub fn de_json(texto: &str) -> Result<Self, String> {
        let c: CadeiaConfig =
            serde_json::from_str(texto).map_err(|e| format!("cadeia inválida: {e}"))?;
        if c.versao != VERSAO_FORMATO {
            return Err(format!(
                "versão de formato {} não suportada (esperada {VERSAO_FORMATO})",
                c.versao
            ));
        }
        Ok(c)
    }

    pub fn para_json(&self) -> String {
        serde_json::to_string_pretty(self).expect("serialização da cadeia")
    }

    /// `true` se algum efeito nativo está ativo (sem bypass). Cadeia vazia, toda em
    /// bypass ou só com `plugin_externo` (não executado no MVP) não altera o sinal, e a
    /// mixagem pode pular o processamento.
    pub fn tem_efeito_ativo(&self) -> bool {
        self.efeitos
            .iter()
            .any(|e| !e.bypass && !matches!(e.tipo, TipoEfeito::PluginExterno(_)))
    }
}

struct Elo {
    id: String,
    bypass: bool,
    proc: Option<Box<dyn Processador>>,
}

/// Cadeia instanciada para uma taxa de amostragem.
pub struct Cadeia {
    elos: Vec<Elo>,
    avisos: Vec<String>,
}

impl Cadeia {
    pub fn nova(cfg: &CadeiaConfig, taxa: f32) -> Self {
        let mut avisos = Vec::new();
        let elos = cfg
            .efeitos
            .iter()
            .map(|e| {
                let proc: Option<Box<dyn Processador>> = match &e.tipo {
                    TipoEfeito::Compressor(p) => Some(Box::new(Compressor::novo(p, taxa))),
                    TipoEfeito::Reverb(p) => Some(Box::new(Reverb::novo(p, taxa))),
                    TipoEfeito::Autotune(p) => Some(Box::new(Autotune::novo(p, taxa))),
                    TipoEfeito::PluginExterno(r) => {
                        avisos.push(format!(
                            "efeito '{}': plugin externo {} '{}' fica para depois do MVP; ignorado",
                            e.id, r.formato, r.identificador
                        ));
                        None
                    }
                };
                Elo {
                    id: e.id.clone(),
                    bypass: e.bypass,
                    proc,
                }
            })
            .collect();
        Self { elos, avisos }
    }

    pub fn avisos(&self) -> &[String] {
        &self.avisos
    }

    /// Ativa ou desativa um efeito pelo id (sem perder o estado nem os parâmetros).
    pub fn definir_bypass(&mut self, id: &str, bypass: bool) -> bool {
        match self.elos.iter_mut().find(|e| e.id == id) {
            Some(e) => {
                e.bypass = bypass;
                true
            }
            None => false,
        }
    }

    fn ativos(&self) -> impl Iterator<Item = &dyn Processador> {
        self.elos
            .iter()
            .filter(|e| !e.bypass)
            .filter_map(|e| e.proc.as_deref())
    }

    /// Latência total dos efeitos ativos.
    pub fn latencia(&self) -> usize {
        self.ativos().map(|p| p.latencia()).sum()
    }

    /// Cauda total dos efeitos ativos.
    pub fn cauda(&self) -> usize {
        self.ativos().map(|p| p.cauda()).sum()
    }
}

/// Uma instância independente da cadeia por canal (mixagem estéreo, contratos-mvp §3.2).
///
/// Os efeitos da V5 são mono e guardam estado (envelope do compressor, linhas de atraso do
/// reverb, análise do autotune); por isso cada canal precisa da sua própria instância.
/// Todas as instâncias vêm da mesma configuração e têm a mesma latência e cauda.
pub struct CadeiaPorCanal {
    canais: Vec<Cadeia>,
    intercalado: Vec<f32>,
}

impl CadeiaPorCanal {
    pub fn nova(cfg: &CadeiaConfig, taxa: f32, canais: usize) -> Self {
        Self {
            canais: (0..canais.max(1))
                .map(|_| Cadeia::nova(cfg, taxa))
                .collect(),
            intercalado: Vec::new(),
        }
    }

    pub fn canais(&self) -> usize {
        self.canais.len()
    }

    /// Latência (em amostras) de cada canal.
    pub fn latencia(&self) -> usize {
        self.canais[0].latencia()
    }

    /// Cauda (em amostras) de cada canal.
    pub fn cauda(&self) -> usize {
        self.canais[0].cauda()
    }

    /// Processa, no lugar, as amostras de um canal.
    pub fn processar_canal(&mut self, canal: usize, buf: &mut [f32]) {
        self.canais[canal].processar(buf);
    }

    /// Processa, no lugar, um bloco intercalado com `canais()` canais.
    pub fn processar_intercalado(&mut self, buf: &mut [f32]) {
        let n = self.canais.len();
        if n == 1 {
            self.canais[0].processar(buf);
            return;
        }
        let quadros = buf.len() / n;
        for (c, cadeia) in self.canais.iter_mut().enumerate() {
            self.intercalado.clear();
            self.intercalado
                .extend((0..quadros).map(|q| buf[q * n + c]));
            cadeia.processar(&mut self.intercalado);
            for (q, &v) in self.intercalado.iter().enumerate() {
                buf[q * n + c] = v;
            }
        }
    }
}

impl Processador for Cadeia {
    fn processar(&mut self, buf: &mut [f32]) {
        for e in self.elos.iter_mut() {
            if e.bypass {
                continue;
            }
            if let Some(p) = e.proc.as_mut() {
                p.processar(buf);
            }
        }
    }

    fn latencia(&self) -> usize {
        Cadeia::latencia(self)
    }

    fn cauda(&self) -> usize {
        Cadeia::cauda(self)
    }
}
