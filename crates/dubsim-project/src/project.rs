//! Criação a partir de MP4 importado (RF-EDT-10), conversão para o roteiro do núcleo
//! de sessão e validação do projeto (RF-DUB-02, RF-DUB-11).

use std::collections::BTreeSet;

use dubsim_domain::{format_ms, CharacterId, LineId, Ms, SceneId, Script, ScriptError, TakeId};
use thiserror::Error;

use crate::model::{
    AudioLayer, Clip, ClipId, LayerId, LayerKind, MediaSource, Project, ProjectId, SourceId,
    VideoRef, FORMAT_VERSION,
};

/// Nome da camada criada na importação (RF-EDT-01, RF-EDT-10).
pub const ORIGINAL_LAYER_NAME: &str = "Áudio original";

/// Problema que impede usar o projeto no Estúdio. `Display` é a mensagem em
/// português pronta para a interface.
#[derive(Debug, Clone, PartialEq, Error)]
pub enum ProjectError {
    /// Problema do roteiro (falas e personagens), RF-DUB-02.
    #[error("{0}")]
    Script(ScriptError),
    #[error("A cena ainda não tem personagens: crie ao menos um personagem no editor.")]
    NoCharacters,
    #[error("A cena ainda não tem falas: é preciso marcar ao menos uma fala.")]
    NoLines,
    #[error("O identificador de camada «{0}» aparece mais de uma vez.")]
    DuplicateLayerId(LayerId),
    #[error("O identificador de clipe «{0}» aparece mais de uma vez.")]
    DuplicateClipId(ClipId),
    #[error("O identificador de arquivo de áudio «{0}» aparece mais de uma vez.")]
    DuplicateSourceId(SourceId),
    #[error("O identificador de take «{0}» aparece mais de uma vez.")]
    DuplicateTakeId(TakeId),
    #[error("A camada «{layer}» é do personagem «{character}», que não existe na cena.")]
    LayerUnknownCharacter {
        layer: LayerId,
        character: CharacterId,
    },
    #[error(
        "O clipe «{clip}» da camada «{layer}» usa o arquivo «{file}», que não está no projeto."
    )]
    ClipUnknownSource {
        layer: LayerId,
        clip: ClipId,
        file: SourceId,
    },
    #[error("O clipe «{clip}» da camada «{layer}» está com duração zero.")]
    ClipEmpty { layer: LayerId, clip: ClipId },
    #[error(
        "O clipe «{clip}» da camada «{layer}» vai até {} do arquivo, que só tem {}.",
        format_ms(*end_ms), format_ms(*source_duration_ms)
    )]
    ClipBeyondSource {
        layer: LayerId,
        clip: ClipId,
        end_ms: Ms,
        source_duration_ms: Ms,
    },
    #[error("Na camada «{layer}», o clipe «{second}» começa antes do fim do clipe «{first}».")]
    ClipsOverlap {
        layer: LayerId,
        first: ClipId,
        second: ClipId,
    },
    #[error("O take «{take}» é da fala «{line}», que não existe no projeto.")]
    TakeUnknownLine { take: TakeId, line: LineId },
    #[error("O take «{take}» usa o arquivo «{file}», que não está no projeto.")]
    TakeUnknownSource { take: TakeId, file: SourceId },
    #[error(
        "O take «{take}» vai até {} do arquivo, que só tem {} (ou está com duração zero).",
        format_ms(*end_ms), format_ms(*source_duration_ms)
    )]
    TakeBeyondSource {
        take: TakeId,
        end_ms: Ms,
        source_duration_ms: Ms,
    },
    #[error("O take ativo «{take}» da fala «{line}» não existe ou é de outra fala.")]
    InvalidActiveTake { line: LineId, take: TakeId },
}

impl Project {
    /// Projeto novo a partir de MP4 importado (RF-EDT-10): uma camada "Áudio original"
    /// ([`LayerKind::Original`]) com um clipe do arquivo inteiro; sem personagens nem
    /// falas. A duração da cena é a do vídeo.
    pub fn from_import(
        id: ProjectId,
        name: String,
        video: VideoRef,
        original: MediaSource,
    ) -> Self {
        let clip = Clip {
            id: ClipId::new("clipe-1"),
            source: original.id.clone(),
            source_in_ms: 0,
            start_ms: 0,
            duration_ms: original.duration_ms,
            gain_db: 0.0,
            line: None,
        };
        let layer = AudioLayer {
            id: LayerId::new("camada-1"),
            name: ORIGINAL_LAYER_NAME.to_string(),
            kind: LayerKind::Original,
            volume_db: 0.0,
            muted: false,
            solo: false,
            effects: Default::default(),
            clips: vec![clip],
        };
        Project {
            format_version: FORMAT_VERSION,
            id,
            name,
            duration_ms: video.duration_ms,
            video: Some(video),
            sources: vec![original],
            layers: vec![layer],
            characters: Vec::new(),
            lines: Vec::new(),
            takes: Vec::new(),
            active_takes: Default::default(),
            character_effects: Default::default(),
            line_effects: Default::default(),
        }
    }

    /// Roteiro para o núcleo de sessão: cena = id do projeto, versão "1".
    /// Revisão do conteúdo da cena (RF-LAN-14): muda quando vídeo, áudio, camadas,
    /// personagens ou falas mudam; não muda com o nome, os takes nem o salvamento. O id
    /// da cena (`self.id`) fica o mesmo depois de editada e de exportada em `.dub`.
    /// FNV-1a de 64 bits sobre o JSON desses campos (igual em todo PC e compilação).
    pub fn revision(&self) -> String {
        let mut conteudo = serde_json::json!({
            "duration_ms": self.duration_ms,
            "video": self.video,
            "sources": self.sources,
            "layers": self.layers,
            "characters": self.characters,
            "lines": self.lines,
        });
        // efeitos das faixas F e das falas: só entram quando existem, para a revisão das
        // cenas antigas continuar a mesma
        if !self.character_effects.is_empty() {
            conteudo["character_effects"] = serde_json::json!(self.character_effects);
        }
        if !self.line_effects.is_empty() {
            conteudo["line_effects"] = serde_json::json!(self.line_effects);
        }
        let bytes = serde_json::to_vec(&conteudo).unwrap_or_default();
        let mut h: u64 = 0xcbf2_9ce4_8422_2325;
        for b in bytes {
            h ^= u64::from(b);
            h = h.wrapping_mul(0x0000_0100_0000_01b3);
        }
        format!("{h:016x}")
    }

    pub fn to_script(&self) -> Script {
        Script {
            scene: SceneId::new(self.id.as_str()),
            version: self.revision(),
            name: self.name.clone(),
            duration_ms: self.duration_ms,
            characters: self.characters.clone(),
            lines: self.lines.clone(),
        }
    }

    /// Valida o projeto para o Estúdio: roteiro (RF-DUB-02), ao menos um personagem
    /// com uma fala (RF-DUB-11), clipes e takes apontando para arquivos existentes e
    /// dentro deles, clipes sem sobreposição e takes ativos coerentes. Devolve todos
    /// os problemas encontrados.
    pub fn validate(&self) -> Result<(), Vec<ProjectError>> {
        let mut errors = Vec::new();

        if self.characters.is_empty() {
            errors.push(ProjectError::NoCharacters);
        }
        if self.lines.is_empty() {
            errors.push(ProjectError::NoLines);
        }
        if let Err(script_errors) = self.to_script().validate() {
            errors.extend(script_errors.into_iter().map(ProjectError::Script));
        }

        let mut source_ids = BTreeSet::new();
        for s in &self.sources {
            if !source_ids.insert(&s.id) {
                errors.push(ProjectError::DuplicateSourceId(s.id.clone()));
            }
        }
        let source = |id: &SourceId| self.sources.iter().find(|s| &s.id == id);
        let character_exists = |id: &CharacterId| self.characters.iter().any(|c| &c.id == id);

        let mut layer_ids = BTreeSet::new();
        let mut clip_ids = BTreeSet::new();
        for layer in &self.layers {
            if !layer_ids.insert(&layer.id) {
                errors.push(ProjectError::DuplicateLayerId(layer.id.clone()));
            }
            if let LayerKind::Character { character } = &layer.kind {
                if !character_exists(character) {
                    errors.push(ProjectError::LayerUnknownCharacter {
                        layer: layer.id.clone(),
                        character: character.clone(),
                    });
                }
            }
            let mut previous: Option<&Clip> = None;
            for clip in &layer.clips {
                if !clip_ids.insert(&clip.id) {
                    errors.push(ProjectError::DuplicateClipId(clip.id.clone()));
                }
                if clip.duration_ms == 0 {
                    errors.push(ProjectError::ClipEmpty {
                        layer: layer.id.clone(),
                        clip: clip.id.clone(),
                    });
                }
                match source(&clip.source) {
                    None => errors.push(ProjectError::ClipUnknownSource {
                        layer: layer.id.clone(),
                        clip: clip.id.clone(),
                        file: clip.source.clone(),
                    }),
                    Some(s) => {
                        let end_ms = clip.source_in_ms.saturating_add(clip.duration_ms);
                        if end_ms > s.duration_ms {
                            errors.push(ProjectError::ClipBeyondSource {
                                layer: layer.id.clone(),
                                clip: clip.id.clone(),
                                end_ms,
                                source_duration_ms: s.duration_ms,
                            });
                        }
                    }
                }
                if let Some(prev) = previous {
                    if clip.start_ms < prev.start_ms.saturating_add(prev.duration_ms) {
                        errors.push(ProjectError::ClipsOverlap {
                            layer: layer.id.clone(),
                            first: prev.id.clone(),
                            second: clip.id.clone(),
                        });
                    }
                }
                previous = Some(clip);
            }
        }

        let mut take_ids = BTreeSet::new();
        for take in &self.takes {
            if !take_ids.insert(&take.id) {
                errors.push(ProjectError::DuplicateTakeId(take.id.clone()));
            }
            if !self.lines.iter().any(|l| l.id == take.line) {
                errors.push(ProjectError::TakeUnknownLine {
                    take: take.id.clone(),
                    line: take.line.clone(),
                });
            }
            match source(&take.source) {
                None => errors.push(ProjectError::TakeUnknownSource {
                    take: take.id.clone(),
                    file: take.source.clone(),
                }),
                Some(s) => {
                    let end_ms = take.trim_in_ms.saturating_add(take.duration_ms);
                    if take.duration_ms == 0 || end_ms > s.duration_ms {
                        errors.push(ProjectError::TakeBeyondSource {
                            take: take.id.clone(),
                            end_ms,
                            source_duration_ms: s.duration_ms,
                        });
                    }
                }
            }
        }

        for (line, take) in &self.active_takes {
            let ok = self.lines.iter().any(|l| &l.id == line)
                && self.takes.iter().any(|t| &t.id == take && &t.line == line);
            if !ok {
                errors.push(ProjectError::InvalidActiveTake {
                    line: line.clone(),
                    take: take.clone(),
                });
            }
        }

        if errors.is_empty() {
            Ok(())
        } else {
            Err(errors)
        }
    }
}
