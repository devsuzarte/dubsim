//! Plano de mixagem (RF-EDT-06, RF-EDT-12, RF-DUB-04, RF-PRJ-06): QUEM toca, QUANDO
//! e com que ganho e efeitos. A regra de negócio fica aqui; a Frente A (`dubsim-audio`)
//! só executa o plano.
//!
//! Regras desde 01/12/2026 (pedido do responsável do produto): a camada `Original` (A0)
//! é a referência da cena — guia de quem dubla —, e **não entra no vídeo final**. O
//! final é feito das camadas de fundo (A1, A2…: instrumental, playback, pedaços do
//! original) e das vozes gravadas.
//! - `Scene` (editor): todas as camadas, respeitando mudo e solo; sem takes.
//! - `Editor` (estreia e nota) e `Export`: sem a `Original`; as outras camadas
//!   (respeitando mudo; `Editor` também solo) e os takes ativos. Camada de personagem
//!   antiga fica muda na janela das falas com take, com margem de [`MUTE_MARGIN_MS`].
//! - `Rehearsal` e `RecordingWithGuide` (voz guia ligada): só a `Original`, inteira
//!   (revisão de 01/12/2026, tarde: na gravação e na regravação o jogador ouve a cena
//!   original, nunca o que já foi dublado). Sem camada `Original`, tocam todas as camadas.
//! - `Recording` (voz guia desligada): as camadas sem a `Original`; nenhum take toca.
//! - `Take` ("Ouvir minha voz", revisão de 02/12/2026): o take pedido com os efeitos já
//!   escolhidos e as camadas de fundo (A1, A2…, respeitando mudo), sem a `Original` e
//!   sem outros takes.
//!
//! Efeitos de uma gravação, na ordem: os do take, os da fala e os da faixa F do
//! personagem (`line_effects` e `character_effects`).
//!
//! Itens que passam do fim da cena são cortados no fim; itens que começam depois do
//! fim, ou cujo arquivo não está no projeto, ficam fora do plano (`validate` acusa o
//! arquivo ausente).

use std::collections::BTreeMap;

use dubsim_domain::{CharacterId, LineId, Ms, TakeId};
use dubsim_effects::CadeiaConfig;
use serde::{Deserialize, Serialize};

use crate::model::{LayerKind, Project, SourceId, Take};

/// Margem de silêncio antes e depois da janela da fala na voz original.
pub const MUTE_MARGIN_MS: Ms = 150;

/// Para que a mixagem será usada.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum MixPurpose {
    /// Prévia com as gravações: respeita mudo/solo; takes ativos tocam (estreia).
    Editor,
    /// A cena como está no editor, sem gravações (o editor não mostra takes desde
    /// 30/11/2026): respeita mudo/solo; nenhum take toca nem cala a voz original.
    Scene,
    /// Tudo, com a voz original (ensaio, RF-DUB-04).
    Rehearsal { line: LineId },
    /// Sem a voz do personagem da fala (RF-DUB-04).
    Recording { line: LineId },
    /// Gravação ouvindo a voz original da fala como guia (padrão do Estúdio desde
    /// 30/11/2026; o jogador desliga o guia com um botão). Os takes da própria fala
    /// não tocam; as outras falas seguem as regras de `Recording`.
    RecordingWithGuide { line: LineId },
    /// Takes ativos substituem a voz original.
    Export,
    /// Este take ("Ouvir minha voz") com as camadas de fundo, sem a `Original` e sem
    /// outros takes.
    Take { take: TakeId },
}

/// Plano de mixagem da cena inteira.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct MixPlan {
    pub duration_ms: Ms,
    pub items: Vec<MixItem>,
}

/// Um trecho de arquivo a tocar.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct MixItem {
    pub source: SourceId,
    /// Ponto do arquivo onde o trecho começa.
    pub source_in_ms: Ms,
    /// Posição na timeline.
    pub start_ms: Ms,
    pub duration_ms: Ms,
    /// Clipe/take + camada somados.
    pub gain_db: f32,
    /// Na ordem: do clipe/take, depois da camada. Cadeias vazias ficam de fora.
    pub effects: Vec<CadeiaConfig>,
    /// Trechos silenciados (tempo da timeline), ordenados e sem sobreposição, dentro
    /// do próprio item.
    pub mute_ranges: Vec<(Ms, Ms)>,
}

impl Project {
    /// Monta o plano de mixagem para o uso pedido. Determinístico: camadas na ordem do
    /// projeto (clipes por início), depois takes ativos na ordem das falas.
    pub fn mix_plan(&self, purpose: MixPurpose) -> MixPlan {
        let any_solo = self.layers.iter().any(|l| l.solo);
        let has_original = self
            .layers
            .iter()
            .any(|l| matches!(l.kind, LayerKind::Original));

        // Janelas de silêncio da voz original.
        let mut character_windows: BTreeMap<&CharacterId, Vec<(Ms, Ms)>> = BTreeMap::new();
        let mut original_windows: Vec<(Ms, Ms)> = Vec::new();
        let mut mute_line = |line_id: &LineId| {
            if let Some(line) = self.lines.iter().find(|l| &l.id == line_id) {
                let w = (
                    line.start_ms.saturating_sub(MUTE_MARGIN_MS),
                    line.end_ms
                        .saturating_add(MUTE_MARGIN_MS)
                        .min(self.duration_ms),
                );
                character_windows
                    .entry(&line.character)
                    .or_default()
                    .push(w);
                original_windows.push(w);
            }
        };
        // Fala com take ativo: o take substitui a voz original na estreia e na exportação.
        // Na gravação e no ensaio os takes não tocam (o jogador ouve a cena original).
        if matches!(purpose, MixPurpose::Editor | MixPurpose::Export) {
            for line in &self.lines {
                if self.active_take(&line.id).is_some() {
                    mute_line(&line.id);
                }
            }
        }
        if let MixPurpose::Recording { line } = &purpose {
            mute_line(line);
        }
        if let MixPurpose::Take { take } = &purpose {
            if let Some(t) = self.takes.iter().find(|t| &t.id == take) {
                mute_line(&t.line);
            }
        }

        let mut items = Vec::new();
        for layer in &self.layers {
            let original = matches!(layer.kind, LayerKind::Original);
            let plays = match purpose {
                MixPurpose::Scene => !layer.muted && (!any_solo || layer.solo),
                MixPurpose::Editor => !layer.muted && (!any_solo || layer.solo) && !original,
                MixPurpose::Export => !layer.muted && !original,
                MixPurpose::Rehearsal { .. } | MixPurpose::RecordingWithGuide { .. } => {
                    original || !has_original
                }
                MixPurpose::Recording { .. } => !original,
                MixPurpose::Take { .. } => !layer.muted && !original,
            };
            if !plays {
                continue;
            }
            let windows: &[(Ms, Ms)] = match &layer.kind {
                LayerKind::Original => &original_windows,
                LayerKind::Character { character } => character_windows
                    .get(character)
                    .map(Vec::as_slice)
                    .unwrap_or(&[]),
                LayerKind::Background => &[],
            };
            let effects: Vec<CadeiaConfig> = non_empty(&layer.effects).into_iter().collect();
            for clip in &layer.clips {
                if !self.has_source(&clip.source) {
                    continue;
                }
                if let Some(item) = self.item(
                    &clip.source,
                    clip.source_in_ms,
                    clip.start_ms,
                    clip.duration_ms,
                    clip.gain_db + layer.volume_db,
                    effects.clone(),
                    windows,
                ) {
                    items.push(item);
                }
            }
        }

        for line in &self.lines {
            let Some(take) = self.active_take(&line.id) else {
                continue;
            };
            let plays = match &purpose {
                MixPurpose::Editor => {
                    !any_solo
                        || self.layers.iter().any(|l| {
                            l.solo
                                && !l.muted
                                && matches!(&l.kind, LayerKind::Character { character } if character == &line.character)
                        })
                }
                MixPurpose::Rehearsal { .. }
                | MixPurpose::Scene
                | MixPurpose::Recording { .. }
                | MixPurpose::RecordingWithGuide { .. }
                | MixPurpose::Take { .. } => false,
                MixPurpose::Export => true,
            };
            if !plays || !self.has_source(&take.source) {
                continue;
            }
            if let Some(item) = self.item(
                &take.source,
                take.trim_in_ms,
                take.start_ms.saturating_add(take.trim_in_ms),
                take.duration_ms,
                take.gain_db,
                self.voice_effects(take),
                &[],
            ) {
                items.push(item);
            }
        }

        // "Ouvir minha voz": o take pedido, mesmo que não seja o ativo
        if let MixPurpose::Take { take } = &purpose {
            if let Some(t) = self.takes.iter().find(|t| &t.id == take) {
                if self.has_source(&t.source) {
                    if let Some(item) = self.item(
                        &t.source,
                        t.trim_in_ms,
                        t.start_ms.saturating_add(t.trim_in_ms),
                        t.duration_ms,
                        t.gain_db,
                        self.voice_effects(t),
                        &[],
                    ) {
                        items.push(item);
                    }
                }
            }
        }

        MixPlan {
            duration_ms: self.duration_ms,
            items,
        }
    }

    /// Efeitos de uma gravação: os do take, os da fala e os da faixa F do personagem.
    pub fn voice_effects(&self, take: &Take) -> Vec<CadeiaConfig> {
        let personagem = self
            .lines
            .iter()
            .find(|l| l.id == take.line)
            .map(|l| &l.character);
        [
            Some(&take.effects),
            self.line_effects.get(&take.line),
            personagem.and_then(|c| self.character_effects.get(c)),
        ]
        .into_iter()
        .flatten()
        .filter_map(non_empty)
        .collect()
    }

    /// Take ativo da fala, se existir e for mesmo dessa fala.
    fn active_take(&self, line: &LineId) -> Option<&Take> {
        let id = self.active_takes.get(line)?;
        self.takes.iter().find(|t| &t.id == id && &t.line == line)
    }

    fn has_source(&self, id: &SourceId) -> bool {
        self.sources.iter().any(|s| &s.id == id)
    }

    #[allow(clippy::too_many_arguments)]
    fn item(
        &self,
        source: &SourceId,
        source_in_ms: Ms,
        start_ms: Ms,
        duration_ms: Ms,
        gain_db: f32,
        effects: Vec<CadeiaConfig>,
        windows: &[(Ms, Ms)],
    ) -> Option<MixItem> {
        if start_ms >= self.duration_ms || duration_ms == 0 {
            return None;
        }
        let duration_ms = duration_ms.min(self.duration_ms - start_ms);
        let end_ms = start_ms + duration_ms;
        Some(MixItem {
            source: source.clone(),
            source_in_ms,
            start_ms,
            duration_ms,
            gain_db,
            effects,
            mute_ranges: clip_ranges(windows, start_ms, end_ms),
        })
    }
}

fn non_empty(chain: &CadeiaConfig) -> Option<CadeiaConfig> {
    (!chain.efeitos.is_empty()).then(|| chain.clone())
}

/// Recorta as janelas ao trecho `[start, end)`, ordena e junta as que se tocam.
fn clip_ranges(windows: &[(Ms, Ms)], start: Ms, end: Ms) -> Vec<(Ms, Ms)> {
    let mut ranges: Vec<(Ms, Ms)> = windows
        .iter()
        .map(|&(a, b)| (a.max(start), b.min(end)))
        .filter(|(a, b)| a < b)
        .collect();
    ranges.sort_unstable();
    let mut merged: Vec<(Ms, Ms)> = Vec::with_capacity(ranges.len());
    for (a, b) in ranges {
        match merged.last_mut() {
            Some(last) if a <= last.1 => last.1 = last.1.max(b),
            _ => merged.push((a, b)),
        }
    }
    merged
}

#[cfg(test)]
mod tests {
    use super::clip_ranges;

    #[test]
    fn rf_edt_12_janelas_sao_recortadas_e_unidas() {
        let w = [(500, 900), (0, 200), (850, 1_200), (5_000, 6_000)];
        assert_eq!(clip_ranges(&w, 100, 1_000), vec![(100, 200), (500, 1_000)]);
        assert!(clip_ranges(&w, 2_000, 3_000).is_empty());
    }
}
