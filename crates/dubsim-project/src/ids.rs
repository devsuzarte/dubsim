//! Geração determinística de identificadores novos (camadas, clipes, falas e
//! personagens). Os ids saem do próprio projeto: o mesmo projeto e a mesma edição
//! geram sempre o mesmo id, inclusive depois de salvar e reabrir.

use std::collections::BTreeSet;

use crate::model::Project;

/// Próximo id no formato `<prefixo>-<n>`, com `n` maior que qualquer número já usado
/// com esse prefixo e diferente de todos os ids existentes.
pub(crate) fn next_numbered<'a>(prefix: &str, existing: impl Iterator<Item = &'a str>) -> String {
    let existing: BTreeSet<&str> = existing.collect();
    let marker = format!("{prefix}-");
    let max = existing
        .iter()
        .filter_map(|id| id.strip_prefix(&marker))
        .filter_map(|n| n.parse::<u64>().ok())
        .max()
        .unwrap_or(0);
    let mut n = max.saturating_add(1);
    loop {
        let candidate = format!("{prefix}-{n}");
        if !existing.contains(candidate.as_str()) {
            return candidate;
        }
        n = n.saturating_add(1);
    }
}

pub(crate) fn next_layer_id(p: &Project) -> String {
    next_numbered("camada", p.layers.iter().map(|l| l.id.as_str()))
}

pub(crate) fn next_clip_id(p: &Project) -> String {
    next_numbered(
        "clipe",
        p.layers
            .iter()
            .flat_map(|l| l.clips.iter().map(|c| c.id.as_str())),
    )
}

pub(crate) fn next_line_id(p: &Project) -> String {
    next_numbered("fala", p.lines.iter().map(|l| l.id.as_str()))
}

/// Id de personagem a partir do nome: sem acentos, minúsculo, palavras ligadas por
/// hífen e único no projeto (`capita`, `capita-2`, ...).
pub(crate) fn character_id_for(p: &Project, name: &str) -> String {
    let base = slug(name);
    let taken: BTreeSet<&str> = p.characters.iter().map(|c| c.id.as_str()).collect();
    if !taken.contains(base.as_str()) {
        return base;
    }
    let mut n: u64 = 2;
    loop {
        let candidate = format!("{base}-{n}");
        if !taken.contains(candidate.as_str()) {
            return candidate;
        }
        n = n.saturating_add(1);
    }
}

/// Converte um nome em identificador: `"Capitã Ágata"` → `"capita-agata"`.
/// Nome sem letras nem números latinos vira `"personagem"`.
pub(crate) fn slug(name: &str) -> String {
    let mut out = String::new();
    let mut pending_dash = false;
    for ch in name.chars().flat_map(char::to_lowercase) {
        let mapped = fold_accent(ch);
        match mapped {
            Some(c) if c.is_ascii_alphanumeric() => {
                if pending_dash && !out.is_empty() {
                    out.push('-');
                }
                pending_dash = false;
                out.push(c);
            }
            Some(_) | None => pending_dash = true,
        }
    }
    if out.is_empty() {
        "personagem".to_string()
    } else {
        out
    }
}

/// Tira o acento das letras latinas mais comuns. Devolve o próprio caractere se já
/// for ASCII; `None` para o que não tem equivalente ASCII.
fn fold_accent(c: char) -> Option<char> {
    if c.is_ascii() {
        return Some(c);
    }
    let folded = match c {
        'à' | 'á' | 'â' | 'ã' | 'ä' | 'å' | 'ā' | 'ă' | 'ą' => 'a',
        'ç' | 'ć' | 'č' => 'c',
        'ď' | 'đ' => 'd',
        'è' | 'é' | 'ê' | 'ë' | 'ē' | 'ę' | 'ě' => 'e',
        'ì' | 'í' | 'î' | 'ï' | 'ī' => 'i',
        'ł' => 'l',
        'ñ' | 'ń' | 'ň' => 'n',
        'ò' | 'ó' | 'ô' | 'õ' | 'ö' | 'ø' | 'ō' | 'ő' => 'o',
        'ř' => 'r',
        'ś' | 'š' | 'ş' => 's',
        'ť' | 'ţ' => 't',
        'ù' | 'ú' | 'û' | 'ü' | 'ū' | 'ů' | 'ű' => 'u',
        'ý' | 'ÿ' => 'y',
        'ź' | 'ż' | 'ž' => 'z',
        _ => return None,
    };
    Some(folded)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rf_edt_14_slug_sem_acentos_minusculo() {
        assert_eq!(slug("Capitã"), "capita");
        assert_eq!(slug("  Dona Conceição  "), "dona-conceicao");
        assert_eq!(slug("Piloto #2"), "piloto-2");
        assert_eq!(slug("ÁRVORE--Ébria"), "arvore-ebria");
        assert_eq!(slug("狼"), "personagem");
    }

    #[test]
    fn rf_edt_12_ids_numerados_pulam_os_existentes() {
        let ids = ["camada-1", "camada-7", "outra", "camada-x"];
        assert_eq!(next_numbered("camada", ids.into_iter()), "camada-8");
        assert_eq!(next_numbered("clipe", std::iter::empty()), "clipe-1");
    }
}
