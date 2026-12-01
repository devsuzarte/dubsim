//! Projeto de exemplo compartilhado pelos testes de integração.
#![allow(dead_code)]

use dubsim_domain::{Character, CharacterId, Line, LineId, Ms, ParticipantId, TakeId};
use dubsim_project::*;

pub const CENA_MS: Ms = 30_000;

pub fn video() -> VideoRef {
    VideoRef {
        file: "video.mp4".into(),
        duration_ms: CENA_MS,
        width: 1280,
        height: 720,
        fps_num: 24,
        fps_den: 1,
    }
}

pub fn fonte(id: &str, duration_ms: Ms) -> MediaSource {
    MediaSource {
        id: SourceId::new(id),
        file: format!("audio/{id}.wav"),
        duration_ms,
        sample_rate: 48_000,
        channels: 2,
    }
}

/// Projeto importado (só "Áudio original").
pub fn importado() -> Project {
    Project::from_import(
        ProjectId::new("ponte"),
        "Ponte de comando".into(),
        video(),
        fonte("original", CENA_MS),
    )
}

/// Projeto com Capitã e Piloto, camada "Capitã" com a voz separada e camada de fundo.
///
/// - camada-1 Original: clipe-1 de 0 a 30 s.
/// - camada-2 Character(capita): clipe-2 de 2 000 a 4 500 (source_in 2 000).
/// - camada-3 Background: clipe-3 de 0 a 30 s do arquivo "fundo".
/// - fala-1 capita 2 000–4 500; fala-2 piloto 5 000–6 500; fala-3 capita 8 000–11 000.
pub fn cena() -> Project {
    let mut p = importado();
    p.sources.push(fonte("fundo", CENA_MS));
    p.characters = vec![
        Character {
            id: CharacterId::new("capita"),
            name: "Capitã".into(),
        },
        Character {
            id: CharacterId::new("piloto"),
            name: "Piloto".into(),
        },
    ];
    p.lines = vec![
        linha("fala-1", "capita", 2_000, 4_500),
        linha("fala-2", "piloto", 5_000, 6_500),
        linha("fala-3", "capita", 8_000, 11_000),
    ];
    p.layers.push(AudioLayer {
        id: LayerId::new("camada-2"),
        name: "Capitã".into(),
        kind: LayerKind::Character {
            character: CharacterId::new("capita"),
        },
        volume_db: -3.0,
        muted: false,
        solo: false,
        effects: Default::default(),
        clips: vec![Clip {
            id: ClipId::new("clipe-2"),
            source: SourceId::new("original"),
            source_in_ms: 2_000,
            start_ms: 2_000,
            duration_ms: 2_500,
            gain_db: 1.0,
            line: None,
        }],
    });
    p.layers.push(AudioLayer {
        id: LayerId::new("camada-3"),
        name: "Fundo".into(),
        kind: LayerKind::Background,
        volume_db: 0.0,
        muted: false,
        solo: false,
        effects: Default::default(),
        clips: vec![Clip {
            id: ClipId::new("clipe-3"),
            source: SourceId::new("fundo"),
            source_in_ms: 0,
            start_ms: 0,
            duration_ms: CENA_MS,
            gain_db: 0.0,
            line: None,
        }],
    });
    p
}

pub fn linha(id: &str, ch: &str, s: Ms, e: Ms) -> Line {
    Line {
        id: LineId::new(id),
        character: CharacterId::new(ch),
        start_ms: s,
        end_ms: e,
        text: format!("texto de {id}"),
    }
}

/// Take de `dur` ms gravado com 3 s de pré-roll (arquivo de `dur + 4000` ms).
pub fn take(id: &str, line: &str, start_ms: Ms, dur: Ms) -> (Take, MediaSource) {
    let src = fonte(&format!("arq-{id}"), dur + 4_000);
    (
        Take {
            id: TakeId::new(id),
            line: LineId::new(line),
            participant: ParticipantId::new("jogador-1"),
            source: src.id.clone(),
            start_ms,
            trim_in_ms: 0,
            duration_ms: dur,
            gain_db: 0.0,
            effects: Default::default(),
            score: None,
        },
        src,
    )
}

pub fn lid(s: &str) -> LayerId {
    LayerId::new(s)
}
pub fn cid(s: &str) -> ClipId {
    ClipId::new(s)
}
pub fn tid(s: &str) -> TakeId {
    TakeId::new(s)
}
pub fn fid(s: &str) -> LineId {
    LineId::new(s)
}
pub fn pid(s: &str) -> CharacterId {
    CharacterId::new(s)
}

pub fn camada<'a>(p: &'a Project, id: &str) -> &'a AudioLayer {
    p.layers.iter().find(|l| l.id.as_str() == id).unwrap()
}
