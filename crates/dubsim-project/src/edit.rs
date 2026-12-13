//! CONTRATO: edições que a interface pede ao editor (RF-EDT-*). Cada edição é
//! desfazível (RF-EDT-07). JSON com `type` em snake_case, espelhado em
//! `apps/desktop/src/tipos/projeto.ts` (`Edicao`).

use dubsim_domain::{CharacterId, LineId, Ms, TakeId};
use dubsim_effects::CadeiaConfig;
use serde::{Deserialize, Serialize};

use crate::model::{ClipId, LayerId, LayerKind, SourceId};

/// CONTRATO: edição do projeto.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum Edit {
    /// Divide o clipe em dois no ponto `at_ms` da timeline (RF-EDT-11).
    SplitClip {
        layer: LayerId,
        clip: ClipId,
        at_ms: Ms,
    },
    /// Remove o clipe da camada; o arquivo de origem continua no projeto (RF-EDT-13).
    DeleteClip {
        layer: LayerId,
        clip: ClipId,
    },
    /// Move o clipe no tempo e/ou para outra camada (separar vozes, RF-EDT-12).
    /// Limitado a [0, duração da cena]; recusado se sobrepor outro clipe.
    MoveClip {
        layer: LayerId,
        clip: ClipId,
        to_layer: LayerId,
        start_ms: Ms,
    },
    /// Apara sem destruir (RF-EDT-05): limitado ao tamanho do arquivo de origem.
    TrimClip {
        layer: LayerId,
        clip: ClipId,
        source_in_ms: Ms,
        start_ms: Ms,
        duration_ms: Ms,
    },
    SetClipGain {
        layer: LayerId,
        clip: ClipId,
        gain_db: f32,
    },
    /// Cria camada vazia; o id é gerado pelo editor e devolvido no projeto.
    AddLayer {
        name: String,
        kind: LayerKind,
    },
    /// Exclui a camada e seus clipes (RF-EDT-13). A camada do vídeo não existe aqui.
    DeleteLayer {
        layer: LayerId,
    },
    RenameLayer {
        layer: LayerId,
        name: String,
    },
    SetLayerKind {
        layer: LayerId,
        kind: LayerKind,
    },
    SetLayerVolume {
        layer: LayerId,
        volume_db: f32,
    },
    SetLayerMute {
        layer: LayerId,
        muted: bool,
    },
    SetLayerSolo {
        layer: LayerId,
        solo: bool,
    },
    SetLayerEffects {
        layer: LayerId,
        effects: CadeiaConfig,
    },
    /// Renomeia a cena (nome mostrado na biblioteca).
    RenameProject {
        name: String,
    },
    /// Cria personagem; o id é derivado do nome (sem acentos, minúsculo, único).
    AddCharacter {
        name: String,
    },
    RenameCharacter {
        character: CharacterId,
        name: String,
    },
    /// Recusada se o personagem ainda tiver falas.
    DeleteCharacter {
        character: CharacterId,
    },
    /// Divide a fala em duas no ponto `at_ms` (tesoura sobre a fala); a segunda parte
    /// fica sem texto. Os takes da fala saem.
    SplitLine {
        line: LineId,
        at_ms: Ms,
    },
    /// Nova camada de fundo (A) com o arquivo de áudio inteiro (mídia do projeto).
    AddLayerFromSource {
        source: SourceId,
        name: String,
    },
    /// Exclui o arquivo de áudio e todos os clipes dele; camada que ficar vazia sai.
    DeleteSource {
        source: SourceId,
    },
    /// Marca uma fala (RF-EDT-14); o id é gerado.
    AddLine {
        character: CharacterId,
        start_ms: Ms,
        end_ms: Ms,
        text: String,
    },
    UpdateLine {
        line: LineId,
        character: CharacterId,
        start_ms: Ms,
        end_ms: Ms,
        text: String,
    },
    /// Recusada se a fala tiver takes.
    DeleteLine {
        line: LineId,
    },
    /// Move o take (RF-EDT-04), limitado à cena.
    MoveTake {
        take: TakeId,
        start_ms: Ms,
    },
    TrimTake {
        take: TakeId,
        trim_in_ms: Ms,
        duration_ms: Ms,
    },
    SetTakeGain {
        take: TakeId,
        gain_db: f32,
    },
    SetTakeEffects {
        take: TakeId,
        effects: CadeiaConfig,
    },
    /// Efeitos de voz da faixa F do personagem (valem para as gravações das falas dele).
    /// Cadeia vazia remove.
    SetCharacterEffects {
        character: CharacterId,
        effects: CadeiaConfig,
    },
    /// Efeitos de voz de uma fala (somados aos do personagem). Cadeia vazia remove.
    SetLineEffects {
        line: LineId,
        effects: CadeiaConfig,
    },
    /// Escolhe o take ativo da fala (RF-EDT-03).
    SetActiveTake {
        line: LineId,
        take: TakeId,
    },
}
