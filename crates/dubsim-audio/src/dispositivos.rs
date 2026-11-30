//! Lista de dispositivos de áudio (RF-AUD-01, RF-AUD-04). Os nomes dos campos serializados
//! seguem `Dispositivo`/`Dispositivos` de `apps/desktop/src/tipos/estudio.ts`.

use serde::{Deserialize, Serialize};

/// Um dispositivo de entrada ou saída.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub struct Device {
    /// Id estável do sistema (`cpal::DeviceId` em texto). É por ele que o microfone é
    /// aberto, nunca pelo "padrão" (V3).
    pub id: String,
    pub nome: String,
    /// É o dispositivo padrão do sistema neste momento.
    pub padrao: bool,
}

/// Entradas e saídas disponíveis.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Devices {
    pub entradas: Vec<Device>,
    pub saidas: Vec<Device>,
}

impl Devices {
    /// Ordena as listas (ordem estável para comparar listagens).
    pub fn normalizada(mut self) -> Self {
        self.entradas.sort();
        self.saidas.sort();
        self
    }

    pub fn tem_entrada(&self, id: &str) -> bool {
        self.entradas.iter().any(|d| d.id == id)
    }

    pub fn tem_saida(&self, id: &str) -> bool {
        self.saidas.iter().any(|d| d.id == id)
    }

    /// Houve mudança que a interface precisa saber (conectado, removido, renomeado ou
    /// mudança do padrão)?
    pub fn mudou(&self, outra: &Devices) -> bool {
        self != outra
    }
}

#[cfg(test)]
mod testes {
    use super::*;

    fn d(id: &str, nome: &str, padrao: bool) -> Device {
        Device {
            id: id.into(),
            nome: nome.into(),
            padrao,
        }
    }

    #[test]
    fn rf_aud_04_conexao_remocao_e_troca_de_padrao_contam_como_mudanca() {
        let a = Devices {
            entradas: vec![d("e1", "Microfone USB", true)],
            saidas: vec![d("s1", "Alto-falantes", true)],
        }
        .normalizada();
        let mut b = a.clone();
        assert!(!a.mudou(&b));
        b.entradas.push(d("e2", "Microfone USB", false));
        assert!(
            a.mudou(&b.clone().normalizada()),
            "mesmo nome, id diferente"
        );
        let mut c = a.clone();
        c.saidas[0].padrao = false;
        assert!(a.mudou(&c));
        assert!(a.tem_entrada("e1") && !a.tem_entrada("e2") && a.tem_saida("s1"));
    }

    #[test]
    fn devices_serializa_com_os_nomes_do_espelho_typescript() {
        let a = Devices {
            entradas: vec![d("e1", "Mic", true)],
            saidas: vec![],
        };
        let j = serde_json::to_string(&a).unwrap();
        assert_eq!(
            j,
            r#"{"entradas":[{"id":"e1","nome":"Mic","padrao":true}],"saidas":[]}"#
        );
    }
}
