//! Código da sala (RF-LAN-01): 6 caracteres de um alfabeto sem caracteres
//! ambíguos (sem `0`, `O`, `1`, `I` e `L`).

use crate::transport::random_u64;

/// Alfabeto do código da sala: 23 letras e 8 algarismos.
pub const ROOM_CODE_ALPHABET: &str = "ABCDEFGHJKMNPQRSTUVWXYZ23456789";

/// Tamanho do código da sala.
pub const ROOM_CODE_LEN: usize = 6;

/// Gera um código de sala aleatório (não criptográfico; serve para
/// distinguir salas na mesma rede, não para proteger o acesso).
pub fn room_code() -> String {
    let alphabet = ROOM_CODE_ALPHABET.as_bytes();
    let n = alphabet.len() as u64;
    // 31^6 cabe com folga em 64 bits.
    let mut x = random_u64();
    (0..ROOM_CODE_LEN)
        .map(|_| {
            let c = alphabet[(x % n) as usize] as char;
            x /= n;
            c
        })
        .collect()
}

/// Normaliza um código digitado (maiúsculas, sem espaços nem hífens) e
/// devolve `None` se não for um código válido.
pub fn normalize_room_code(input: &str) -> Option<String> {
    let code: String = input
        .chars()
        .filter(|c| !c.is_whitespace() && *c != '-')
        .flat_map(char::to_uppercase)
        .collect();
    let valid = code.chars().count() == ROOM_CODE_LEN
        && code.chars().all(|c| ROOM_CODE_ALPHABET.contains(c));
    valid.then_some(code)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rf_lan_01_codigo_da_sala_sem_ambiguos() {
        for c in ['0', 'O', '1', 'I', 'L'] {
            assert!(!ROOM_CODE_ALPHABET.contains(c), "{c} é ambíguo");
        }
        assert_eq!(ROOM_CODE_ALPHABET.len(), 31);
        let codes: std::collections::BTreeSet<String> = (0..200).map(|_| room_code()).collect();
        assert!(codes.len() > 190, "códigos variam: {}", codes.len());
        for code in &codes {
            assert_eq!(code.len(), ROOM_CODE_LEN);
            assert_eq!(normalize_room_code(code).as_deref(), Some(code.as_str()));
        }
    }

    #[test]
    fn rf_lan_02_codigo_digitado_e_normalizado() {
        assert_eq!(normalize_room_code(" k7m-2qx ").as_deref(), Some("K7M2QX"));
        assert_eq!(normalize_room_code("K7M2Q"), None);
        assert_eq!(
            normalize_room_code("K7M2Q0"),
            None,
            "0 não faz parte do alfabeto"
        );
    }
}
