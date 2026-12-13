//! Transporte (tocar, pausar, posicionar) e preenchimento do buffer de saída. Puro: o
//! backend `cpal` só chama [`Transporte::preencher`] no callback e converte o formato.
//!
//! Relógio mestre = quadros do mix entregues à saída (`cursor`), com a âncora do instante
//! previsto de reprodução de cada buffer ([`crate::relogio`]). Sem saída de áudio, o motor
//! usa [`Transporte::avancar`] com o relógio do sistema (relógio de reserva).

use std::sync::Arc;

use dubsim_domain::Ms;

use crate::relogio::{self, Ancora};
use crate::TAXA_PROJETO;

/// Estado do transporte. O mix é estéreo intercalado a [`TAXA_PROJETO`].
#[derive(Debug, Clone)]
pub struct Transporte {
    mix: Arc<Vec<f32>>,
    /// Próximo quadro do mix a entregar (fracionário quando a saída tem outra taxa).
    cursor: f64,
    tocando: bool,
    /// Quadro em que a reprodução para sozinha (`until_ms`).
    ate: Option<f64>,
    ancora: Option<Ancora>,
    /// Posição de onde a reprodução começou (evita o relógio "voltar" no primeiro buffer).
    inicio_ms: f64,
    /// Volume de escuta (0 a 2; 1 = sem mudança). Só o que sai no fone: não entra no mix,
    /// nos takes nem na exportação (pedido de 02/12/2026).
    volume: f32,
}

impl Default for Transporte {
    fn default() -> Self {
        Self::new()
    }
}

impl Transporte {
    pub fn new() -> Self {
        Self {
            mix: Arc::new(Vec::new()),
            cursor: 0.0,
            tocando: false,
            ate: None,
            ancora: None,
            inicio_ms: 0.0,
            volume: 1.0,
        }
    }

    /// Volume de escuta da saída (limitado a 0..=2).
    pub fn definir_volume(&mut self, volume: f32) {
        self.volume = if volume.is_finite() {
            volume.clamp(0.0, 2.0)
        } else {
            1.0
        };
    }

    pub fn volume(&self) -> f32 {
        self.volume
    }

    /// Troca o mix (mantém a posição e o estado de reprodução).
    pub fn carregar(&mut self, mix: Arc<Vec<f32>>) {
        self.mix = mix;
    }

    /// Quadros do mix carregado.
    pub fn quadros_mix(&self) -> usize {
        self.mix.len() / 2
    }

    fn ms(q: f64) -> f64 {
        relogio::quadros_para_ms(q, TAXA_PROJETO)
    }

    fn quadros(ms: f64) -> f64 {
        relogio::ms_para_quadros(ms, TAXA_PROJETO)
    }

    /// Fim da reprodução: `until_ms` ou, sem ele, o fim do mix.
    fn limite(&self) -> f64 {
        self.ate.unwrap_or(self.quadros_mix() as f64)
    }

    /// Começa a tocar em `de_ms` e para em `ate_ms` (ou no fim do mix). Depois do fim do
    /// mix e antes de `ate_ms` a saída é silêncio, mas o relógio continua.
    pub fn tocar(&mut self, de_ms: Ms, ate_ms: Option<Ms>) {
        self.cursor = Self::quadros(de_ms as f64);
        self.ate = ate_ms.map(|m| Self::quadros(m as f64));
        self.ancora = None;
        self.inicio_ms = de_ms as f64;
        self.tocando = self.cursor < self.limite();
    }

    /// Pausa na posição audível do instante `agora_ns`.
    pub fn pausar(&mut self, agora_ns: u64) {
        if self.tocando {
            let p = self.posicao_ms(agora_ns);
            self.cursor = Self::quadros(p);
        }
        self.tocando = false;
        self.ancora = None;
    }

    /// Vai para `ms`. Se estiver tocando, continua tocando de lá.
    pub fn posicionar(&mut self, ms: Ms) {
        self.cursor = Self::quadros(ms as f64);
        self.ancora = None;
        self.inicio_ms = ms as f64;
        if self.tocando && self.cursor >= self.limite() {
            self.tocando = false;
        }
    }

    pub fn tocando(&self) -> bool {
        self.tocando
    }

    /// Posição audível em ms no instante `agora_ns`.
    pub fn posicao_ms(&self, agora_ns: u64) -> f64 {
        let cursor_ms = Self::ms(self.cursor);
        if !self.tocando {
            return cursor_ms;
        }
        let p = relogio::posicao_ms(self.ancora, cursor_ms, true, agora_ns);
        p.max(self.inicio_ms).min(Self::ms(self.limite()))
    }

    /// Relógio de reserva (sem saída de áudio): avança `quadros` do mix sem tocar nada.
    pub fn avancar(&mut self, quadros: f64) {
        if !self.tocando {
            return;
        }
        self.ancora = None;
        self.cursor += quadros;
        self.inicio_ms = Self::ms(self.cursor);
        if self.cursor >= self.limite() {
            self.cursor = self.limite();
            self.tocando = false;
        }
    }

    /// Preenche um buffer de saída intercalado (`canais` canais a `taxa_saida`).
    /// `agora_ns` é o instante do callback e `atraso_ns` quanto falta para a primeira
    /// amostra do buffer soar (carimbo `playback − callback` do cpal).
    pub fn preencher(
        &mut self,
        saida: &mut [f32],
        canais: usize,
        taxa_saida: u32,
        agora_ns: u64,
        atraso_ns: u64,
    ) {
        let canais = canais.max(1);
        if !self.tocando {
            saida.fill(0.0);
            self.ancora = None;
            return;
        }
        self.ancora = Some(Ancora {
            pos_ms: Self::ms(self.cursor),
            instante_ns: agora_ns + atraso_ns,
        });
        let passo = TAXA_PROJETO as f64 / taxa_saida.max(1) as f64;
        let limite = self.limite();
        let total = self.quadros_mix();
        for quadro in saida.chunks_mut(canais) {
            if !self.tocando || self.cursor >= limite {
                if self.tocando {
                    self.tocando = false;
                    self.cursor = limite;
                }
                quadro.fill(0.0);
                continue;
            }
            let i = self.cursor.floor() as usize;
            let f = (self.cursor - i as f64) as f32;
            let (l, r) = if i < total {
                let j = (i + 1).min(total - 1);
                let (l0, r0) = (self.mix[i * 2], self.mix[i * 2 + 1]);
                let (l1, r1) = (self.mix[j * 2], self.mix[j * 2 + 1]);
                (l0 + (l1 - l0) * f, r0 + (r1 - r0) * f)
            } else {
                (0.0, 0.0)
            };
            let v = self.volume;
            let (l, r) = ((l * v).clamp(-1.0, 1.0), (r * v).clamp(-1.0, 1.0));
            if canais == 1 {
                quadro[0] = 0.5 * (l + r);
            } else {
                quadro[0] = l;
                quadro[1] = r;
                quadro[2..].fill(0.0);
            }
            self.cursor += passo;
        }
        if self.tocando && self.cursor >= limite {
            self.tocando = false;
            self.cursor = limite;
        }
    }
}

#[cfg(test)]
mod testes {
    use super::*;

    fn rampa(quadros: usize) -> Arc<Vec<f32>> {
        Arc::new(
            (0..quadros)
                .flat_map(|i| [i as f32 / quadros as f32, -(i as f32) / quadros as f32])
                .collect(),
        )
    }

    #[test]
    fn rnf_win_13_relogio_conta_quadros_entregues() {
        let mut t = Transporte::new();
        t.carregar(rampa(48_000));
        t.tocar(0, None);
        let mut buf = vec![0.0; 480 * 2];
        // 10 buffers de 10 ms, cada um soa 20 ms depois do callback
        for n in 0..10u64 {
            t.preencher(&mut buf, 2, 48_000, n * 10_000_000, 20_000_000);
        }
        // última âncora: posição 90 ms soa em 90 ms + 20 ms
        assert!((t.posicao_ms(110_000_000) - 90.0).abs() < 1e-6);
        assert!((t.posicao_ms(115_000_000) - 95.0).abs() < 1e-6);
        // a amostra entregue é a do mix
        assert!((buf[0] - 4320.0 / 48_000.0).abs() < 1e-6);
        assert!((buf[1] + 4320.0 / 48_000.0).abs() < 1e-6);
    }

    #[test]
    fn rnf_win_13_relogio_nao_volta_antes_do_ponto_de_partida() {
        let mut t = Transporte::new();
        t.carregar(rampa(48_000));
        t.tocar(500, None);
        let mut buf = vec![0.0; 960];
        t.preencher(&mut buf, 2, 48_000, 0, 30_000_000);
        // o primeiro buffer ainda não soou: posição fica em 500, não em 470
        assert_eq!(t.posicao_ms(0), 500.0);
    }

    #[test]
    fn rf_dub_05_seek_pausa_e_ate() {
        let mut t = Transporte::new();
        t.carregar(rampa(48_000));
        t.tocar(100, Some(120));
        assert!(t.tocando());
        let mut buf = vec![0.0; 2 * 2000];
        t.preencher(&mut buf, 2, 48_000, 0, 0);
        // 20 ms = 960 quadros; para sozinho em 120 ms e o resto é silêncio
        assert!(!t.tocando());
        assert_eq!(t.posicao_ms(1), 120.0);
        assert!(buf[2 * 959].abs() > 0.0);
        assert!(buf[2 * 960..].iter().all(|&x| x == 0.0));
        t.posicionar(700);
        assert_eq!(t.posicao_ms(0), 700.0);
        t.tocar(200, None);
        t.preencher(&mut buf, 2, 48_000, 0, 0);
        // pausa na posição audível
        t.pausar(10_000_000);
        assert!((t.posicao_ms(99_000_000) - 210.0).abs() < 1e-6);
        assert!(!t.tocando());
    }

    #[test]
    fn rf_aud_01_saida_mono_e_44k1_e_multicanal() {
        let mut t = Transporte::new();
        t.carregar(Arc::new([0.5, 0.1].repeat(48_000)));
        t.tocar(0, None);
        let mut mono = vec![0.0; 441];
        t.preencher(&mut mono, 1, 44_100, 0, 0);
        assert!((mono[10] - 0.3).abs() < 1e-6);
        // 441 quadros a 44,1 kHz = 10 ms
        assert!((t.posicao_ms(0) - 0.0).abs() < 1e-9);
        assert!((relogio::quadros_para_ms(t.cursor, 48_000) - 10.0).abs() < 1e-6);
        let mut seis = vec![9.0; 6 * 4];
        t.preencher(&mut seis, 6, 48_000, 0, 0);
        assert_eq!(&seis[0..6], &[0.5, 0.1, 0.0, 0.0, 0.0, 0.0]);
    }

    #[test]
    fn rf_aud_04_relogio_de_reserva_sem_saida() {
        let mut t = Transporte::new();
        t.carregar(rampa(4_800));
        t.tocar(0, Some(200));
        t.avancar(4_800.0);
        assert_eq!(t.posicao_ms(0), 100.0);
        assert!(t.tocando(), "até 200 ms continua (silêncio depois do mix)");
        t.avancar(9_600.0);
        assert!(!t.tocando());
        assert_eq!(t.posicao_ms(0), 200.0);
    }

    #[test]
    fn volume_de_escuta_muda_so_a_saida() {
        let mut t = Transporte::new();
        t.carregar(Arc::new(vec![0.5; 2 * 480]));
        t.definir_volume(0.5);
        t.tocar(0, None);
        let mut saida = vec![0.0f32; 2 * 4];
        t.preencher(&mut saida, 2, TAXA_PROJETO, 0, 0);
        assert!(saida.iter().all(|&x| (x - 0.25).abs() < 1e-6));
        t.definir_volume(f32::NAN);
        assert_eq!(t.volume(), 1.0);
        t.definir_volume(9.0);
        assert_eq!(t.volume(), 2.0);
    }
}
