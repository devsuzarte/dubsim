//! Motor de áudio com `cpal` (contratos-mvp §3.3): reprodução do mix com relógio mestre,
//! gravação por participante, medidor, vigia de dispositivos.
//!
//! Threads:
//! - **dispositivos**: dona do `cpal::Host` e de todos os `cpal::Stream` (que não são `Send`
//!   em todas as plataformas). Recebe comandos por canal e, a cada 1 s, lista os
//!   dispositivos, emite [`EngineEvent::DevicesChanged`] e reabre o que voltou.
//! - **relógio**: emite [`EngineEvent::Clock`] ~30 vezes por segundo enquanto toca (e uma
//!   vez a cada mudança quando parado). Sem saída de áudio funcionando, avança o
//!   transporte pelo relógio do sistema (relógio de reserva), para a cena e a gravação
//!   seguirem mesmo sem som.
//! - **gravador** (uma por participante): mede o nível e grava em [`crate::WavRecorder`].
//!
//! Callbacks do `cpal`: a saída trava o [`Transporte`] por poucos microssegundos para
//! preencher o buffer (como na V1); a entrada converte para mono `f32` e envia o bloco ao
//! gravador por canal sem bloquear (bloco descartado se o canal estiver cheio, com aviso).
//!
//! Regras de dispositivo:
//! - Microfone sempre aberto pelo id ([`AudioEngine::set_input`]); `None` = o microfone
//!   padrão do sistema **naquele momento**, resolvido para o id dele (V3: fluxos abertos
//!   pelo "padrão" são redirecionados pelo Windows).
//! - Saída `None` = saída padrão do sistema (acompanhar a troca do padrão é desejável).
//! - Formato: o motor tenta abrir o dispositivo a 48 kHz, se ele anunciar essa taxa; senão
//!   usa a configuração padrão e reamostra (saída: interpolação no transporte; entrada:
//!   [`crate::reamostragem::Reamostrador`]). A entrada vira mono pela média dos canais.
//! - Erros de dispositivo viram [`EngineEvent::Error`]; nada entra em pânico.

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicI64, AtomicU64, Ordering};
use std::sync::mpsc::{self, Receiver, RecvTimeoutError, Sender, SyncSender, TrySendError};
use std::sync::{Arc, Mutex, MutexGuard};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use cpal::{ErrorKind, FromSample, SampleFormat, SizedSample, SupportedStreamConfig};
use dubsim_domain::{Ms, ParticipantId};

use crate::dispositivos::{Device, Devices};
use crate::gravacao::NucleoGravacao;
use crate::transporte::Transporte;
use crate::{AudioError, TAXA_PROJETO};

/// Eventos do motor (CONTRATO §3.3).
#[derive(Debug, Clone, PartialEq)]
pub enum EngineEvent {
    /// ~30 por segundo enquanto toca.
    Clock {
        position_ms: Ms,
        playing: bool,
    },
    /// ~15 por segundo por participante com microfone aberto.
    Level {
        participant: ParticipantId,
        rms_db: f32,
        peak_db: f32,
    },
    DevicesChanged(Devices),
    /// Mensagem pronta para a interface (PT-BR).
    Error(String),
}

/// Take gravado (CONTRATO §3.3).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RecordedTake {
    pub path: PathBuf,
    /// Posição do relógio quando a gravação começou, já descontada a latência.
    pub timeline_start_ms: Ms,
    pub duration_ms: Ms,
    pub sample_rate: u32,
}

type Sink = Arc<dyn Fn(EngineEvent) + Send + Sync>;

/// Intervalo do vigia de dispositivos (RF-AUD-04).
pub const INTERVALO_VIGIA: Duration = Duration::from_secs(1);
/// Período dos eventos de relógio (~30 por segundo).
pub const PERIODO_RELOGIO: Duration = Duration::from_millis(33);
/// Sem callback de saída há mais que isto, o relógio de reserva assume.
const SAIDA_PARADA_NS: u64 = 250_000_000;
const ESPERA_COMANDO: Duration = Duration::from_secs(10);

fn travar<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    m.lock().unwrap_or_else(|e| e.into_inner())
}

struct Comum {
    sink: Sink,
    transporte: Mutex<Transporte>,
    inicio: Instant,
    latencia_ms: AtomicI64,
    encerrar: AtomicBool,
    /// Instante (ns) do último callback de saída; 0 = nenhum.
    ultimo_callback_saida: AtomicU64,
    saida_ok: AtomicBool,
}

impl Comum {
    fn agora_ns(&self) -> u64 {
        self.inicio.elapsed().as_nanos() as u64
    }

    fn emitir(&self, e: EngineEvent) {
        (self.sink)(e);
    }
}

/// Estado de uma entrada compartilhado com o callback do `cpal`.
struct EstadoEntrada {
    ok: AtomicBool,
    perdidos: AtomicU64,
}

enum MsgGravador {
    Bloco {
        amostras: Vec<f32>,
        captura_ns: u64,
        taxa: u32,
    },
    Iniciar {
        path: PathBuf,
        inicio_ns: u64,
        posicao_ms: f64,
        latencia_ms: i64,
        resp: Sender<Result<(), AudioError>>,
    },
    Parar {
        resp: Sender<Result<RecordedTake, AudioError>>,
    },
    Encerrar,
}

struct Participante {
    tx: SyncSender<MsgGravador>,
    worker: Option<JoinHandle<()>>,
    estado: Arc<EstadoEntrada>,
    gravando: bool,
}

enum Cmd {
    Listar {
        resp: Sender<Devices>,
    },
    Saida {
        id: Option<String>,
        resp: Sender<Result<(), AudioError>>,
    },
    Entrada {
        participante: ParticipantId,
        id: Option<String>,
        tx: SyncSender<MsgGravador>,
        estado: Arc<EstadoEntrada>,
        resp: Sender<Result<u32, AudioError>>,
    },
    RemoverEntrada {
        participante: ParticipantId,
    },
    Encerrar,
}

/// Motor de áudio. `Send + Sync`: pode ficar num `Arc` e ser usado de várias threads.
pub struct AudioEngine {
    comum: Arc<Comum>,
    cmd: Mutex<Sender<Cmd>>,
    participantes: Mutex<HashMap<ParticipantId, Participante>>,
    threads: Mutex<Vec<JoinHandle<()>>>,
}

impl AudioEngine {
    /// Cria o motor e tenta abrir a saída padrão. Sem nenhuma saída o motor é criado
    /// assim mesmo (o app abre em máquinas sem áudio) e `play` emite um aviso.
    pub fn new(sink: Arc<dyn Fn(EngineEvent) + Send + Sync>) -> Result<Self, AudioError> {
        let comum = Arc::new(Comum {
            sink,
            transporte: Mutex::new(Transporte::new()),
            inicio: Instant::now(),
            latencia_ms: AtomicI64::new(0),
            encerrar: AtomicBool::new(false),
            ultimo_callback_saida: AtomicU64::new(0),
            saida_ok: AtomicBool::new(false),
        });
        let (tx, rx) = mpsc::channel();
        let c1 = comum.clone();
        let t1 = std::thread::Builder::new()
            .name("dubsim-audio-dispositivos".into())
            .spawn(move || thread_dispositivos(c1, rx))
            .map_err(|e| AudioError::MotorIndisponivel(e.to_string()))?;
        let c2 = comum.clone();
        let t2 = std::thread::Builder::new()
            .name("dubsim-audio-relogio".into())
            .spawn(move || thread_relogio(c2))
            .map_err(|e| AudioError::MotorIndisponivel(e.to_string()))?;
        let motor = Self {
            comum,
            cmd: Mutex::new(tx),
            participantes: Mutex::new(HashMap::new()),
            threads: Mutex::new(vec![t1, t2]),
        };
        // Sem saída não é erro: o relógio de reserva assume.
        let _ = motor.pedir(|resp| Cmd::Saida { id: None, resp });
        Ok(motor)
    }

    fn enviar(&self, c: Cmd) -> Result<(), AudioError> {
        travar(&self.cmd)
            .send(c)
            .map_err(|_| AudioError::MotorIndisponivel("thread de dispositivos encerrada".into()))
    }

    fn pedir<T>(&self, f: impl FnOnce(Sender<T>) -> Cmd) -> Result<T, AudioError> {
        let (tx, rx) = mpsc::channel();
        self.enviar(f(tx))?;
        rx.recv_timeout(ESPERA_COMANDO)
            .map_err(|_| AudioError::MotorIndisponivel("dispositivos sem resposta".into()))
    }

    /// Entradas e saídas disponíveis agora.
    pub fn devices(&self) -> Devices {
        self.pedir(|resp| Cmd::Listar { resp }).unwrap_or_default()
    }

    /// Escolhe a saída (`None` = padrão do sistema).
    pub fn set_output(&self, id: Option<&str>) -> Result<(), AudioError> {
        self.pedir(|resp| Cmd::Saida {
            id: id.map(str::to_string),
            resp,
        })?
    }

    /// `true` se há uma saída de áudio aberta e funcionando.
    pub fn has_output(&self) -> bool {
        self.comum.saida_ok.load(Ordering::SeqCst)
    }

    /// Escolhe o microfone do participante pelo id (`None` = o padrão de agora, resolvido
    /// para o id). O microfone fica aberto (medidor de nível) até [`Self::remove_input`].
    pub fn set_input(
        &self,
        participant: &ParticipantId,
        id: Option<&str>,
    ) -> Result<(), AudioError> {
        let mut ps = travar(&self.participantes);
        if let Some(p) = ps.get(participant) {
            if p.gravando {
                return Err(AudioError::TrocaDuranteGravacao(participant.clone()));
            }
            let (tx, estado) = (p.tx.clone(), p.estado.clone());
            self.pedir(|resp| Cmd::Entrada {
                participante: participant.clone(),
                id: id.map(str::to_string),
                tx,
                estado,
                resp,
            })??;
            return Ok(());
        }
        let (tx, rx) = mpsc::sync_channel::<MsgGravador>(256);
        let estado = Arc::new(EstadoEntrada {
            ok: AtomicBool::new(true),
            perdidos: AtomicU64::new(0),
        });
        let taxa = self.pedir(|resp| Cmd::Entrada {
            participante: participant.clone(),
            id: id.map(str::to_string),
            tx: tx.clone(),
            estado: estado.clone(),
            resp,
        })??;
        let comum = self.comum.clone();
        let p = participant.clone();
        let est = estado.clone();
        let worker = std::thread::Builder::new()
            .name(format!("dubsim-audio-gravador-{participant}"))
            .spawn(move || thread_gravador(p, taxa, rx, est, comum))
            .map_err(|e| AudioError::MotorIndisponivel(e.to_string()))?;
        ps.insert(
            participant.clone(),
            Participante {
                tx,
                worker: Some(worker),
                estado,
                gravando: false,
            },
        );
        Ok(())
    }

    /// Entrada virtual (sem dispositivo): as amostras vêm de [`VirtualInput::push`]. Serve
    /// para testar a gravação sem hardware; o caminho até o arquivo é o mesmo do microfone.
    #[doc(hidden)]
    pub fn virtual_input(
        &self,
        participant: &ParticipantId,
        sample_rate: u32,
    ) -> Result<VirtualInput, AudioError> {
        self.remove_input(participant)?;
        let (tx, rx) = mpsc::sync_channel::<MsgGravador>(256);
        let estado = Arc::new(EstadoEntrada {
            ok: AtomicBool::new(true),
            perdidos: AtomicU64::new(0),
        });
        let comum = self.comum.clone();
        let p = participant.clone();
        let est = estado.clone();
        let worker = std::thread::Builder::new()
            .name(format!("dubsim-audio-gravador-{participant}"))
            .spawn(move || thread_gravador(p, sample_rate, rx, est, comum))
            .map_err(|e| AudioError::MotorIndisponivel(e.to_string()))?;
        travar(&self.participantes).insert(
            participant.clone(),
            Participante {
                tx: tx.clone(),
                worker: Some(worker),
                estado,
                gravando: false,
            },
        );
        Ok(VirtualInput {
            tx,
            comum: self.comum.clone(),
            sample_rate,
        })
    }

    /// Fecha o microfone do participante.
    pub fn remove_input(&self, participant: &ParticipantId) -> Result<(), AudioError> {
        let mut ps = travar(&self.participantes);
        match ps.get(participant) {
            None => return Ok(()),
            Some(p) if p.gravando => {
                return Err(AudioError::TrocaDuranteGravacao(participant.clone()))
            }
            _ => {}
        }
        let mut p = ps.remove(participant).expect("participante presente");
        drop(ps);
        let _ = self.enviar(Cmd::RemoverEntrada {
            participante: participant.clone(),
        });
        let _ = p.tx.send(MsgGravador::Encerrar);
        if let Some(w) = p.worker.take() {
            let _ = w.join();
        }
        Ok(())
    }

    /// Mix pronto a tocar: estéreo intercalado a 48 kHz (saída de [`crate::render()`]).
    pub fn load_mix(&self, stereo_48k: Arc<Vec<f32>>) {
        travar(&self.comum.transporte).carregar(stereo_48k);
    }

    /// Toca de `from_ms` até `until_ms` (ou até o fim do mix).
    pub fn play(&self, from_ms: Ms, until_ms: Option<Ms>) {
        if !self.has_output() {
            self.comum.emitir(EngineEvent::Error(
                "Nenhuma saída de áudio disponível: a cena avança sem som. Conecte um fone ou \
                 alto-falante e escolha a saída."
                    .into(),
            ));
        }
        travar(&self.comum.transporte).tocar(from_ms, until_ms);
    }

    /// Volume de escuta (0 a 2; 1 = normal): só o que sai no fone ou alto-falante. Não
    /// muda o mix, os takes nem a exportação.
    pub fn set_output_volume(&self, volume: f32) {
        travar(&self.comum.transporte).definir_volume(volume);
    }

    pub fn output_volume(&self) -> f32 {
        travar(&self.comum.transporte).volume()
    }

    pub fn pause(&self) {
        let agora = self.comum.agora_ns();
        travar(&self.comum.transporte).pausar(agora);
    }

    pub fn seek(&self, ms: Ms) {
        travar(&self.comum.transporte).posicionar(ms);
    }

    /// Posição audível do relógio mestre.
    pub fn position_ms(&self) -> Ms {
        let agora = self.comum.agora_ns();
        travar(&self.comum.transporte).posicao_ms(agora).max(0.0) as Ms
    }

    pub fn is_playing(&self) -> bool {
        travar(&self.comum.transporte).tocando()
    }

    /// Começa a gravar o microfone do participante em `path` (WAV mono 48 kHz, 24 bits).
    pub fn start_recording(
        &self,
        participant: &ParticipantId,
        path: &Path,
    ) -> Result<(), AudioError> {
        let mut ps = travar(&self.participantes);
        let p = ps
            .get_mut(participant)
            .ok_or_else(|| AudioError::SemEntrada(participant.clone()))?;
        if p.gravando {
            return Err(AudioError::JaGravando(participant.clone()));
        }
        if !p.estado.ok.load(Ordering::SeqCst) {
            return Err(AudioError::EntradaDesconectada(participant.clone()));
        }
        let inicio_ns = self.comum.agora_ns();
        let posicao_ms = travar(&self.comum.transporte).posicao_ms(inicio_ns);
        let (tx, rx) = mpsc::channel();
        p.tx.send(MsgGravador::Iniciar {
            path: path.to_path_buf(),
            inicio_ns,
            posicao_ms,
            latencia_ms: self.comum.latencia_ms.load(Ordering::SeqCst),
            resp: tx,
        })
        .map_err(|_| AudioError::MotorIndisponivel("gravador encerrado".into()))?;
        rx.recv_timeout(ESPERA_COMANDO)
            .map_err(|_| AudioError::MotorIndisponivel("gravador sem resposta".into()))??;
        p.gravando = true;
        Ok(())
    }

    /// Para a gravação: o arquivo é finalizado e sincronizado antes de voltar.
    pub fn stop_recording(&self, participant: &ParticipantId) -> Result<RecordedTake, AudioError> {
        let mut ps = travar(&self.participantes);
        let p = ps
            .get_mut(participant)
            .ok_or_else(|| AudioError::NaoGravando(participant.clone()))?;
        if !p.gravando {
            return Err(AudioError::NaoGravando(participant.clone()));
        }
        let (tx, rx) = mpsc::channel();
        p.tx.send(MsgGravador::Parar { resp: tx })
            .map_err(|_| AudioError::MotorIndisponivel("gravador encerrado".into()))?;
        let r = rx
            .recv_timeout(ESPERA_COMANDO)
            .map_err(|_| AudioError::MotorIndisponivel("gravador sem resposta".into()))?;
        p.gravando = false;
        r
    }

    pub fn is_recording(&self, participant: &ParticipantId) -> bool {
        travar(&self.participantes)
            .get(participant)
            .is_some_and(|p| p.gravando)
    }

    /// Compensação de latência (RF-AUD-05), descontada em `RecordedTake.timeline_start_ms`.
    pub fn set_latency_ms(&self, ms: i64) {
        self.comum.latencia_ms.store(ms, Ordering::SeqCst);
    }

    pub fn latency_ms(&self) -> i64 {
        self.comum.latencia_ms.load(Ordering::SeqCst)
    }
}

impl Drop for AudioEngine {
    fn drop(&mut self) {
        self.comum.encerrar.store(true, Ordering::SeqCst);
        let _ = travar(&self.cmd).send(Cmd::Encerrar);
        let mut ps = travar(&self.participantes);
        for (_, mut p) in ps.drain() {
            let _ = p.tx.send(MsgGravador::Encerrar);
            if let Some(w) = p.worker.take() {
                let _ = w.join();
            }
        }
        for t in travar(&self.threads).drain(..) {
            let _ = t.join();
        }
    }
}

/// Entrada virtual criada por [`AudioEngine::virtual_input`].
#[doc(hidden)]
pub struct VirtualInput {
    tx: SyncSender<MsgGravador>,
    comum: Arc<Comum>,
    sample_rate: u32,
}

impl VirtualInput {
    /// Entrega um bloco mono "capturado agora" (a última amostra é o instante atual).
    pub fn push(&self, mono: &[f32]) {
        let dur = mono.len() as u64 * 1_000_000_000 / self.sample_rate.max(1) as u64;
        let _ = self.tx.send(MsgGravador::Bloco {
            amostras: mono.to_vec(),
            captura_ns: self.comum.agora_ns().saturating_sub(dur),
            taxa: self.sample_rate,
        });
    }
}

// ------------------------------------------------------------------ thread do relógio

fn thread_relogio(comum: Arc<Comum>) {
    let mut anterior = comum.agora_ns();
    let mut ultimo: Option<(Ms, bool)> = None;
    while !comum.encerrar.load(Ordering::SeqCst) {
        std::thread::sleep(PERIODO_RELOGIO);
        let agora = comum.agora_ns();
        let dt = agora.saturating_sub(anterior);
        anterior = agora;
        let (pos, tocando) = {
            let mut t = travar(&comum.transporte);
            let cb = comum.ultimo_callback_saida.load(Ordering::SeqCst);
            let sem_saida = !comum.saida_ok.load(Ordering::SeqCst)
                || cb == 0
                || agora.saturating_sub(cb) > SAIDA_PARADA_NS;
            if t.tocando() && sem_saida {
                t.avancar(dt as f64 * TAXA_PROJETO as f64 / 1e9);
            }
            (t.posicao_ms(agora).max(0.0) as Ms, t.tocando())
        };
        let ev = (pos, tocando);
        if tocando || ultimo != Some(ev) {
            comum.emitir(EngineEvent::Clock {
                position_ms: pos,
                playing: tocando,
            });
        }
        ultimo = Some(ev);
    }
}

// ------------------------------------------------------------------ thread do gravador

fn thread_gravador(
    participante: ParticipantId,
    taxa: u32,
    rx: Receiver<MsgGravador>,
    estado: Arc<EstadoEntrada>,
    comum: Arc<Comum>,
) {
    let mut nucleo = NucleoGravacao::novo(taxa);
    let mut perdidos_inicio = 0;
    while let Ok(msg) = rx.recv() {
        match msg {
            MsgGravador::Bloco {
                amostras,
                captura_ns,
                taxa,
            } => {
                nucleo.definir_taxa(taxa);
                if let Some((rms_db, peak_db)) = nucleo.bloco(&amostras, captura_ns) {
                    comum.emitir(EngineEvent::Level {
                        participant: participante.clone(),
                        rms_db,
                        peak_db,
                    });
                }
                if let Some(e) = nucleo.tomar_erro() {
                    comum.emitir(EngineEvent::Error(e));
                }
            }
            MsgGravador::Iniciar {
                path,
                inicio_ns,
                posicao_ms,
                latencia_ms,
                resp,
            } => {
                perdidos_inicio = estado.perdidos.load(Ordering::SeqCst);
                let _ = resp.send(nucleo.iniciar(&path, inicio_ns, posicao_ms, latencia_ms));
            }
            MsgGravador::Parar { resp } => {
                // o que já chegou ao canal entra no take
                while let Ok(MsgGravador::Bloco {
                    amostras,
                    captura_ns,
                    taxa,
                }) = rx.try_recv()
                {
                    nucleo.definir_taxa(taxa);
                    nucleo.bloco(&amostras, captura_ns);
                }
                let r = nucleo.parar();
                if estado.perdidos.load(Ordering::SeqCst) > perdidos_inicio {
                    comum.emitir(EngineEvent::Error(format!(
                        "O computador não acompanhou o microfone de {participante}: parte do \
                         áudio do take se perdeu. Feche outros programas e grave de novo."
                    )));
                }
                let _ = resp.send(r);
            }
            MsgGravador::Encerrar => break,
        }
    }
    if nucleo.gravando() {
        let _ = nucleo.parar();
    }
}

// ------------------------------------------------------------------ thread de dispositivos

fn nome_de(d: &cpal::Device) -> String {
    d.description()
        .map(|x| x.name().to_string())
        .unwrap_or_else(|_| d.to_string())
}

fn id_de(d: &cpal::Device) -> String {
    d.id().map(|i| i.to_string()).unwrap_or_else(|_| nome_de(d))
}

fn listar(host: &cpal::Host) -> Devices {
    let pad_e = host.default_input_device().map(|d| id_de(&d));
    let pad_s = host.default_output_device().map(|d| id_de(&d));
    let mapa = |it: Option<Vec<cpal::Device>>, padrao: &Option<String>| -> Vec<Device> {
        it.unwrap_or_default()
            .iter()
            .map(|d| {
                let id = id_de(d);
                Device {
                    padrao: padrao.as_deref() == Some(id.as_str()),
                    nome: nome_de(d),
                    id,
                }
            })
            .collect()
    };
    Devices {
        entradas: mapa(host.input_devices().ok().map(|i| i.collect()), &pad_e),
        saidas: mapa(host.output_devices().ok().map(|i| i.collect()), &pad_s),
    }
    .normalizada()
}

/// Escolhe 48 kHz se o dispositivo anunciar essa taxa no mesmo formato e canais do padrão.
fn preferir_48k(
    padrao: SupportedStreamConfig,
    faixas: impl Iterator<Item = cpal::SupportedStreamConfigRange>,
) -> SupportedStreamConfig {
    if padrao.sample_rate() == TAXA_PROJETO {
        return padrao;
    }
    for f in faixas {
        if f.channels() == padrao.channels()
            && f.sample_format() == padrao.sample_format()
            && f.min_sample_rate() <= TAXA_PROJETO
            && f.max_sample_rate() >= TAXA_PROJETO
        {
            return f.with_sample_rate(TAXA_PROJETO);
        }
    }
    padrao
}

fn erro_cpal(o_que: &str, e: impl std::fmt::Display) -> AudioError {
    AudioError::Dispositivo(format!("{o_que}: {e}"))
}

struct SaidaAberta {
    _stream: cpal::Stream,
    falhou: Arc<AtomicBool>,
}

struct EntradaAberta {
    _stream: cpal::Stream,
    id: String,
    tx: SyncSender<MsgGravador>,
    estado: Arc<EstadoEntrada>,
}

struct Dispositivos {
    comum: Arc<Comum>,
    host: cpal::Host,
    saida: Option<SaidaAberta>,
    /// Saída pedida (`None` = padrão).
    saida_pedida: Option<String>,
    entradas: HashMap<ParticipantId, EntradaAberta>,
    ultima: Option<Devices>,
}

fn thread_dispositivos(comum: Arc<Comum>, rx: Receiver<Cmd>) {
    let mut d = Dispositivos {
        host: cpal::default_host(),
        comum: comum.clone(),
        saida: None,
        saida_pedida: None,
        entradas: HashMap::new(),
        ultima: None,
    };
    let mut proximo = Instant::now() + INTERVALO_VIGIA;
    loop {
        if comum.encerrar.load(Ordering::SeqCst) {
            break;
        }
        match rx.recv_timeout(proximo.saturating_duration_since(Instant::now())) {
            Ok(Cmd::Encerrar) | Err(RecvTimeoutError::Disconnected) => break,
            Ok(Cmd::Listar { resp }) => {
                let l = d.atualizar_lista();
                let _ = resp.send(l);
            }
            Ok(Cmd::Saida { id, resp }) => {
                d.saida_pedida = id;
                let _ = resp.send(d.abrir_saida());
            }
            Ok(Cmd::Entrada {
                participante,
                id,
                tx,
                estado,
                resp,
            }) => {
                let _ = resp.send(d.abrir_entrada(participante, id.as_deref(), tx, estado));
            }
            Ok(Cmd::RemoverEntrada { participante }) => {
                d.entradas.remove(&participante);
            }
            Err(RecvTimeoutError::Timeout) => {
                d.vigiar();
                proximo = Instant::now() + INTERVALO_VIGIA;
            }
        }
    }
    d.comum.saida_ok.store(false, Ordering::SeqCst);
}

impl Dispositivos {
    /// Lista e emite `DevicesChanged` se mudou desde a última listagem.
    fn atualizar_lista(&mut self) -> Devices {
        let l = listar(&self.host);
        if let Some(u) = &self.ultima {
            if u.mudou(&l) {
                self.comum.emitir(EngineEvent::DevicesChanged(l.clone()));
            }
        }
        self.ultima = Some(l.clone());
        l
    }

    /// A cada 1 s: lista e, se mudou, tenta reabrir a saída e os microfones que caíram.
    fn vigiar(&mut self) {
        let antes = self.ultima.clone();
        let l = self.atualizar_lista();
        if antes.as_ref() == Some(&l) {
            return;
        }
        let saida_caiu = self
            .saida
            .as_ref()
            .is_none_or(|s| s.falhou.load(Ordering::SeqCst));
        if saida_caiu {
            let volta = match &self.saida_pedida {
                None => l.saidas.iter().any(|s| s.padrao) || !l.saidas.is_empty(),
                Some(id) => l.tem_saida(id),
            };
            if volta {
                let _ = self.abrir_saida();
            }
        }
        let caidas: Vec<ParticipantId> = self
            .entradas
            .iter()
            .filter(|(_, e)| !e.estado.ok.load(Ordering::SeqCst) && l.tem_entrada(&e.id))
            .map(|(p, _)| p.clone())
            .collect();
        for p in caidas {
            let e = self.entradas.remove(&p).expect("entrada presente");
            let EntradaAberta {
                _stream,
                id,
                tx,
                estado,
            } = e;
            drop(_stream);
            estado.ok.store(true, Ordering::SeqCst);
            if self
                .abrir_entrada(p, Some(&id), tx, estado.clone())
                .is_err()
            {
                estado.ok.store(false, Ordering::SeqCst);
            }
        }
    }

    fn abrir_saida(&mut self) -> Result<(), AudioError> {
        // fecha a atual antes de abrir outra
        self.saida = None;
        self.comum.saida_ok.store(false, Ordering::SeqCst);
        let dispositivo = match &self.saida_pedida {
            None => self
                .host
                .default_output_device()
                .ok_or_else(|| AudioError::DispositivoNaoEncontrado("saída padrão".into()))?,
            Some(id) => self
                .host
                .output_devices()
                .map_err(|e| erro_cpal("não foi possível listar as saídas", e))?
                .find(|d| id_de(d) == *id)
                .ok_or_else(|| AudioError::DispositivoNaoEncontrado(id.clone()))?,
        };
        let padrao = dispositivo
            .default_output_config()
            .map_err(|e| erro_cpal("a saída não informou o formato", e))?;
        let sup = match dispositivo.supported_output_configs() {
            Ok(f) => preferir_48k(padrao, f),
            Err(_) => padrao,
        };
        let falhou = Arc::new(AtomicBool::new(false));
        macro_rules! abrir {
            ($t:ty) => {
                construir_saida::<$t>(&dispositivo, &sup, self.comum.clone(), falhou.clone())
            };
        }
        let stream = match sup.sample_format() {
            SampleFormat::F32 => abrir!(f32),
            SampleFormat::F64 => abrir!(f64),
            SampleFormat::I16 => abrir!(i16),
            SampleFormat::I32 => abrir!(i32),
            SampleFormat::U16 => abrir!(u16),
            SampleFormat::I8 => abrir!(i8),
            SampleFormat::U8 => abrir!(u8),
            f => {
                return Err(AudioError::FormatoNaoSuportado(format!(
                    "saída com amostras {f:?}"
                )))
            }
        }
        .map_err(|e| erro_cpal("não foi possível abrir a saída", e))?;
        stream
            .play()
            .map_err(|e| erro_cpal("não foi possível iniciar a saída", e))?;
        self.saida = Some(SaidaAberta {
            _stream: stream,
            falhou,
        });
        self.comum.saida_ok.store(true, Ordering::SeqCst);
        Ok(())
    }

    fn abrir_entrada(
        &mut self,
        participante: ParticipantId,
        id: Option<&str>,
        tx: SyncSender<MsgGravador>,
        estado: Arc<EstadoEntrada>,
    ) -> Result<u32, AudioError> {
        let id = match id {
            Some(i) => i.to_string(),
            None => self
                .host
                .default_input_device()
                .map(|d| id_de(&d))
                .ok_or_else(|| AudioError::DispositivoNaoEncontrado("microfone padrão".into()))?,
        };
        // pelo id, nunca pelo "padrão" (V3)
        let dispositivo = self
            .host
            .input_devices()
            .map_err(|e| erro_cpal("não foi possível listar os microfones", e))?
            .find(|d| id_de(d) == id)
            .ok_or_else(|| AudioError::DispositivoNaoEncontrado(id.clone()))?;
        let padrao = dispositivo
            .default_input_config()
            .map_err(|e| erro_cpal("o microfone não informou o formato", e))?;
        let sup = match dispositivo.supported_input_configs() {
            Ok(f) => preferir_48k(padrao, f),
            Err(_) => padrao,
        };
        // fecha o microfone anterior do participante antes de abrir o novo
        self.entradas.remove(&participante);
        estado.ok.store(true, Ordering::SeqCst);
        let comum = self.comum.clone();
        macro_rules! abrir {
            ($t:ty) => {
                construir_entrada::<$t>(
                    &dispositivo,
                    &sup,
                    comum,
                    tx.clone(),
                    estado.clone(),
                    participante.clone(),
                )
            };
        }
        let stream = match sup.sample_format() {
            SampleFormat::F32 => abrir!(f32),
            SampleFormat::F64 => abrir!(f64),
            SampleFormat::I16 => abrir!(i16),
            SampleFormat::I32 => abrir!(i32),
            SampleFormat::U16 => abrir!(u16),
            SampleFormat::I8 => abrir!(i8),
            SampleFormat::U8 => abrir!(u8),
            f => {
                return Err(AudioError::FormatoNaoSuportado(format!(
                    "microfone com amostras {f:?}"
                )))
            }
        }
        .map_err(|e| erro_cpal("não foi possível abrir o microfone", e))?;
        stream
            .play()
            .map_err(|e| erro_cpal("não foi possível iniciar o microfone", e))?;
        self.entradas.insert(
            participante,
            EntradaAberta {
                _stream: stream,
                id,
                tx,
                estado,
            },
        );
        Ok(sup.sample_rate())
    }
}

fn construir_saida<T>(
    d: &cpal::Device,
    sup: &SupportedStreamConfig,
    comum: Arc<Comum>,
    falhou: Arc<AtomicBool>,
) -> Result<cpal::Stream, cpal::Error>
where
    T: SizedSample + FromSample<f32>,
{
    let cfg = sup.config();
    let canais = cfg.channels as usize;
    let taxa = cfg.sample_rate;
    let comum_erro = comum.clone();
    let mut tmp: Vec<f32> = Vec::new();
    d.build_output_stream::<T, _, _>(
        cfg,
        move |dados: &mut [T], info| {
            let agora = comum.agora_ns();
            let ts = info.timestamp();
            let atraso = ts
                .playback
                .checked_duration_since(ts.callback)
                .unwrap_or_default()
                .as_nanos() as u64;
            if tmp.len() != dados.len() {
                tmp.resize(dados.len(), 0.0);
            }
            travar(&comum.transporte).preencher(&mut tmp, canais, taxa, agora, atraso);
            for (d, &s) in dados.iter_mut().zip(tmp.iter()) {
                *d = T::from_sample(s);
            }
            comum
                .ultimo_callback_saida
                .store(agora.max(1), Ordering::SeqCst);
        },
        move |err: cpal::Error| match err.kind() {
            ErrorKind::Xrun | ErrorKind::DeviceChanged | ErrorKind::RealtimeDenied => {}
            _ => {
                if !falhou.swap(true, Ordering::SeqCst) {
                    comum_erro.saida_ok.store(false, Ordering::SeqCst);
                    comum_erro.emitir(EngineEvent::Error(format!(
                        "A saída de áudio parou ({err}). Reconecte o dispositivo ou escolha \
                         outra saída."
                    )));
                }
            }
        },
        None,
    )
}

fn construir_entrada<T>(
    d: &cpal::Device,
    sup: &SupportedStreamConfig,
    comum: Arc<Comum>,
    tx: SyncSender<MsgGravador>,
    estado: Arc<EstadoEntrada>,
    participante: ParticipantId,
) -> Result<cpal::Stream, cpal::Error>
where
    T: SizedSample,
    f32: FromSample<T>,
{
    let cfg = sup.config();
    let canais = (cfg.channels as usize).max(1);
    let taxa = cfg.sample_rate;
    let comum_erro = comum.clone();
    let estado_erro = estado.clone();
    d.build_input_stream::<T, _, _>(
        cfg,
        move |dados: &[T], info| {
            let agora = comum.agora_ns();
            let ts = info.timestamp();
            let atraso = ts
                .callback
                .checked_duration_since(ts.capture)
                .unwrap_or_default()
                .as_nanos() as u64;
            let amostras: Vec<f32> = dados
                .chunks(canais)
                .map(|q| q.iter().map(|x| x.to_sample::<f32>()).sum::<f32>() / q.len() as f32)
                .collect();
            let msg = MsgGravador::Bloco {
                amostras,
                captura_ns: agora.saturating_sub(atraso),
                taxa,
            };
            if let Err(TrySendError::Full(_)) = tx.try_send(msg) {
                estado.perdidos.fetch_add(1, Ordering::SeqCst);
            }
        },
        move |err: cpal::Error| match err.kind() {
            ErrorKind::Xrun | ErrorKind::DeviceChanged | ErrorKind::RealtimeDenied => {}
            _ => {
                if estado_erro.ok.swap(false, Ordering::SeqCst) {
                    comum_erro.emitir(EngineEvent::Error(format!(
                        "O microfone de {participante} parou ({err}). O que já foi gravado \
                         está salvo; reconecte o microfone ou escolha outro."
                    )));
                }
            }
        },
        None,
    )
}

#[cfg(test)]
mod testes {
    use super::*;

    #[allow(dead_code)]
    fn _assert_send_sync() {
        fn f<T: Send + Sync>() {}
        f::<AudioEngine>();
    }
}
