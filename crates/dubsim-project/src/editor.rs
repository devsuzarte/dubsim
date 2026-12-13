//! Editor do projeto (RF-EDT-*): aplica as edições de [`Edit`] com as regras da
//! timeline e mantém desfazer/refazer de pelo menos [`UNDO_LIMIT`] passos
//! (RF-EDT-07).
//!
//! Desfazer guarda o projeto inteiro antes de cada edição (o projeto é só metadado:
//! o áudio fica nos arquivos). Simples e exato: desfazer devolve o estado anterior
//! bit a bit, o que garante RF-EDT-11 (juntar os pedaços reproduz o clipe original).
//!
//! Takes e notas ([`Editor::add_take`], [`Editor::set_take_score`]) não entram no
//! desfazer e nunca se perdem por ele (CLAUDE.md, regra 5): eles são copiados para
//! os estados guardados no histórico.

use std::collections::{BTreeSet, VecDeque};

use dubsim_domain::{format_ms, Character, CharacterId, Line, LineId, Ms, TakeId};
use thiserror::Error;

use crate::edit::Edit;
use crate::ids;
use crate::model::{
    AudioLayer, Clip, ClipId, LayerId, LayerKind, MediaSource, Project, SourceId, StoredScore, Take,
};

/// Quantos passos de desfazer o editor guarda (RF-EDT-07 pede ao menos 100).
pub const UNDO_LIMIT: usize = 200;

/// Edição recusada. `Display` é a mensagem em português pronta para a interface.
#[derive(Debug, Clone, PartialEq, Error)]
pub enum EditError {
    #[error("A camada «{0}» não existe no projeto.")]
    LayerNotFound(LayerId),
    #[error("O clipe «{clip}» não está na camada «{layer}».")]
    ClipNotFound { layer: LayerId, clip: ClipId },
    #[error("O personagem «{0}» não existe no projeto.")]
    CharacterNotFound(CharacterId),
    #[error("A fala «{0}» não existe no projeto.")]
    LineNotFound(LineId),
    #[error("O take «{0}» não existe no projeto.")]
    TakeNotFound(TakeId),
    #[error("O arquivo de áudio «{0}» não está no projeto.")]
    SourceNotFound(SourceId),
    #[error(
        "Só é possível dividir dentro do clipe: escolha um ponto depois de {} e antes de {} (ponto pedido: {}).",
        format_ms(*start_ms), format_ms(*end_ms), format_ms(*at_ms)
    )]
    SplitOutsideClip {
        clip: ClipId,
        at_ms: Ms,
        start_ms: Ms,
        end_ms: Ms,
    },
    #[error(
        "O clipe ficaria por cima do clipe «{other}» na camada «{layer_name}». Escolha um espaço livre."
    )]
    ClipOverlap {
        layer: LayerId,
        layer_name: String,
        other: ClipId,
    },
    #[error(
        "O aparo passa do fim do arquivo de áudio: iria até {}, mas o arquivo tem {}.",
        format_ms(*end_ms), format_ms(*source_duration_ms)
    )]
    BeyondSource {
        file: SourceId,
        end_ms: Ms,
        source_duration_ms: Ms,
    },
    #[error("O trecho não pode ficar com duração zero.")]
    ZeroDuration,
    #[error("O nome não pode ficar vazio.")]
    EmptyName,
    #[error("Valor de volume inválido ({0}).")]
    InvalidGain(f32),
    #[error(
        "A fala precisa terminar depois de começar (início {}, fim {}).",
        format_ms(*start_ms), format_ms(*end_ms)
    )]
    LineEndsBeforeStart { start_ms: Ms, end_ms: Ms },
    #[error(
        "A fala termina em {}, depois do fim do vídeo. O limite é {}.",
        format_ms(*end_ms), format_ms(*duration_ms)
    )]
    LineBeyondDuration { end_ms: Ms, duration_ms: Ms },
    #[error(
        "O personagem «{name}» ainda tem {count} fala(s). Exclua as falas ou passe-as para outro personagem antes."
    )]
    CharacterHasLines {
        character: CharacterId,
        name: String,
        count: usize,
    },
    #[error(
        "O personagem «{name}» ainda é dono da camada «{layer_name}». Exclua a camada ou mude o tipo dela antes."
    )]
    CharacterHasLayer {
        character: CharacterId,
        name: String,
        layer: LayerId,
        layer_name: String,
    },
    #[error("A fala «{line}» já tem {count} take(s) gravado(s) e não pode ser excluída.")]
    LineHasTakes { line: LineId, count: usize },
    #[error("O take «{take}» é da fala «{take_line}», não da fala «{line}».")]
    TakeFromOtherLine {
        take: TakeId,
        line: LineId,
        take_line: LineId,
    },
    #[error("Já existe um take com o identificador «{0}».")]
    DuplicateTake(TakeId),
    #[error("O take aponta para o arquivo «{take_file}», mas o arquivo enviado é «{file}».")]
    SourceMismatch { take_file: SourceId, file: SourceId },
    #[error("Já existe outro arquivo de áudio com o identificador «{0}».")]
    SourceConflict(SourceId),
    #[error("O ponto de divisão precisa estar dentro da fala.")]
    SplitOutsideLine,
    #[error("O arquivo de áudio «{0}» é usado por takes gravados e não pode ser excluído.")]
    SourceUsedByTakes(SourceId),
}

/// Dono do [`Project`] em edição, com pilhas de desfazer e refazer.
#[derive(Debug, Clone)]
pub struct Editor {
    project: Project,
    undo: VecDeque<Project>,
    redo: Vec<Project>,
    saved: Project,
}

impl Editor {
    /// Começa a editar o projeto. Ele é considerado salvo (`is_dirty() == false`).
    pub fn new(project: Project) -> Self {
        Self {
            saved: project.clone(),
            project,
            undo: VecDeque::new(),
            redo: Vec::new(),
        }
    }

    pub fn project(&self) -> &Project {
        &self.project
    }

    /// Aplica a edição. Recusada, o projeto não muda e nada entra no histórico.
    /// Edição que não muda nada (por exemplo, mudo que já estava ligado) também não
    /// entra no histórico.
    pub fn apply(&mut self, edit: Edit) -> Result<(), EditError> {
        let mut next = self.project.clone();
        apply_edit(&mut next, edit)?;
        if next == self.project {
            return Ok(());
        }
        let previous = std::mem::replace(&mut self.project, next);
        self.push_undo(previous);
        self.redo.clear();
        Ok(())
    }

    /// Desfaz a última edição. `false` se não havia o que desfazer.
    pub fn undo(&mut self) -> bool {
        match self.undo.pop_back() {
            Some(previous) => {
                let current = std::mem::replace(&mut self.project, previous);
                self.redo.push(current);
                true
            }
            None => false,
        }
    }

    /// Refaz a última edição desfeita. `false` se não havia o que refazer.
    pub fn redo(&mut self) -> bool {
        match self.redo.pop() {
            Some(next) => {
                let current = std::mem::replace(&mut self.project, next);
                self.push_undo(current);
                true
            }
            None => false,
        }
    }

    pub fn can_undo(&self) -> bool {
        !self.undo.is_empty()
    }

    pub fn can_redo(&self) -> bool {
        !self.redo.is_empty()
    }

    /// O projeto difere do último estado salvo (ou do estado inicial).
    pub fn is_dirty(&self) -> bool {
        self.project != self.saved
    }

    /// Marca o estado atual como salvo (chamar depois de `persist::save`).
    pub fn mark_saved(&mut self) {
        self.saved = self.project.clone();
    }

    /// Acrescenta um take gravado e o torna o ativo da fala (RF-DUB-07). Não entra no
    /// desfazer: o take e o arquivo são copiados para os estados do histórico, de modo
    /// que desfazer nunca o remove. Estados antigos em que a fala ainda não existia
    /// deixam de poder ser desfeitos (senão o take ficaria sem fala); a pilha de
    /// refazer é descartada se algum estado dela não tiver a fala.
    pub fn add_take(&mut self, take: Take, source: MediaSource) -> Result<(), EditError> {
        let p = &self.project;
        if !p.lines.iter().any(|l| l.id == take.line) {
            return Err(EditError::LineNotFound(take.line.clone()));
        }
        if p.takes.iter().any(|t| t.id == take.id) {
            return Err(EditError::DuplicateTake(take.id.clone()));
        }
        if take.source != source.id {
            return Err(EditError::SourceMismatch {
                take_file: take.source.clone(),
                file: source.id.clone(),
            });
        }
        if let Some(existing) = p.sources.iter().find(|s| s.id == source.id) {
            if existing != &source {
                return Err(EditError::SourceConflict(source.id.clone()));
            }
        }
        check_gain(take.gain_db)?;
        check_source_range(&source, take.trim_in_ms, take.duration_ms)?;

        insert_take(&mut self.project, &take, &source);

        let mut cut = 0;
        for i in (0..self.undo.len()).rev() {
            let snap = &mut self.undo[i];
            if snap.lines.iter().any(|l| l.id == take.line) {
                insert_take(snap, &take, &source);
            } else {
                cut = i + 1;
                break;
            }
        }
        self.undo.drain(..cut);

        if self
            .redo
            .iter()
            .all(|s| s.lines.iter().any(|l| l.id == take.line))
        {
            for snap in &mut self.redo {
                insert_take(snap, &take, &source);
            }
        } else {
            self.redo.clear();
        }
        Ok(())
    }

    /// Guarda a nota do take (RF-SCO-04). Não entra no desfazer e vale também para
    /// os estados do histórico.
    pub fn set_take_score(&mut self, take: &TakeId, score: StoredScore) -> Result<(), EditError> {
        let t = self
            .project
            .takes
            .iter_mut()
            .find(|t| &t.id == take)
            .ok_or_else(|| EditError::TakeNotFound(take.clone()))?;
        t.score = Some(score.clone());
        for snap in self.undo.iter_mut().chain(self.redo.iter_mut()) {
            if let Some(t) = snap.takes.iter_mut().find(|t| &t.id == take) {
                t.score = Some(score.clone());
            }
        }
        Ok(())
    }

    /// Nova rodada de dublagem (RF-DUB-12): descarta todos os takes, os takes ativos e as
    /// fontes de áudio usadas só por eles. Não entra no desfazer e vale também para o
    /// histórico, para nenhum desfazer trazer de volta um take cujo arquivo já foi apagado.
    /// Devolve os arquivos (relativos à pasta do projeto) que deixaram de ser usados.
    pub fn clear_takes(&mut self) -> Vec<String> {
        let fontes_de_takes: Vec<SourceId> = self
            .project
            .takes
            .iter()
            .map(|t| t.source.clone())
            .collect();
        let usadas_por_clipes = |p: &Project, id: &SourceId| {
            p.layers
                .iter()
                .any(|l| l.clips.iter().any(|c| &c.source == id))
        };
        let arquivos: Vec<String> = self
            .project
            .sources
            .iter()
            .filter(|s| fontes_de_takes.contains(&s.id) && !usadas_por_clipes(&self.project, &s.id))
            .map(|s| s.file.clone())
            .collect();
        let limpar = |p: &mut Project| {
            let remover: Vec<SourceId> = p
                .takes
                .iter()
                .map(|t| t.source.clone())
                .filter(|id| !usadas_por_clipes(p, id))
                .collect();
            p.takes.clear();
            p.active_takes.clear();
            p.sources.retain(|s| !remover.contains(&s.id));
        };
        limpar(&mut self.project);
        for snap in self.undo.iter_mut().chain(self.redo.iter_mut()) {
            limpar(snap);
        }
        arquivos
    }

    /// Faixa de áudio extra (RF-EDT-19): instrumental, música ou efeito vindo de outro
    /// arquivo. Cria a fonte, uma camada de fundo com o nome dado e um clipe do começo
    /// da cena até o fim do arquivo (ou da cena). Entra no desfazer.
    pub fn add_audio_layer(
        &mut self,
        source: MediaSource,
        name: &str,
    ) -> Result<LayerId, EditError> {
        let name = check_name(name)?;
        if self.project.sources.iter().any(|s| s.id == source.id) {
            return Err(EditError::SourceConflict(source.id));
        }
        let duration = source.duration_ms.min(self.project.duration_ms.max(1));
        if duration == 0 {
            return Err(EditError::ZeroDuration);
        }
        let mut next = self.project.clone();
        let layer = LayerId::new(ids::next_layer_id(&next));
        let clip = ClipId::new(ids::next_clip_id(&next));
        next.layers.push(AudioLayer {
            id: layer.clone(),
            name,
            kind: LayerKind::Background,
            volume_db: 0.0,
            muted: false,
            solo: false,
            effects: Default::default(),
            clips: vec![Clip {
                id: clip,
                source: source.id.clone(),
                source_in_ms: 0,
                start_ms: 0,
                duration_ms: duration,
                gain_db: 0.0,
                line: None,
            }],
        });
        next.sources.push(source);
        let previous = std::mem::replace(&mut self.project, next);
        self.push_undo(previous);
        self.redo.clear();
        Ok(layer)
    }

    fn push_undo(&mut self, state: Project) {
        self.undo.push_back(state);
        while self.undo.len() > UNDO_LIMIT {
            self.undo.pop_front();
        }
    }
}

fn insert_take(p: &mut Project, take: &Take, source: &MediaSource) {
    if !p.sources.iter().any(|s| s.id == source.id) {
        p.sources.push(source.clone());
    }
    if !p.takes.iter().any(|t| t.id == take.id) {
        p.takes.push(take.clone());
    }
    p.active_takes.insert(take.line.clone(), take.id.clone());
}

fn check_gain(gain_db: f32) -> Result<(), EditError> {
    if gain_db.is_finite() {
        Ok(())
    } else {
        Err(EditError::InvalidGain(gain_db))
    }
}

fn check_name(name: &str) -> Result<String, EditError> {
    let trimmed = name.trim();
    if trimmed.is_empty() {
        Err(EditError::EmptyName)
    } else {
        Ok(trimmed.to_string())
    }
}

fn check_source_range(source: &MediaSource, from_ms: Ms, duration_ms: Ms) -> Result<(), EditError> {
    if duration_ms == 0 {
        return Err(EditError::ZeroDuration);
    }
    let end_ms = from_ms.saturating_add(duration_ms);
    if end_ms > source.duration_ms {
        return Err(EditError::BeyondSource {
            file: source.id.clone(),
            end_ms,
            source_duration_ms: source.duration_ms,
        });
    }
    Ok(())
}

fn source_of<'a>(p: &'a Project, id: &SourceId) -> Result<&'a MediaSource, EditError> {
    p.sources
        .iter()
        .find(|s| &s.id == id)
        .ok_or_else(|| EditError::SourceNotFound(id.clone()))
}

fn layer_index(p: &Project, id: &LayerId) -> Result<usize, EditError> {
    p.layers
        .iter()
        .position(|l| &l.id == id)
        .ok_or_else(|| EditError::LayerNotFound(id.clone()))
}

fn clip_index(layer: &AudioLayer, id: &ClipId) -> Result<usize, EditError> {
    layer
        .clips
        .iter()
        .position(|c| &c.id == id)
        .ok_or_else(|| EditError::ClipNotFound {
            layer: layer.id.clone(),
            clip: id.clone(),
        })
}

fn take_index(p: &Project, id: &TakeId) -> Result<usize, EditError> {
    p.takes
        .iter()
        .position(|t| &t.id == id)
        .ok_or_else(|| EditError::TakeNotFound(id.clone()))
}

fn line_index(p: &Project, id: &LineId) -> Result<usize, EditError> {
    p.lines
        .iter()
        .position(|l| &l.id == id)
        .ok_or_else(|| EditError::LineNotFound(id.clone()))
}

fn character_index(p: &Project, id: &CharacterId) -> Result<usize, EditError> {
    p.characters
        .iter()
        .position(|c| &c.id == id)
        .ok_or_else(|| EditError::CharacterNotFound(id.clone()))
}

fn check_kind(p: &Project, kind: &LayerKind) -> Result<(), EditError> {
    if let LayerKind::Character { character } = kind {
        character_index(p, character)?;
    }
    Ok(())
}

/// Coloca o clipe na camada, recusando sobreposição e mantendo a ordem por início.
/// O clipe não pode estar na camada (remova antes).
fn place_clip(layer: &mut AudioLayer, clip: Clip) -> Result<(), EditError> {
    let start = clip.start_ms;
    let end = start.saturating_add(clip.duration_ms);
    if let Some(other) = layer
        .clips
        .iter()
        .find(|c| start < c.start_ms.saturating_add(c.duration_ms) && c.start_ms < end)
    {
        return Err(EditError::ClipOverlap {
            layer: layer.id.clone(),
            layer_name: layer.name.clone(),
            other: other.id.clone(),
        });
    }
    let at = layer.clips.partition_point(|c| c.start_ms <= start);
    layer.clips.insert(at, clip);
    Ok(())
}

fn check_line_times(p: &Project, start_ms: Ms, end_ms: Ms) -> Result<(), EditError> {
    if end_ms <= start_ms {
        return Err(EditError::LineEndsBeforeStart { start_ms, end_ms });
    }
    if end_ms > p.duration_ms {
        return Err(EditError::LineBeyondDuration {
            end_ms,
            duration_ms: p.duration_ms,
        });
    }
    Ok(())
}

fn sort_lines(p: &mut Project) {
    // Ordenação estável: falas com o mesmo início mantêm a ordem de criação.
    p.lines.sort_by_key(|l| l.start_ms);
}

/// Aplica uma edição sobre o projeto. Em caso de erro o projeto pode ter ficado
/// parcialmente alterado: o [`Editor`] sempre trabalha sobre uma cópia.
fn apply_edit(p: &mut Project, edit: Edit) -> Result<(), EditError> {
    match edit {
        Edit::SplitClip { layer, clip, at_ms } => {
            let new_id = ClipId::new(ids::next_clip_id(p));
            let li = layer_index(p, &layer)?;
            let l = &mut p.layers[li];
            let ci = clip_index(l, &clip)?;
            let c = &l.clips[ci];
            let end_ms = c.start_ms.saturating_add(c.duration_ms);
            if !(c.start_ms < at_ms && at_ms < end_ms) {
                return Err(EditError::SplitOutsideClip {
                    clip,
                    at_ms,
                    start_ms: c.start_ms,
                    end_ms,
                });
            }
            let left_len = at_ms - c.start_ms;
            let right = Clip {
                id: new_id,
                source: c.source.clone(),
                source_in_ms: c.source_in_ms + left_len,
                start_ms: at_ms,
                duration_ms: c.duration_ms - left_len,
                gain_db: c.gain_db,
                line: c.line.clone(),
            };
            l.clips[ci].duration_ms = left_len;
            l.clips.insert(ci + 1, right);
        }
        Edit::DeleteClip { layer, clip } => {
            let li = layer_index(p, &layer)?;
            let ci = clip_index(&p.layers[li], &clip)?;
            p.layers[li].clips.remove(ci);
        }
        Edit::MoveClip {
            layer,
            clip,
            to_layer,
            start_ms,
        } => {
            let from = layer_index(p, &layer)?;
            let ci = clip_index(&p.layers[from], &clip)?;
            let to = layer_index(p, &to_layer)?;
            let mut c = p.layers[from].clips.remove(ci);
            // RF-EDT-04: o início fica dentro de [0, duração da cena].
            c.start_ms = start_ms.min(p.duration_ms);
            place_clip(&mut p.layers[to], c)?;
        }
        Edit::TrimClip {
            layer,
            clip,
            source_in_ms,
            start_ms,
            duration_ms,
        } => {
            let li = layer_index(p, &layer)?;
            let ci = clip_index(&p.layers[li], &clip)?;
            let source = source_of(p, &p.layers[li].clips[ci].source)?.clone();
            check_source_range(&source, source_in_ms, duration_ms)?;
            let mut c = p.layers[li].clips.remove(ci);
            c.source_in_ms = source_in_ms;
            c.start_ms = start_ms;
            c.duration_ms = duration_ms;
            place_clip(&mut p.layers[li], c)?;
        }
        Edit::SetClipGain {
            layer,
            clip,
            gain_db,
        } => {
            check_gain(gain_db)?;
            let li = layer_index(p, &layer)?;
            let ci = clip_index(&p.layers[li], &clip)?;
            p.layers[li].clips[ci].gain_db = gain_db;
        }
        Edit::AddLayer { name, kind } => {
            let name = check_name(&name)?;
            check_kind(p, &kind)?;
            let id = LayerId::new(ids::next_layer_id(p));
            p.layers.push(AudioLayer {
                id,
                name,
                kind,
                volume_db: 0.0,
                muted: false,
                solo: false,
                effects: Default::default(),
                clips: Vec::new(),
            });
        }
        Edit::DeleteLayer { layer } => {
            let li = layer_index(p, &layer)?;
            p.layers.remove(li);
        }
        Edit::RenameLayer { layer, name } => {
            let name = check_name(&name)?;
            let li = layer_index(p, &layer)?;
            p.layers[li].name = name;
        }
        Edit::SetLayerKind { layer, kind } => {
            check_kind(p, &kind)?;
            let li = layer_index(p, &layer)?;
            p.layers[li].kind = kind;
        }
        Edit::SetLayerVolume { layer, volume_db } => {
            check_gain(volume_db)?;
            let li = layer_index(p, &layer)?;
            p.layers[li].volume_db = volume_db;
        }
        Edit::SetLayerMute { layer, muted } => {
            let li = layer_index(p, &layer)?;
            p.layers[li].muted = muted;
        }
        Edit::SetLayerSolo { layer, solo } => {
            let li = layer_index(p, &layer)?;
            p.layers[li].solo = solo;
        }
        Edit::SetLayerEffects { layer, effects } => {
            let li = layer_index(p, &layer)?;
            p.layers[li].effects = effects;
        }
        Edit::RenameProject { name } => {
            p.name = check_name(&name)?;
        }
        Edit::AddCharacter { name } => {
            let name = check_name(&name)?;
            let id = CharacterId::new(ids::character_id_for(p, &name));
            p.characters.push(Character { id, name });
        }
        Edit::RenameCharacter { character, name } => {
            let name = check_name(&name)?;
            let ci = character_index(p, &character)?;
            let antigo = std::mem::replace(&mut p.characters[ci].name, name.clone());
            for l in &mut p.layers {
                if matches!(&l.kind, LayerKind::Character { character: c } if c == &character)
                    && l.name == antigo
                {
                    l.name = name.clone();
                }
            }
        }
        Edit::DeleteCharacter { character } => {
            // Excluir personagem (pedido de 30/11/2026): as falas dele somem (e os takes
            // delas); o áudio da camada dele continua, como camada de áudio comum.
            let ci = character_index(p, &character)?;
            let name = p.characters[ci].name.clone();
            let falas: BTreeSet<LineId> = p
                .lines
                .iter()
                .filter(|l| l.character == character)
                .map(|l| l.id.clone())
                .collect();
            p.lines.retain(|l| !falas.contains(&l.id));
            p.takes.retain(|t| !falas.contains(&t.line));
            p.active_takes.retain(|l, _| !falas.contains(l));
            p.line_effects.retain(|l, _| !falas.contains(l));
            p.character_effects.remove(&character);
            for l in &mut p.layers {
                if matches!(&l.kind, LayerKind::Character { character: c } if c == &character) {
                    l.kind = LayerKind::Original;
                    l.name = format!("Áudio · {name}");
                    for c in &mut l.clips {
                        c.line = None;
                    }
                }
            }
            p.layers
                .retain(|l| !(l.name == format!("Áudio · {name}") && l.clips.is_empty()));
            p.characters.remove(ci);
        }
        Edit::SplitLine { line, at_ms } => {
            let li = line_index(p, &line)?;
            let l = p.lines[li].clone();
            if at_ms <= l.start_ms || at_ms >= l.end_ms {
                return Err(EditError::SplitOutsideLine);
            }
            p.takes.retain(|t| t.line != line);
            p.active_takes.remove(&line);
            p.lines[li].end_ms = at_ms;
            let nova = LineId::new(ids::next_line_id(p));
            if let Some(fx) = p.line_effects.get(&line).cloned() {
                p.line_effects.insert(nova.clone(), fx);
            }
            p.lines.push(Line {
                id: nova,
                character: l.character,
                start_ms: at_ms,
                end_ms: l.end_ms,
                text: String::new(),
            });
            sort_lines(p);
        }
        Edit::AddLayerFromSource { source, name } => {
            let fonte = p
                .sources
                .iter()
                .find(|s| s.id == source)
                .ok_or_else(|| EditError::SourceNotFound(source.clone()))?
                .clone();
            let duration = fonte.duration_ms.min(p.duration_ms.max(1));
            if duration == 0 {
                return Err(EditError::ZeroDuration);
            }
            let layer = LayerId::new(ids::next_layer_id(p));
            let clip = ClipId::new(ids::next_clip_id(p));
            p.layers.push(AudioLayer {
                id: layer,
                name: check_name(&name)?,
                kind: LayerKind::Background,
                volume_db: 0.0,
                muted: false,
                solo: false,
                effects: Default::default(),
                clips: vec![Clip {
                    id: clip,
                    source,
                    source_in_ms: 0,
                    start_ms: 0,
                    duration_ms: duration,
                    gain_db: 0.0,
                    line: None,
                }],
            });
        }
        Edit::DeleteSource { source } => {
            if !p.sources.iter().any(|s| s.id == source) {
                return Err(EditError::SourceNotFound(source));
            }
            if p.takes.iter().any(|t| t.source == source) {
                return Err(EditError::SourceUsedByTakes(source));
            }
            // tira todos os clipes desse arquivo; camada que só tinha ele some junto
            p.layers.retain_mut(|l| {
                let tinha = !l.clips.is_empty();
                l.clips.retain(|c| c.source != source);
                !(tinha && l.clips.is_empty())
            });
            p.sources.retain(|s| s.id != source);
        }
        Edit::AddLine {
            character,
            start_ms,
            end_ms,
            text,
        } => {
            character_index(p, &character)?;
            check_line_times(p, start_ms, end_ms)?;
            let id = LineId::new(ids::next_line_id(p));
            p.lines.push(Line {
                id,
                character,
                start_ms,
                end_ms,
                text,
            });
            sort_lines(p);
        }
        Edit::UpdateLine {
            line,
            character,
            start_ms,
            end_ms,
            text,
        } => {
            let li = line_index(p, &line)?;
            character_index(p, &character)?;
            check_line_times(p, start_ms, end_ms)?;
            let l = &mut p.lines[li];
            l.character = character;
            l.start_ms = start_ms;
            l.end_ms = end_ms;
            l.text = text;
            sort_lines(p);
        }
        Edit::DeleteLine { line } => {
            let li = line_index(p, &line)?;
            // takes só valem na rodada (RF-DUB-12): saem junto com a fala
            p.takes.retain(|t| t.line != line);
            p.lines.remove(li);
            p.active_takes.remove(&line);
            p.line_effects.remove(&line);
            for l in &mut p.layers {
                for c in &mut l.clips {
                    if c.line.as_ref() == Some(&line) {
                        c.line = None;
                    }
                }
            }
        }
        Edit::MoveTake { take, start_ms } => {
            let ti = take_index(p, &take)?;
            let t = &mut p.takes[ti];
            // RF-EDT-04: o início audível (posição + aparo) fica em [0, duração da cena].
            t.start_ms = start_ms.min(p.duration_ms.saturating_sub(t.trim_in_ms));
        }
        Edit::TrimTake {
            take,
            trim_in_ms,
            duration_ms,
        } => {
            let ti = take_index(p, &take)?;
            let source = source_of(p, &p.takes[ti].source)?;
            check_source_range(source, trim_in_ms, duration_ms)?;
            let t = &mut p.takes[ti];
            t.trim_in_ms = trim_in_ms;
            t.duration_ms = duration_ms;
        }
        Edit::SetTakeGain { take, gain_db } => {
            check_gain(gain_db)?;
            let ti = take_index(p, &take)?;
            p.takes[ti].gain_db = gain_db;
        }
        Edit::SetTakeEffects { take, effects } => {
            let ti = take_index(p, &take)?;
            p.takes[ti].effects = effects;
        }
        Edit::SetCharacterEffects { character, effects } => {
            character_index(p, &character)?;
            if effects.efeitos.is_empty() {
                p.character_effects.remove(&character);
            } else {
                p.character_effects.insert(character, effects);
            }
        }
        Edit::SetLineEffects { line, effects } => {
            line_index(p, &line)?;
            if effects.efeitos.is_empty() {
                p.line_effects.remove(&line);
            } else {
                p.line_effects.insert(line, effects);
            }
        }
        Edit::SetActiveTake { line, take } => {
            line_index(p, &line)?;
            let ti = take_index(p, &take)?;
            let take_line = &p.takes[ti].line;
            if take_line != &line {
                return Err(EditError::TakeFromOtherLine {
                    take,
                    line,
                    take_line: take_line.clone(),
                });
            }
            p.active_takes.insert(line, take);
        }
    }
    Ok(())
}
