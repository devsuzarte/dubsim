//! Sessões de jogo no app: single player, mesmo PC e LAN passam pelo núcleo de sessão
//! (`dubsim-session`, CLAUDE.md regra 3). Aqui só se escolhe o modo e se liga o núcleo
//! ao áudio, ao projeto e ao transporte.

use std::fs;
use std::io::Write;
use std::path::Path;
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::{SystemTime, UNIX_EPOCH};

use dubsim_domain::{Line, ParticipantId, SessionId};
use dubsim_project::Take;
use dubsim_session::{
    Command, HostSession, RejectionCode, SessionConfig, SessionState, SessionView,
};
use dubsim_transport::Sha256Digest;

use crate::app::{evento, App, Resultado};
use crate::dto::{InfoSalaLan, JogadorLocal};
use crate::lan::{ClienteLan, HostLan};

fn trava<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    m.lock().unwrap_or_else(|e| e.into_inner())
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Modo {
    Sozinho,
    MesmoPc,
    LanHost,
    LanCliente,
}

impl Modo {
    pub fn de_texto(s: &str) -> Resultado<Self> {
        match s {
            "sozinho" => Ok(Modo::Sozinho),
            "mesmo_pc" => Ok(Modo::MesmoPc),
            "lan_host" => Ok(Modo::LanHost),
            _ => Err(format!("Modo de jogo desconhecido: «{s}».")),
        }
    }
}

enum Ativa {
    Local { modo: Modo, host: Box<HostSession> },
    Host(Arc<HostLan>),
    Cliente(Arc<ClienteLan>),
}

#[derive(Default)]
pub struct Sessoes {
    ativa: Mutex<Option<Ativa>>,
}

fn novo_id(prefixo: &str) -> SessionId {
    let ms = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis())
        .unwrap_or_default();
    SessionId::new(format!("{prefixo}-{ms}"))
}

/// Escreve o arquivo de forma durável (temporário + sync + rename).
pub fn gravar_duravel(caminho: &Path, bytes: &[u8]) -> Resultado<()> {
    let tmp = caminho.with_extension("parcial");
    let mut f = fs::File::create(&tmp).map_err(|e| e.to_string())?;
    f.write_all(bytes).map_err(|e| e.to_string())?;
    f.sync_all().map_err(|e| e.to_string())?;
    drop(f);
    fs::rename(&tmp, caminho).map_err(|e| e.to_string())
}

/// Antes de gravar: personagens sem dono ficam com a voz original (fora da sessão).
fn excluir_sem_dono(host: &mut HostSession) {
    let view = host.view();
    let id_host = host.host().clone();
    let sem_dono: Vec<_> = host
        .script()
        .characters
        .iter()
        .filter(|c| !view.assignments.contains_key(&c.id) && !view.excluded.contains(&c.id))
        .map(|c| c.id.clone())
        .collect();
    for c in sem_dono {
        let _ = host.handle(&id_host, Command::ExcludeCharacter { character: c });
    }
}

/// Aplica um comando local à sessão do anfitrião.
pub fn comando_no_host(host: &mut HostSession, de: &ParticipantId, cmd: Command) -> Resultado<()> {
    if matches!(cmd, Command::StartRecording) {
        excluir_sem_dono(host);
    }
    host.handle(de, cmd).map(|_| ()).map_err(|r| r.message)
}

impl Sessoes {
    pub fn view(&self) -> Option<SessionView> {
        match trava(&self.ativa).as_ref()? {
            Ativa::Local { host, .. } => Some(host.view()),
            Ativa::Host(h) => Some(h.view()),
            Ativa::Cliente(c) => c.view(),
        }
    }

    fn avisar(&self, app: &App) {
        if let Some(v) = self.view() {
            app.emitir(evento::SESSAO, &v);
        }
    }

    fn encerrar_anterior(&self) {
        if let Some(a) = trava(&self.ativa).take() {
            match a {
                Ativa::Host(h) => h.encerrar(),
                Ativa::Cliente(c) => c.encerrar(),
                Ativa::Local { .. } => {}
            }
        }
    }

    /// Cria a sessão no modo pedido com o roteiro do projeto aberto (RF-DUB-11).
    pub fn iniciar(
        &self,
        app: &Arc<App>,
        modo: Modo,
        jogadores: &[JogadorLocal],
    ) -> Resultado<SessionView> {
        let projeto = app.projeto_aberto()?.projeto;
        if let Err(erros) = projeto.validate() {
            let lista: Vec<String> = erros.iter().map(|e| e.to_string()).collect();
            return Err(format!(
                "A cena ainda não pode ser jogada: {}",
                lista.join("; ")
            ));
        }
        let script = projeto.to_script();
        let j0 = jogadores.first().ok_or("Informe ao menos um jogador.")?;
        // cada rodada começa do zero: as gravações da rodada anterior são descartadas
        app.nova_rodada()?;
        let id0 = ParticipantId::new(&j0.id);
        self.encerrar_anterior();
        let ativa = match modo {
            Modo::Sozinho => {
                let (mut host, _) = HostSession::new(
                    novo_id("sozinho"),
                    script.clone(),
                    id0.clone(),
                    &j0.nome,
                    SessionConfig::single_player(),
                );
                let _ = host.handle(&id0, Command::StartCharacterSelection);
                for c in &script.characters {
                    let _ = host.handle(
                        &id0,
                        Command::ClaimCharacter {
                            character: c.id.clone(),
                        },
                    );
                }
                let _ = host.handle(&id0, Command::StartRecording);
                Ativa::Local {
                    modo,
                    host: Box::new(host),
                }
            }
            Modo::MesmoPc => {
                let (mut host, _) = HostSession::new(
                    novo_id("mesmo-pc"),
                    script,
                    id0.clone(),
                    &j0.nome,
                    SessionConfig {
                        max_participants: 2,
                    },
                );
                if let Some(j1) = jogadores.get(1) {
                    let id1 = ParticipantId::new(&j1.id);
                    host.handle(
                        &id1,
                        Command::Join {
                            participant: id1.clone(),
                            name: j1.nome.clone(),
                            protocol_version: dubsim_session::PROTOCOL_VERSION,
                        },
                    )
                    .map_err(|r| r.message)?;
                }
                let _ = host.handle(&id0, Command::StartCharacterSelection);
                Ativa::Local {
                    modo,
                    host: Box::new(host),
                }
            }
            Modo::LanHost => Ativa::Host(HostLan::iniciar(
                app,
                novo_id("lan"),
                script,
                &j0.id,
                &j0.nome,
            )?),
            Modo::LanCliente => {
                return Err("Use «entrar na sala» para participar de uma sala LAN.".into())
            }
        };
        *trava(&self.ativa) = Some(ativa);
        self.avisar(app);
        self.view().ok_or_else(|| "Sessão não criada.".into())
    }

    pub fn entrar_lan(
        &self,
        app: &Arc<App>,
        alvo: &str,
        nome: &str,
        espectador: bool,
    ) -> Resultado<SessionView> {
        self.encerrar_anterior();
        let cliente = ClienteLan::entrar(app, alvo, nome, espectador)?;
        let view = cliente.esperar_view(std::time::Duration::from_secs(15));
        match view {
            Some(v) => {
                let info = cliente.info();
                app.guardar_sala_recente(&crate::dto::SalaRecente {
                    alvo: format!("{}:{}", info.endereco, info.porta),
                    codigo: info.codigo,
                    nome: nome.to_string(),
                    quando_ms: SystemTime::now()
                        .duration_since(UNIX_EPOCH)
                        .map(|d| d.as_millis() as u64)
                        .unwrap_or_default(),
                });
                *trava(&self.ativa) = Some(Ativa::Cliente(cliente));
                Ok(v)
            }
            None => {
                cliente.encerrar();
                Err("Conectou ao anfitrião, mas a sala não respondeu em 15 s. Confira se a sala ainda está aberta no outro PC e tente de novo.".into())
            }
        }
    }

    /// Se este PC está só assistindo (espectador, RF-SES-15).
    /// Na sala da rede, quem não tem personagem só assiste (inclusive o anfitrião).
    pub fn espectador(&self) -> bool {
        match trava(&self.ativa).as_ref() {
            Some(Ativa::Cliente(c)) => c.espectador(),
            Some(Ativa::Host(h)) => {
                let id = h.id_host();
                !h.view().assignments.values().any(|dono| dono == &id)
            }
            _ => false,
        }
    }

    pub fn info_lan(&self) -> Option<InfoSalaLan> {
        match trava(&self.ativa).as_ref()? {
            Ativa::Host(h) => Some(h.info()),
            Ativa::Cliente(c) => Some(c.info()),
            Ativa::Local { .. } => None,
        }
    }

    /// Testes: este PC "cai" (o app fecha sem avisar o anfitrião).
    #[cfg(test)]
    pub fn derrubar(&self) {
        if let Some(Ativa::Cliente(c)) = trava(&self.ativa).take() {
            c.derrubar();
        }
    }

    /// "Sair da sala": encerra a sessão (anfitrião fecha a sala; convidado desconecta).
    pub fn sair(&self) {
        self.encerrar_anterior();
    }

    /// RF-LAN-14: participante pede a cena da sala ao anfitrião.
    pub fn baixar_cena(&self) -> Resultado<()> {
        match trava(&self.ativa).as_ref() {
            Some(Ativa::Cliente(c)) => c.baixar_cena(),
            _ => Err("Só quem entrou numa sala baixa a cena.".into()),
        }
    }

    /// RF-LAN-15: participante indica uma cena da biblioteca dele.
    pub fn indicar_cena(&self, app: &App, pasta: &Path) -> Resultado<SessionView> {
        match trava(&self.ativa).as_ref() {
            Some(Ativa::Cliente(c)) => c.indicar_cena(pasta)?,
            _ => return Err("Só quem entrou numa sala indica cenas.".into()),
        }
        std::thread::sleep(std::time::Duration::from_millis(150));
        let v = self.view().ok_or("Sem sessão.")?;
        app.emitir(evento::SESSAO, &v);
        Ok(v)
    }

    /// RF-LAN-16: o anfitrião troca a cena sem fechar a sala.
    pub fn trocar_cena(&self, app: &App, pasta: &Path) -> Resultado<SessionView> {
        let h = match trava(&self.ativa).as_ref() {
            Some(Ativa::Host(h)) => h.clone(),
            _ => return Err("Só o anfitrião da sala troca a cena.".into()),
        };
        let v = h.trocar_cena(pasta)?;
        app.emitir(evento::SESSAO, &v);
        Ok(v)
    }

    /// RF-LAN-15: o anfitrião usa uma cena indicada.
    pub fn usar_indicada(&self, app: &App, cena: &str, versao: &str) -> Resultado<SessionView> {
        let h = match trava(&self.ativa).as_ref() {
            Some(Ativa::Host(h)) => h.clone(),
            _ => return Err("Só o anfitrião da sala escolhe a cena.".into()),
        };
        let v = h.usar_indicada(cena, versao)?;
        app.emitir(evento::SESSAO, &v);
        Ok(v)
    }

    /// Comando de sessão vindo da interface em nome de um jogador local.
    pub fn comando(
        &self,
        app: &Arc<App>,
        participante: &str,
        cmd: Command,
    ) -> Resultado<SessionView> {
        let de = ParticipantId::new(participante);
        {
            let mut g = trava(&self.ativa);
            match g.as_mut().ok_or("Nenhuma sessão ativa.")? {
                Ativa::Local { host, .. } => {
                    let nova = matches!(cmd, Command::NewRound);
                    comando_no_host(host, &de, cmd)?;
                    // nova rodada: tudo do zero (as gravações da rodada anterior saem)
                    if nova {
                        app.nova_rodada()?;
                    }
                    // estreia: ao entrar na revisão a cena montada toca sozinha (RF-EXP-08)
                    let v = host.view();
                    if v.state == SessionState::Review && v.premiere_plays == 0 {
                        let id = host.host().clone();
                        let _ = host.handle(&id, Command::PlayPremiere);
                    }
                }
                Ativa::Host(h) => h.comando_local(&de, cmd)?,
                Ativa::Cliente(c) => c.enviar(cmd)?,
            }
        }
        self.avisar(app);
        self.view().ok_or_else(|| "Nenhuma sessão ativa.".into())
    }

    /// Confere, pelo núcleo, se o jogador pode gravar a fala; sem sessão, cria a de single player.
    pub fn verificar_gravacao(
        &self,
        app: &Arc<App>,
        participante: &str,
        linha: &Line,
    ) -> Resultado<()> {
        let precisa_criar = match trava(&self.ativa).as_ref() {
            None => true,
            Some(Ativa::Local {
                modo: Modo::Sozinho,
                host,
            }) => host.state() != SessionState::Recording,
            _ => false,
        };
        if precisa_criar {
            let nome = app
                .perfil_atual()
                .map(|p| p.nome)
                .unwrap_or_else(|_| "Jogador 1".into());
            self.iniciar(
                app,
                Modo::Sozinho,
                &[JogadorLocal {
                    id: participante.into(),
                    nome,
                }],
            )?;
        }
        let view = self.view().ok_or("Nenhuma sessão ativa.")?;
        if view.state != SessionState::Recording {
            return Err(format!(
                "A gravação ainda não começou nesta sessão (estado: {}).",
                view.state.label_pt()
            ));
        }
        match view.assignments.get(&linha.character) {
            Some(dono) if dono.as_str() == participante => Ok(()),
            Some(_) => Err(format!(
                "A fala «{}» é de um personagem de outro jogador.",
                linha.id
            )),
            None => Err(format!(
                "O personagem da fala «{}» está sem dono e fica com a voz original.",
                linha.id
            )),
        }
    }

    /// Registra no núcleo o take gravado neste computador (ou envia ao anfitrião, na LAN).
    pub fn take_entregue(
        &self,
        app: &Arc<App>,
        participante: &str,
        linha: &Line,
        take: &Take,
        arquivo: &Path,
    ) -> Resultado<()> {
        let bytes = fs::read(arquivo).map_err(|e| e.to_string())?;
        let sha = Sha256Digest::of(&bytes).to_hex();
        let cmd = Command::RecordTakeDelivered {
            line: linha.id.clone(),
            take: take.id.clone(),
            participant: ParticipantId::new(participante),
            sha256: sha,
        };
        {
            let mut g = trava(&self.ativa);
            match g.as_mut() {
                None => {}
                Some(Ativa::Local { host, .. }) => {
                    let id_host = host.host().clone();
                    if let Err(r) = host.handle(&id_host, cmd) {
                        if r.code != RejectionCode::DuplicateTake {
                            return Err(r.message);
                        }
                    }
                }
                Some(Ativa::Host(h)) => h.comando_local(&h.id_host(), cmd)?,
                Some(Ativa::Cliente(c)) => c.enviar_take(linha, take, bytes)?,
            }
        }
        self.avisar(app);
        Ok(())
    }
}
