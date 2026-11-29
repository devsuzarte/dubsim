//! Comparação entre duas listagens de dispositivos (pura, testável sem hardware).

use std::collections::BTreeMap;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Direcao {
    Entrada,
    Saida,
}

impl Direcao {
    pub fn rotulo(self) -> &'static str {
        match self {
            Direcao::Entrada => "entrada",
            Direcao::Saida => "saída",
        }
    }
}

/// Listagem: (direção, id estável do sistema) -> nome amigável.
pub type Listagem = BTreeMap<(Direcao, String), String>;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Mudanca {
    Conectado {
        direcao: Direcao,
        id: String,
        nome: String,
    },
    Removido {
        direcao: Direcao,
        id: String,
        nome: String,
    },
}

/// Mudanças de `anterior` para `atual`: removidos primeiro, depois conectados.
pub fn diferenca(anterior: &Listagem, atual: &Listagem) -> Vec<Mudanca> {
    let mut v = Vec::new();
    for ((dir, id), nome) in anterior {
        if !atual.contains_key(&(*dir, id.clone())) {
            v.push(Mudanca::Removido {
                direcao: *dir,
                id: id.clone(),
                nome: nome.clone(),
            });
        }
    }
    for ((dir, id), nome) in atual {
        if !anterior.contains_key(&(*dir, id.clone())) {
            v.push(Mudanca::Conectado {
                direcao: *dir,
                id: id.clone(),
                nome: nome.clone(),
            });
        }
    }
    v
}

#[cfg(test)]
mod testes {
    use super::*;

    fn lst(itens: &[(Direcao, &str, &str)]) -> Listagem {
        itens
            .iter()
            .map(|(d, id, n)| ((*d, id.to_string()), n.to_string()))
            .collect()
    }

    #[test]
    fn rf_aud_04_microfone_conectado_aparece_como_conectado() {
        let a = lst(&[(Direcao::Saida, "s1", "Alto-falantes")]);
        let b = lst(&[
            (Direcao::Saida, "s1", "Alto-falantes"),
            (Direcao::Entrada, "e9", "Microfone USB"),
        ]);
        assert_eq!(
            diferenca(&a, &b),
            vec![Mudanca::Conectado {
                direcao: Direcao::Entrada,
                id: "e9".into(),
                nome: "Microfone USB".into()
            }]
        );
    }

    #[test]
    fn rf_aud_04_headset_removido_some_nas_duas_direcoes() {
        let a = lst(&[
            (Direcao::Entrada, "e1", "Headset"),
            (Direcao::Saida, "s1", "Headset"),
            (Direcao::Saida, "s2", "Alto-falantes"),
        ]);
        let b = lst(&[(Direcao::Saida, "s2", "Alto-falantes")]);
        let d = diferenca(&a, &b);
        assert_eq!(d.len(), 2);
        assert!(d.iter().all(|m| matches!(m, Mudanca::Removido { .. })));
    }

    #[test]
    fn rf_aud_04_mesmo_nome_com_id_diferente_conta_como_troca() {
        // Dois microfones iguais: o id distingue
        let a = lst(&[(Direcao::Entrada, "e1", "Microfone USB")]);
        let b = lst(&[(Direcao::Entrada, "e2", "Microfone USB")]);
        assert_eq!(diferenca(&a, &b).len(), 2);
        assert!(diferenca(&a, &a).is_empty());
    }
}
