//! Sala LAN (Fase 6): anfitrião autoritativo e participantes ligados pelo `dubsim-net`.
//!
//! Protocolo do app sobre o transporte (mensagens JSON com `kind`):
//! - anfitrião → participante: `ola` (id da sessão), `events` (envelopes numerados),
//!   `rejected` (comando recusado);
//! - participante → anfitrião: `CommandEnvelope` do núcleo de sessão;
//! - arquivos: `cena.dub` (pacote da cena sem gravações, do anfitrião, RF-PRJ-09),
//!   `final.dub` (a cena com todas as gravações, enviada ao entrar na revisão, para todos
//!   assistirem à estreia e verem a mesma nota) e
//!   `take/<fala>/<take>/<início_ms>` (take gravado, do participante), com SHA-256 e
//!   confirmação pelo transporte (RF-SES-08).

use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::net::{SocketAddr, ToSocketAddrs};
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, Weak};
use std::thread;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use dubsim_domain::{Line, LineId, ParticipantId, Script, SessionId, TakeId};
use dubsim_net::{discovery, room_code, LanTransport};
use dubsim_project::Take;
use dubsim_session::{
    Command, CommandEnvelope, Envelope, EventEnvelope, HostSession, Rejection, ReplicaSession,
    SessionConfig, SessionView,
};
use dubsim_transport::{FileId, PeerId, Transport, TransportEvent};
use serde::{Deserialize, Serialize};

use crate::app::{evento, App, Resultado};
use crate::dto::InfoSalaLan;
use crate::sessao::{comando_no_host, gravar_duravel};

/// Porta TCP preferida da sala (a regra do Firewall do Windows fica estável).
pub const PORTA_PADRAO: u16 = 47_800;

fn trava<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    m.lock().unwrap_or_else(|e| e.into_inner())
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
enum MensagemHost {
    Ola {
        session_id: SessionId,
    },
    Events {
        envelopes: Vec<EventEnvelope>,
    },
    Rejected {
        command_seq: u64,
        rejection: Rejection,
    },
    /// O anfitrião quer a cena que este participante indicou (RF-LAN-15).
    PedirIndicada {
        cena: String,
        versao: String,
    },
}

/// Mensagens do participante que não são comandos da sessão (desde 01/12/2026).
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "tipo", rename_all = "snake_case")]
enum MensagemCliente {
    /// "Baixar a cena": o anfitrião manda o pacote da cena da sala.
    PedirCena,
}

/// Pacote de uma cena indicada, enviado ao anfitrião.
const ARQUIVO_INDICADA: &str = "indicada.dub";

/// Id do arquivo do pacote da cena enviado a cada participante.
const ARQUIVO_CENA: &str = "cena.dub";
/// Id do pacote final (cena + gravações de todos) enviado ao entrar na revisão.
const ARQUIVO_FINAL: &str = "final.dub";
/// Espera máxima pelas confirmações do pacote final antes de tocar a estreia.
const ESPERA_FINAL: Duration = Duration::from_secs(20);

fn para_bytes(m: &MensagemHost) -> Vec<u8> {
    serde_json::to_vec(m).expect("mensagem serializável")
}

/// Endereço IPv4 desta máquina na rede local (sem enviar pacotes).
/// Endereços deste PC que os amigos podem digitar, o mais provável primeiro
/// (interfaces reais antes das virtuais como Hyper-V/WSL/VPN).
fn ips_locais() -> Vec<String> {
    let todos = discovery::local_ipv4s();
    let reais: Vec<String> = todos
        .iter()
        .filter(|a| !a.virtual_hint)
        .map(|a| a.ip.to_string())
        .collect();
    if !reais.is_empty() {
        return reais;
    }
    let v: Vec<String> = todos.iter().map(|a| a.ip.to_string()).collect();
    if v.is_empty() {
        vec!["127.0.0.1".into()]
    } else {
        v
    }
}

// ====================================================================== anfitrião

pub struct HostLan {
    app: Weak<App>,
    sessao: Mutex<HostSession>,
    rede: Mutex<LanTransport>,
    enviados: Mutex<BTreeMap<PeerId, u64>>,
    /// Pacote da cena atual e a revisão para a qual ele foi gerado.
    pacote: PathBuf,
    pacote_versao: Mutex<String>,
    /// Jogadores no PC do anfitrião (já têm a cena).
    locais: Mutex<BTreeSet<ParticipantId>>,
    /// Indicação pedida a um participante: (cena, versão).
    indicada_pedida: Mutex<Option<(String, String)>>,
    /// Estreia: pacote final enviado, quem ainda não confirmou e quando foi enviado.
    final_enviado: AtomicBool,
    final_pendentes: Mutex<BTreeSet<PeerId>>,
    final_desde: Mutex<Option<Instant>>,
    estreia_tocada: AtomicBool,
    info: InfoSalaLan,
    parar: AtomicBool,
    _anuncio: Mutex<Option<discovery::AnnounceHandle>>,
    _resposta: Mutex<Option<discovery::AnnounceHandle>>,
}

impl HostLan {
    pub fn iniciar(
        app: &Arc<App>,
        id: SessionId,
        script: Script,
        jogador: &str,
        nome: &str,
    ) -> Resultado<Arc<Self>> {
        let aberto = app.salvar()?;
        let pasta = PathBuf::from(&aberto.pasta);
        let dir_lan = app.pastas.dados.join("lan");
        fs::create_dir_all(&dir_lan).map_err(|e| e.to_string())?;
        let pacote = dir_lan.join(format!("{id}.dub"));
        dubsim_project::exportar_pacote(&pasta, &aberto.projeto, &pacote, false)
            .map_err(|e| format!("Não foi possível preparar a cena para a sala: {e}"))?;
        let local = ParticipantId::new(jogador);
        let rede = LanTransport::host(local.clone(), PORTA_PADRAO)
            .or_else(|_| LanTransport::host(local.clone(), 0))
            .map_err(|e| format!("Não foi possível abrir a sala na rede: {e}"))?;
        let porta = rede.local_addr().port();
        let codigo = room_code();
        // anúncio para todas as interfaces + resposta direta a quem pergunta pelo código
        let anuncio = discovery::announce(&codigo, porta).ok();
        let resposta = discovery::respond(&codigo, porta).ok();
        let ips = ips_locais();
        let versao = script.version.clone();
        let (mut sessao, _) = HostSession::new(
            id,
            script,
            local.clone(),
            nome,
            SessionConfig::multiplayer(),
        );
        let _ = sessao.handle(&local, Command::StartCharacterSelection);
        let host = Arc::new(Self {
            app: Arc::downgrade(app),
            sessao: Mutex::new(sessao),
            rede: Mutex::new(rede),
            enviados: Mutex::new(BTreeMap::new()),
            pacote,
            pacote_versao: Mutex::new(versao),
            locais: Mutex::new(BTreeSet::new()),
            indicada_pedida: Mutex::new(None),
            final_enviado: AtomicBool::new(false),
            final_pendentes: Mutex::new(BTreeSet::new()),
            final_desde: Mutex::new(None),
            estreia_tocada: AtomicBool::new(false),
            info: InfoSalaLan {
                codigo,
                endereco: ips[0].clone(),
                enderecos: ips,
                porta,
            },
            parar: AtomicBool::new(false),
            _anuncio: Mutex::new(anuncio),
            _resposta: Mutex::new(resposta),
        });
        let h = host.clone();
        thread::spawn(move || h.bombear());
        Ok(host)
    }

    pub fn info(&self) -> InfoSalaLan {
        self.info.clone()
    }

    pub fn id_host(&self) -> ParticipantId {
        trava(&self.sessao).host().clone()
    }

    pub fn view(&self) -> SessionView {
        trava(&self.sessao).view()
    }

    pub fn encerrar(&self) {
        let id = self.id_host();
        let _ = trava(&self.sessao).handle(&id, Command::Close);
        self.descarregar();
        self.parar.store(true, Ordering::SeqCst);
        *trava(&self._anuncio) = None;
        *trava(&self._resposta) = None;
        let _ = fs::remove_file(&self.pacote);
        let _ = fs::remove_file(self.pacote.with_extension("final.dub"));
    }

    pub fn comando_local(&self, de: &ParticipantId, cmd: Command) -> Resultado<()> {
        let entrou = matches!(cmd, Command::Join { .. });
        let nova_rodada = matches!(cmd, Command::NewRound);
        if nova_rodada {
            // a próxima rodada começa do zero também no anfitrião (RF-DUB-12)
            if let Some(app) = self.app.upgrade() {
                app.nova_rodada()?;
            }
        }
        let voltou_a_dublar = matches!(cmd, Command::SetRole { spectator: false });
        comando_no_host(&mut trava(&self.sessao), de, cmd)?;
        if entrou {
            trava(&self.locais).insert(de.clone());
        }
        if voltou_a_dublar {
            // jogador deste PC: a cena já está aqui
            let _ = trava(&self.sessao).handle(
                de,
                Command::SceneStatus {
                    ready: true,
                    progress: 100,
                },
            );
        }
        self.descarregar();
        Ok(())
    }

    /// RF-LAN-16: o anfitrião troca a cena da sala (sem fechar a sala).
    pub fn trocar_cena(&self, pasta: &std::path::Path) -> Resultado<SessionView> {
        let app = self.app.upgrade().ok_or("App encerrado.")?;
        app.nova_rodada().ok();
        let aberto = app.abrir_cena_para_rodada(pasta, false)?;
        if let Err(erros) = aberto.projeto.validate() {
            let lista: Vec<String> = erros.iter().map(|e| e.to_string()).collect();
            return Err(format!(
                "Essa cena ainda não pode ser jogada: {}",
                lista.join("; ")
            ));
        }
        let script = aberto.projeto.to_script();
        dubsim_project::exportar_pacote(pasta, &aberto.projeto, &self.pacote, false)
            .map_err(|e| format!("Não foi possível preparar a cena para a sala: {e}"))?;
        *trava(&self.pacote_versao) = script.version.clone();
        let mut prontos: Vec<ParticipantId> = trava(&self.locais).iter().cloned().collect();
        prontos.push(self.id_host());
        let id = self.id_host();
        comando_no_host(
            &mut trava(&self.sessao),
            &id,
            Command::ChangeScene {
                script,
                ready: prontos,
            },
        )?;
        self.descarregar();
        Ok(self.view())
    }

    /// RF-LAN-15: usar uma cena indicada. Se ela já está na biblioteca (mesmo código e
    /// revisão), troca na hora; senão pede o pacote a quem indicou.
    pub fn usar_indicada(&self, cena: &str, versao: &str) -> Resultado<SessionView> {
        let app = self.app.upgrade().ok_or("App encerrado.")?;
        if let Some(pasta) = app.procurar_cena(cena, versao) {
            return self.trocar_cena(&pasta);
        }
        let v = self.view();
        let quem = v
            .suggestions
            .iter()
            .find(|s| s.scene.as_str() == cena && s.version == versao)
            .map(|s| s.by.clone())
            .ok_or("Essa indicação não está mais na sala.")?;
        *trava(&self.indicada_pedida) = Some((cena.to_string(), versao.to_string()));
        trava(&self.rede)
            .send(
                &PeerId::new(quem.as_str()),
                para_bytes(&MensagemHost::PedirIndicada {
                    cena: cena.to_string(),
                    versao: versao.to_string(),
                }),
            )
            .map_err(|e| e.to_string())?;
        Ok(v)
    }

    fn bombear(self: Arc<Self>) {
        let mut ultimo = 0;
        while !self.parar.load(Ordering::SeqCst) {
            let eventos = trava(&self.rede).poll();
            for ev in eventos {
                match ev {
                    TransportEvent::PeerConnected { peer } => {
                        let sid = trava(&self.sessao).session_id().clone();
                        let _ = trava(&self.rede)
                            .send(&peer, para_bytes(&MensagemHost::Ola { session_id: sid }));
                    }
                    TransportEvent::Message { from, bytes } => self.ao_comando(&from, &bytes),
                    TransportEvent::FileReceived {
                        from,
                        file_id,
                        bytes,
                        ..
                    } if file_id.as_str() == ARQUIVO_INDICADA => {
                        self.ao_indicada(&from, &file_id, &bytes)
                    }
                    TransportEvent::FileReceived {
                        from,
                        file_id,
                        bytes,
                        sha256,
                    } => self.ao_take(&from, &file_id, &bytes, &sha256.to_hex()),
                    TransportEvent::FileAcknowledged { to, file_id }
                        if file_id.as_str() == ARQUIVO_FINAL =>
                    {
                        trava(&self.final_pendentes).remove(&to);
                    }
                    _ => {}
                }
            }
            self.cuidar_da_estreia();
            self.descarregar();
            let aplicados = self.view().applied_events;
            if aplicados != ultimo {
                ultimo = aplicados;
                if let Some(app) = self.app.upgrade() {
                    app.emitir(evento::SESSAO, &self.view());
                }
            }
            thread::sleep(Duration::from_millis(20));
        }
    }

    fn ao_comando(&self, de: &PeerId, bytes: &[u8]) {
        let Ok(texto) = std::str::from_utf8(bytes) else {
            return;
        };
        if let Ok(MensagemCliente::PedirCena) = serde_json::from_str::<MensagemCliente>(texto) {
            self.enviar_pacote(de);
            return;
        }
        let participante = ParticipantId::new(de.as_str());
        let resposta = match CommandEnvelope::from_json(texto) {
            Ok(env) => {
                let seq = env.seq;
                let entrou = matches!(env.payload, Command::Join { .. } | Command::Watch { .. });
                let assistindo = matches!(env.payload, Command::Watch { .. });
                let r = {
                    let mut s = trava(&self.sessao);
                    if matches!(env.payload, Command::StartRecording) {
                        // mesmo comportamento do anfitrião local
                        drop(s);
                        let r = comando_no_host(
                            &mut trava(&self.sessao),
                            &participante,
                            Command::StartRecording,
                        );
                        r.map_err(|m| Rejection {
                            code: dubsim_session::RejectionCode::InvalidState,
                            message: m,
                        })
                    } else {
                        s.handle_envelope(&participante, env).map(|_| ())
                    }
                };
                trava(&self.enviados).entry(de.clone()).or_insert(0);
                if r.is_ok() && entrou {
                    // a sala vai na hora; a cena só quando o participante pedir
                    // ("Baixar a cena", RF-LAN-14)
                    self.descarregar();
                    if assistindo && self.final_enviado.load(Ordering::SeqCst) {
                        // espectador que chega na estreia ou na nota recebe a cena dublada
                        if let Ok(bytes) = fs::read(self.pacote.with_extension("final.dub")) {
                            let _ =
                                trava(&self.rede).send_file(de, FileId::new(ARQUIVO_FINAL), bytes);
                        }
                    }
                }
                r.err().map(|rej| (seq, rej))
            }
            Err(err) => {
                let seq = serde_json::from_str::<serde_json::Value>(texto)
                    .ok()
                    .and_then(|v| v.get("seq").and_then(|s| s.as_u64()))
                    .unwrap_or(0);
                Some((seq, err.to_rejection()))
            }
        };
        if let Some((command_seq, rejection)) = resposta {
            let _ = trava(&self.rede).send(
                de,
                para_bytes(&MensagemHost::Rejected {
                    command_seq,
                    rejection,
                }),
            );
        }
    }

    fn enviar_pacote(&self, para: &PeerId) {
        if let Ok(bytes) = fs::read(&self.pacote) {
            let _ = trava(&self.rede).send_file(para, FileId::new(ARQUIVO_CENA), bytes);
        }
    }

    /// Chegou a cena indicada: entra na biblioteca do anfitrião e vira a cena da sala.
    fn ao_indicada(&self, de: &PeerId, arquivo: &FileId, bytes: &[u8]) {
        let Some(app) = self.app.upgrade() else {
            return;
        };
        let Ok(pasta) = app.importar_bytes_na_biblioteca(bytes) else {
            return;
        };
        let _ = trava(&self.rede).acknowledge_file(de, arquivo);
        if trava(&self.indicada_pedida).take().is_some() {
            if let Err(e) = self.trocar_cena(&pasta) {
                eprintln!("[lan] cena indicada não pôde ser usada: {e}");
            }
            if let Some(v) = Some(self.view()) {
                app.emitir(evento::SESSAO, &v);
            }
        }
    }

    fn ao_take(&self, de: &PeerId, arquivo: &FileId, bytes: &[u8], sha: &str) {
        let partes: Vec<&str> = arquivo.as_str().splitn(4, '/').collect();
        let [tipo, fala, take, inicio] = partes.as_slice() else {
            return;
        };
        if *tipo != "take" {
            return;
        }
        let Ok(inicio) = inicio.parse::<u64>() else {
            return;
        };
        let Some(app) = self.app.upgrade() else {
            return;
        };
        let participante = de.as_str().to_string();
        let fala = LineId::new(*fala);
        let take = TakeId::new(*take);
        // Guardar de forma durável antes de confirmar (RF-SES-08, ADR-0007).
        if app
            .receber_take_remoto(&participante, &fala, &take, bytes, inicio)
            .is_err()
        {
            return;
        }
        let _ = trava(&self.rede).acknowledge_file(de, arquivo);
        let id_host = self.id_host();
        let _ = trava(&self.sessao).handle(
            &id_host,
            Command::RecordTakeDelivered {
                line: fala,
                take: TakeId::new(format!("{participante}-{take}")),
                participant: ParticipantId::new(participante),
                sha256: sha.to_string(),
            },
        );
    }

    /// Revisão: manda a cena com todas as gravações para cada participante na rede e,
    /// quando todos confirmarem (ou passado [`ESPERA_FINAL`]), toca a estreia para todos.
    fn cuidar_da_estreia(&self) {
        let estado = self.view().state;
        if estado != dubsim_session::SessionState::Review {
            if matches!(
                estado,
                dubsim_session::SessionState::CharacterSelection
                    | dubsim_session::SessionState::Recording
            ) {
                // próxima rodada: a estreia volta a ser preparada
                self.final_enviado.store(false, Ordering::SeqCst);
                self.estreia_tocada.store(false, Ordering::SeqCst);
                trava(&self.final_pendentes).clear();
            }
            return;
        }
        if !self.final_enviado.swap(true, Ordering::SeqCst) {
            let pares: Vec<PeerId> = {
                let v = self.view();
                trava(&self.enviados)
                    .keys()
                    .filter(|p| membro(&v, p))
                    .cloned()
                    .collect()
            };
            if let Some(bytes) = self.preparar_final() {
                for par in &pares {
                    if trava(&self.rede)
                        .send_file(par, FileId::new(ARQUIVO_FINAL), bytes.clone())
                        .is_ok()
                    {
                        trava(&self.final_pendentes).insert(par.clone());
                    }
                }
            }
            *trava(&self.final_desde) = Some(Instant::now());
        }
        let pronto = trava(&self.final_pendentes).is_empty()
            || trava(&self.final_desde).is_some_and(|t| t.elapsed() > ESPERA_FINAL);
        if pronto && !self.estreia_tocada.swap(true, Ordering::SeqCst) {
            let id = self.id_host();
            let _ = trava(&self.sessao).handle(&id, Command::PlayPremiere);
        }
    }

    /// Pacote final: a cena do anfitrião com todas as gravações (takes ativos).
    fn preparar_final(&self) -> Option<Vec<u8>> {
        let app = self.app.upgrade()?;
        let aberto = app.salvar().ok()?;
        let destino = self.pacote.with_extension("final.dub");
        dubsim_project::exportar_pacote(
            &PathBuf::from(&aberto.pasta),
            &aberto.projeto,
            &destino,
            true,
        )
        .ok()?;
        fs::read(&destino).ok()
    }

    /// Envia a cada participante os eventos que ele ainda não recebeu.
    fn descarregar(&self) {
        let pares: Vec<(PeerId, u64)> = trava(&self.enviados)
            .iter()
            .map(|(p, s)| (p.clone(), *s))
            .collect();
        for (par, depois) in pares {
            let (envelopes, participante) = {
                let s = trava(&self.sessao);
                let eh = membro(&s.view(), &par);
                (s.event_envelopes_since(depois), eh)
            };
            if !participante || envelopes.is_empty() {
                continue;
            }
            let ultimo = envelopes.last().map(|e| e.seq).unwrap_or(depois);
            if trava(&self.rede)
                .send(&par, para_bytes(&MensagemHost::Events { envelopes }))
                .is_ok()
            {
                trava(&self.enviados).insert(par, ultimo);
            }
        }
    }
}

/// Participante ou espectador da sala (recebe eventos e a cena dublada).
fn membro(v: &SessionView, par: &PeerId) -> bool {
    v.participants
        .iter()
        .chain(v.spectators.iter())
        .any(|x| x.id.as_str() == par.as_str())
}

// ====================================================================== participante

pub struct ClienteLan {
    app: Weak<App>,
    id: ParticipantId,
    nome: String,
    /// Entrou como espectador (RF-SES-15): só assiste.
    espectador: bool,
    rede: Mutex<LanTransport>,
    anfitriao: Mutex<Option<PeerId>>,
    sessao_id: Mutex<Option<SessionId>>,
    seq: AtomicU64,
    replica: Mutex<Option<ReplicaSession>>,
    pasta: PathBuf,
    parar: AtomicBool,
    info: InfoSalaLan,
    /// Cena da sala já preparada aqui: (código, revisão, rodada).
    cena_preparada: Mutex<Option<(String, String, u64)>>,
    /// Último progresso informado ao anfitrião (para não mandar a cada bloco).
    progresso_informado: Mutex<u8>,
    ultimo_estado: Mutex<Option<dubsim_session::SessionState>>,
}

fn resolver_alvo(alvo: &str) -> Resultado<SocketAddr> {
    let alvo = alvo.trim();
    if alvo.contains(':') {
        return alvo
            .to_socket_addrs()
            .ok()
            .and_then(|mut a| a.next())
            .ok_or_else(|| format!("Endereço inválido: «{alvo}»."));
    }
    if alvo.parse::<std::net::IpAddr>().is_ok() {
        return format!("{alvo}:{PORTA_PADRAO}")
            .parse()
            .map_err(|_| format!("Endereço inválido: «{alvo}»."));
    }
    let codigo = alvo.to_uppercase();
    discovery::find(&codigo, Duration::from_secs(5))
        .map_err(|e| format!("Não foi possível procurar salas na rede: {e}"))?
        .ok_or_else(|| {
            format!("Nenhuma sala «{codigo}» encontrada na rede. Confira o código e se os dois PCs estão na mesma rede. No PC de quem hospeda, use \"Liberar no Firewall\" na sala; ou digite o endereço que aparece lá (ex.: 192.168.0.10:{PORTA_PADRAO}).")
        })
}

impl ClienteLan {
    pub fn entrar(
        app: &Arc<App>,
        alvo: &str,
        nome: &str,
        espectador: bool,
    ) -> Resultado<Arc<Self>> {
        let endereco = resolver_alvo(alvo)?;
        let sufixo = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.as_nanos() % 1_000_000_007)
            .unwrap_or_default();
        let id = ParticipantId::new(format!("p{sufixo:x}"));
        let rede = LanTransport::join(id.clone(), endereco).map_err(|e| {
            format!("Não foi possível conectar ao anfitrião em {endereco} ({e}). No PC de quem hospeda, use \"Liberar no Firewall\" na sala e tente de novo.")
        })?;
        let pasta = app.pastas.dados.join("lan").join(id.as_str());
        fs::create_dir_all(&pasta).map_err(|e| e.to_string())?;
        let cliente = Arc::new(Self {
            app: Arc::downgrade(app),
            id,
            nome: nome.to_string(),
            espectador,
            rede: Mutex::new(rede),
            anfitriao: Mutex::new(None),
            sessao_id: Mutex::new(None),
            seq: AtomicU64::new(0),
            replica: Mutex::new(None),
            pasta,
            parar: AtomicBool::new(false),
            info: InfoSalaLan {
                codigo: alvo.to_uppercase(),
                endereco: endereco.ip().to_string(),
                enderecos: vec![endereco.ip().to_string()],
                porta: endereco.port(),
            },
            cena_preparada: Mutex::new(None),
            progresso_informado: Mutex::new(0),
            ultimo_estado: Mutex::new(None),
        });
        let c = cliente.clone();
        thread::spawn(move || c.bombear());
        Ok(cliente)
    }

    pub fn info(&self) -> InfoSalaLan {
        self.info.clone()
    }

    /// Se este PC está assistindo agora (escolha no lobby ou entrada como espectador).
    pub fn espectador(&self) -> bool {
        self.view()
            .map(|v| v.spectators.iter().any(|x| x.id == self.id))
            .unwrap_or(self.espectador)
    }

    pub fn view(&self) -> Option<SessionView> {
        trava(&self.replica).as_ref().map(|r| r.view())
    }

    pub fn esperar_view(&self, limite: Duration) -> Option<SessionView> {
        let t = Instant::now();
        while t.elapsed() < limite {
            if let Some(v) = self.view() {
                if v.participants.iter().any(|p| p.id == self.id)
                    || v.spectators.iter().any(|p| p.id == self.id)
                {
                    return Some(v);
                }
            }
            thread::sleep(Duration::from_millis(50));
        }
        self.view()
    }

    pub fn encerrar(&self) {
        let _ = self.enviar(Command::Leave);
        thread::sleep(Duration::from_millis(100));
        self.parar.store(true, Ordering::SeqCst);
    }

    pub fn enviar(&self, cmd: Command) -> Resultado<()> {
        let sid = trava(&self.sessao_id)
            .clone()
            .ok_or("Ainda conectando ao anfitrião.")?;
        let host = trava(&self.anfitriao)
            .clone()
            .ok_or("Ainda conectando ao anfitrião.")?;
        let seq = self.seq.fetch_add(1, Ordering::SeqCst) + 1;
        let env: CommandEnvelope = Envelope::new(sid, seq, cmd);
        let json = env.to_json().map_err(|e| e.to_string())?;
        trava(&self.rede)
            .send(&host, json.into_bytes())
            .map_err(|e| e.to_string())
    }

    pub fn enviar_take(&self, linha: &Line, take: &Take, bytes: Vec<u8>) -> Resultado<()> {
        let host = trava(&self.anfitriao)
            .clone()
            .ok_or("Sem conexão com o anfitrião.")?;
        let id = FileId::new(format!("take/{}/{}/{}", linha.id, take.id, take.start_ms));
        trava(&self.rede)
            .send_file(&host, id, bytes)
            .map_err(|e| e.to_string())
    }

    fn bombear(self: Arc<Self>) {
        while !self.parar.load(Ordering::SeqCst) {
            let eventos = trava(&self.rede).poll();
            let mut mudou = false;
            for ev in eventos {
                match ev {
                    TransportEvent::PeerConnected { peer } => {
                        trava(&self.anfitriao).get_or_insert(peer);
                    }
                    TransportEvent::Message { from, bytes } => {
                        mudou |= self.ao_mensagem(&from, &bytes);
                    }
                    TransportEvent::FileProgress {
                        file_id,
                        received,
                        total,
                        ..
                    } if file_id.as_str() == ARQUIVO_CENA => {
                        let pct = (received * 100 / total.max(1)).min(99) as u8;
                        let mut ultimo = trava(&self.progresso_informado);
                        if pct >= ultimo.saturating_add(5) || (pct > 0 && *ultimo == 0) {
                            *ultimo = pct;
                            drop(ultimo);
                            let _ = self.enviar(Command::SceneStatus {
                                ready: false,
                                progress: pct,
                            });
                        }
                    }
                    TransportEvent::FileReceived {
                        from,
                        file_id,
                        bytes,
                        ..
                    } if file_id.as_str() == ARQUIVO_CENA => {
                        if self.guardar_cena(&bytes).is_ok() {
                            let _ = trava(&self.rede).acknowledge_file(&from, &file_id);
                            mudou = true;
                        }
                    }
                    TransportEvent::FileReceived {
                        from,
                        file_id,
                        bytes,
                        ..
                    } if file_id.as_str() == ARQUIVO_FINAL
                        && self.abrir_pacote(&bytes, ARQUIVO_FINAL, "final").is_ok() =>
                    {
                        let _ = trava(&self.rede).acknowledge_file(&from, &file_id);
                    }
                    _ => {}
                }
            }
            if mudou {
                if let Some(v) = self.view() {
                    self.preparar_cena(&v);
                }
                if let (Some(app), Some(v)) = (self.app.upgrade(), self.view()) {
                    app.emitir(evento::SESSAO, &v);
                }
            }
            thread::sleep(Duration::from_millis(20));
        }
    }

    fn ao_mensagem(&self, de: &PeerId, bytes: &[u8]) -> bool {
        trava(&self.anfitriao).get_or_insert(de.clone());
        let Ok(msg) = serde_json::from_slice::<MensagemHost>(bytes) else {
            return false;
        };
        match msg {
            MensagemHost::Ola { session_id } => {
                let primeira = trava(&self.sessao_id).replace(session_id).is_none();
                if primeira {
                    let participant = self.id.clone();
                    let name = self.nome.clone();
                    let protocol_version = dubsim_session::PROTOCOL_VERSION;
                    let _ = self.enviar(if self.espectador {
                        Command::Watch {
                            participant,
                            name,
                            protocol_version,
                        }
                    } else {
                        Command::Join {
                            participant,
                            name,
                            protocol_version,
                        }
                    });
                }
                false
            }
            MensagemHost::Events { envelopes } => {
                let mut r = trava(&self.replica);
                for env in envelopes {
                    match r.as_mut() {
                        None if env.seq == 1 => *r = ReplicaSession::new(&env.payload).ok(),
                        None => {}
                        Some(rep) => {
                            let _ = rep.apply_envelope(&env);
                        }
                    }
                }
                true
            }
            MensagemHost::Rejected { rejection, .. } => {
                eprintln!("[lan] comando recusado: {}", rejection.message);
                false
            }
            MensagemHost::PedirIndicada { cena, versao } => {
                let enviar = self
                    .app
                    .upgrade()
                    .and_then(|app| app.procurar_cena(&cena, &versao).map(|p| (app, p)))
                    .and_then(|(app, p)| app.pacote_da_biblioteca(&p).ok());
                if let Some(bytes) = enviar {
                    let _ = trava(&self.rede).send_file(de, FileId::new(ARQUIVO_INDICADA), bytes);
                }
                false
            }
        }
    }

    /// "Baixar a cena" (RF-LAN-14): pede o pacote ao anfitrião.
    pub fn baixar_cena(&self) -> Resultado<()> {
        let host = trava(&self.anfitriao)
            .clone()
            .ok_or("Sem conexão com o anfitrião.")?;
        *trava(&self.progresso_informado) = 0;
        let _ = self.enviar(Command::SceneStatus {
            ready: false,
            progress: 1,
        });
        trava(&self.rede)
            .send(
                &host,
                serde_json::to_vec(&MensagemCliente::PedirCena).expect("mensagem serializável"),
            )
            .map_err(|e| e.to_string())
    }

    /// "Indicar cena" (RF-LAN-15): manda os dados de uma cena da biblioteca deste PC.
    pub fn indicar_cena(&self, pasta: &std::path::Path) -> Resultado<()> {
        let p = dubsim_project::load(pasta).map_err(|e| e.to_string())?;
        if let Err(erros) = p.validate() {
            let lista: Vec<String> = erros.iter().map(|e| e.to_string()).collect();
            return Err(format!(
                "Essa cena ainda não pode ser jogada: {}",
                lista.join("; ")
            ));
        }
        self.enviar(Command::SuggestScene {
            scene: dubsim_domain::SceneId::new(p.id.as_str()),
            version: p.revision(),
            name: p.name.clone(),
            duration_ms: p.duration_ms,
            characters: p.characters.len() as u32,
            lines: p.lines.len() as u32,
        })
    }

    /// Cena recebida: fica na biblioteca deste PC e abre para a rodada.
    fn guardar_cena(&self, bytes: &[u8]) -> Resultado<()> {
        let app = self.app.upgrade().ok_or("App encerrado.")?;
        let pasta = app.importar_bytes_na_biblioteca(bytes)?;
        app.abrir_cena_para_rodada(&pasta, true)?;
        *trava(&self.cena_preparada) = None; // preparar_cena confere e avisa o anfitrião
        Ok(())
    }

    /// A cada mudança na sala: se a cena (ou a rodada) mudou, abre a cópia da
    /// biblioteca e avisa o anfitrião que tem a cena; se não tem, avisa que falta baixar.
    fn preparar_cena(&self, v: &SessionView) {
        use dubsim_session::SessionState as S;
        if v.spectators.iter().any(|x| x.id == self.id) {
            // espectador não baixa a cena: recebe a cena dublada na estreia; se voltar a
            // dublar, a cena é conferida de novo
            *trava(&self.cena_preparada) = None;
            return;
        }
        let anterior = trava(&self.ultimo_estado).replace(v.state);
        if matches!(anterior, Some(S::Review | S::Results)) && v.state == S::CharacterSelection {
            // próxima rodada: a cópia da cena volta a ser aberta sem os takes
            *trava(&self.cena_preparada) = None;
        }
        if !matches!(v.state, S::Lobby | S::CharacterSelection) {
            return;
        }
        // rodada = quantos eventos de "voltar à escolha" já houve; basta o estado + cena
        let rodada = v.applied_events;
        let chave = (
            v.script.scene.as_str().to_string(),
            v.script.version.clone(),
        );
        {
            let g = trava(&self.cena_preparada);
            if let Some((c, ver, _)) = g.as_ref() {
                if (c, ver) == (&chave.0, &chave.1) {
                    return;
                }
            }
        }
        let Some(app) = self.app.upgrade() else {
            return;
        };
        match app.procurar_cena(&chave.0, &chave.1) {
            Some(pasta) => {
                if app.abrir_cena_para_rodada(&pasta, true).is_ok() {
                    *trava(&self.cena_preparada) = Some((chave.0, chave.1, rodada));
                    let _ = self.enviar(Command::SceneStatus {
                        ready: true,
                        progress: 100,
                    });
                }
            }
            None => {
                let ja_baixando = v
                    .scene_status
                    .get(&self.id)
                    .is_some_and(|s| !s.ready && s.progress > 0);
                if !ja_baixando && v.scene_status.get(&self.id).is_none_or(|s| s.ready) {
                    let _ = self.enviar(Command::SceneStatus {
                        ready: false,
                        progress: 0,
                    });
                }
            }
        }
    }

    /// Guarda `bytes` como `arquivo`, importa em `pasta` e abre como cópia da sala.
    fn abrir_pacote(&self, bytes: &[u8], arquivo: &str, pasta: &str) -> Resultado<()> {
        let app = self.app.upgrade().ok_or("App encerrado.")?;
        let arquivo = self.pasta.join(arquivo);
        gravar_duravel(&arquivo, bytes)?;
        let destino = self.pasta.join(pasta);
        let _ = fs::remove_dir_all(&destino);
        dubsim_project::importar_pacote(&arquivo, &destino).map_err(|e| e.to_string())?;
        app.abrir_copia_lan(&destino)?;
        Ok(())
    }
}
