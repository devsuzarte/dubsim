//! Validação básica de roteiro (base de RF-DUB-02).
//!
//! A validação não para no primeiro problema: devolve todos os erros encontrados,
//! na ordem do roteiro (personagens primeiro, depois falas), para que a interface
//! mostre de uma vez tudo o que precisa ser corrigido no pacote de cena.

use std::collections::BTreeSet;
use std::fmt;

use serde::{Deserialize, Serialize};

use crate::{CharacterId, LineId, Ms, Script};

/// Problema encontrado num roteiro. Cada variante identifica a fala ou o
/// personagem e o motivo; `Display` dá a mensagem em pt-BR.
///
/// Em JSON leva o campo `code` (snake_case, estável) e os dados do problema.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "code", rename_all = "snake_case")]
pub enum ScriptError {
    /// A fala termina antes ou no mesmo instante em que começa.
    LineEndsBeforeStart {
        line: LineId,
        start_ms: Ms,
        end_ms: Ms,
    },
    /// A fala termina depois do fim do vídeo (`duration_ms`).
    LineBeyondDuration {
        line: LineId,
        end_ms: Ms,
        duration_ms: Ms,
    },
    /// O personagem tem nome vazio (ou só espaços).
    CharacterWithoutName { character: CharacterId },
    /// A fala referencia um personagem que não está na lista da cena.
    UnknownCharacter {
        line: LineId,
        character: CharacterId,
    },
    /// Dois personagens com o mesmo identificador.
    DuplicateCharacterId { character: CharacterId },
    /// Duas falas com o mesmo identificador.
    DuplicateLineId { line: LineId },
}

impl ScriptError {
    /// Código estável do problema (snake_case), igual ao campo `code` do JSON.
    pub fn code(&self) -> &'static str {
        match self {
            ScriptError::LineEndsBeforeStart { .. } => "line_ends_before_start",
            ScriptError::LineBeyondDuration { .. } => "line_beyond_duration",
            ScriptError::CharacterWithoutName { .. } => "character_without_name",
            ScriptError::UnknownCharacter { .. } => "unknown_character",
            ScriptError::DuplicateCharacterId { .. } => "duplicate_character_id",
            ScriptError::DuplicateLineId { .. } => "duplicate_line_id",
        }
    }

    /// Fala envolvida no problema, se houver.
    pub fn line(&self) -> Option<&LineId> {
        match self {
            ScriptError::LineEndsBeforeStart { line, .. }
            | ScriptError::LineBeyondDuration { line, .. }
            | ScriptError::UnknownCharacter { line, .. }
            | ScriptError::DuplicateLineId { line } => Some(line),
            ScriptError::CharacterWithoutName { .. } | ScriptError::DuplicateCharacterId { .. } => {
                None
            }
        }
    }

    /// Personagem envolvido no problema, se houver.
    pub fn character(&self) -> Option<&CharacterId> {
        match self {
            ScriptError::CharacterWithoutName { character }
            | ScriptError::DuplicateCharacterId { character }
            | ScriptError::UnknownCharacter { character, .. } => Some(character),
            _ => None,
        }
    }
}

impl fmt::Display for ScriptError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            ScriptError::LineEndsBeforeStart {
                line,
                start_ms,
                end_ms,
            } => write!(
                f,
                "A fala «{line}» termina ({}) antes ou no mesmo instante em que começa ({}).",
                format_ms(*end_ms),
                format_ms(*start_ms)
            ),
            ScriptError::LineBeyondDuration {
                line,
                end_ms,
                duration_ms,
            } => write!(
                f,
                "A fala «{line}» termina em {}, depois do fim do vídeo ({}).",
                format_ms(*end_ms),
                format_ms(*duration_ms)
            ),
            ScriptError::CharacterWithoutName { character } => {
                write!(f, "O personagem «{character}» está sem nome.")
            }
            ScriptError::UnknownCharacter { line, character } => write!(
                f,
                "A fala «{line}» é do personagem «{character}», que não existe na cena."
            ),
            ScriptError::DuplicateCharacterId { character } => write!(
                f,
                "O identificador de personagem «{character}» aparece mais de uma vez."
            ),
            ScriptError::DuplicateLineId { line } => {
                write!(
                    f,
                    "O identificador de fala «{line}» aparece mais de uma vez."
                )
            }
        }
    }
}

impl std::error::Error for ScriptError {}

/// Formata milissegundos como `mm:ss,mmm` (por exemplo `00:04,500`).
pub fn format_ms(ms: Ms) -> String {
    let minutes = ms / 60_000;
    let seconds = (ms / 1_000) % 60;
    let millis = ms % 1_000;
    format!("{minutes:02}:{seconds:02},{millis:03}")
}

/// Valida o roteiro (base de RF-DUB-02). `Ok(())` se não houver problemas;
/// senão, todos os problemas encontrados.
pub fn validate_script(script: &Script) -> Result<(), Vec<ScriptError>> {
    let mut errors = Vec::new();

    let mut character_ids = BTreeSet::new();
    for character in &script.characters {
        if !character_ids.insert(&character.id) {
            errors.push(ScriptError::DuplicateCharacterId {
                character: character.id.clone(),
            });
        }
        if character.name.trim().is_empty() {
            errors.push(ScriptError::CharacterWithoutName {
                character: character.id.clone(),
            });
        }
    }

    let mut line_ids = BTreeSet::new();
    for line in &script.lines {
        if !line_ids.insert(&line.id) {
            errors.push(ScriptError::DuplicateLineId {
                line: line.id.clone(),
            });
        }
        if line.end_ms <= line.start_ms {
            errors.push(ScriptError::LineEndsBeforeStart {
                line: line.id.clone(),
                start_ms: line.start_ms,
                end_ms: line.end_ms,
            });
        }
        if line.end_ms > script.duration_ms {
            errors.push(ScriptError::LineBeyondDuration {
                line: line.id.clone(),
                end_ms: line.end_ms,
                duration_ms: script.duration_ms,
            });
        }
        if !character_ids.contains(&line.character) {
            errors.push(ScriptError::UnknownCharacter {
                line: line.id.clone(),
                character: line.character.clone(),
            });
        }
    }

    if errors.is_empty() {
        Ok(())
    } else {
        Err(errors)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Character, Line};

    fn base() -> Script {
        Script::demo()
    }

    #[test]
    fn rf_dub_02_roteiro_demo_e_valido() {
        assert_eq!(validate_script(&Script::demo()), Ok(()));
        assert_eq!(Script::demo().validate(), Ok(()));
    }

    #[test]
    fn rf_dub_02_fala_alem_do_fim_do_video() {
        let mut s = base();
        s.lines[3].end_ms = 31_000;
        let errs = validate_script(&s).unwrap_err();
        assert_eq!(
            errs,
            vec![ScriptError::LineBeyondDuration {
                line: LineId::new("f4"),
                end_ms: 31_000,
                duration_ms: 30_000
            }]
        );
        let msg = errs[0].to_string();
        assert!(msg.contains("f4"), "mensagem identifica a fala: {msg}");
        assert!(
            msg.contains("depois do fim do vídeo"),
            "mensagem traz o motivo: {msg}"
        );
        assert_eq!(errs[0].line(), Some(&LineId::new("f4")));
    }

    #[test]
    fn rf_dub_02_fala_terminando_no_fim_do_video_e_valida() {
        let mut s = base();
        s.lines[3].end_ms = s.duration_ms;
        assert_eq!(validate_script(&s), Ok(()));
    }

    #[test]
    fn rf_dub_02_fala_com_fim_antes_do_inicio() {
        let mut s = base();
        s.lines[0].end_ms = 1_000; // início 2_000
        let errs = validate_script(&s).unwrap_err();
        assert_eq!(errs.len(), 1);
        assert_eq!(errs[0].code(), "line_ends_before_start");
        let msg = errs[0].to_string();
        assert!(msg.contains("f1") && msg.contains("00:01,000") && msg.contains("00:02,000"));
    }

    #[test]
    fn rf_dub_02_fala_com_fim_igual_ao_inicio() {
        let mut s = base();
        s.lines[1].end_ms = s.lines[1].start_ms;
        let errs = validate_script(&s).unwrap_err();
        assert!(matches!(
            &errs[..],
            [ScriptError::LineEndsBeforeStart { line, .. }] if line.as_str() == "f2"
        ));
    }

    #[test]
    fn rf_dub_02_personagem_sem_nome() {
        let mut s = base();
        s.characters[1].name = "   ".into();
        let errs = validate_script(&s).unwrap_err();
        assert_eq!(
            errs,
            vec![ScriptError::CharacterWithoutName {
                character: CharacterId::new("piloto")
            }]
        );
        assert!(errs[0].to_string().contains("piloto"));
        assert!(errs[0].to_string().contains("sem nome"));
    }

    #[test]
    fn rf_dub_02_fala_de_personagem_inexistente() {
        let mut s = base();
        s.lines[2].character = CharacterId::new("fantasma");
        let errs = validate_script(&s).unwrap_err();
        assert_eq!(
            errs,
            vec![ScriptError::UnknownCharacter {
                line: LineId::new("f3"),
                character: CharacterId::new("fantasma")
            }]
        );
        assert!(errs[0].to_string().contains("não existe na cena"));
    }

    #[test]
    fn rf_dub_02_ids_duplicados() {
        let mut s = base();
        s.characters.push(Character {
            id: CharacterId::new("capita"),
            name: "Outra".into(),
        });
        s.lines.push(Line {
            id: LineId::new("f1"),
            character: CharacterId::new("piloto"),
            start_ms: 20_000,
            end_ms: 21_000,
            text: "Repetida".into(),
        });
        let errs = validate_script(&s).unwrap_err();
        assert_eq!(
            errs,
            vec![
                ScriptError::DuplicateCharacterId {
                    character: CharacterId::new("capita")
                },
                ScriptError::DuplicateLineId {
                    line: LineId::new("f1")
                },
            ]
        );
    }

    #[test]
    fn rf_dub_02_varios_erros_sao_todos_informados() {
        let mut s = base();
        s.characters[0].name.clear();
        s.lines[0].end_ms = 0;
        s.lines[3].end_ms = 40_000;
        let errs = validate_script(&s).unwrap_err();
        let codes: Vec<_> = errs.iter().map(ScriptError::code).collect();
        assert_eq!(
            codes,
            vec![
                "character_without_name",
                "line_ends_before_start",
                "line_beyond_duration"
            ]
        );
    }

    #[test]
    fn rf_dub_02_erro_serializa_com_codigo_estavel() {
        let e = ScriptError::LineBeyondDuration {
            line: LineId::new("f4"),
            end_ms: 31_000,
            duration_ms: 30_000,
        };
        let json = serde_json::to_value(&e).unwrap();
        assert_eq!(
            json,
            serde_json::json!({
                "code": "line_beyond_duration",
                "line": "f4",
                "end_ms": 31000,
                "duration_ms": 30000
            })
        );
        let back: ScriptError = serde_json::from_value(json).unwrap();
        assert_eq!(back, e);
    }

    #[test]
    fn formata_milissegundos() {
        assert_eq!(format_ms(0), "00:00,000");
        assert_eq!(format_ms(4_500), "00:04,500");
        assert_eq!(format_ms(61_005), "01:01,005");
    }
}
