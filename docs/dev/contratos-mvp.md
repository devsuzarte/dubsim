# Contratos entre as frentes do MVP — change `build-mvp`

Escrito em 29/11/2026. Telas aprovadas: <https://claude.ai/artifact/VWU4MwR4hQMuaiiyBM2fm4>
(Início, Editor, Estúdio, Sala, Resultado). Este documento fixa o que cada frente entrega e
consome. Mudar um item marcado CONTRATO exige atualizar este arquivo e avisar a Integração.

## 1. Donos das pastas

| Frente | Pastas | Não toca em |
|---|---|---|
| P — Projeto | `crates/dubsim-project/` (exceto `model.rs` e `edit.rs`, que são CONTRATO) | resto |
| A — Áudio e mídia | `crates/dubsim-audio/`, `crates/dubsim-media/`, `crates/dubsim-effects/` | resto |
| S — Pontuação e rede | `crates/dubsim-scoring/`, `crates/dubsim-net/` | resto |
| U — Interface | `apps/desktop/src/` (exceto `tipos/` e `servicos/nucleo.ts`), `apps/desktop/package.json`, `index.html`, `vite.config.ts` | `src-tauri/` |
| Integração | `apps/desktop/src-tauri/`, `apps/desktop/src/tipos/`, `apps/desktop/src/servicos/nucleo.ts`, `Cargo.toml` raiz, `docs/`, `openspec/` | — |

Regras comuns: CLAUDE.md; testes com o ID do requisito no nome; `cargo fmt`, `cargo clippy
--all-targets -- -D warnings` e `cargo test` limpos na sua crate; nenhuma dependência copyleft
(GPL/LGPL/AGPL) linkada; textos de interface e documentação em PT-BR.

## 2. Tipos já escritos (CONTRATO)

- `crates/dubsim-project/src/model.rs`: `Project`, `VideoRef`, `MediaSource`, `AudioLayer`,
  `LayerKind`, `Clip`, `Take`, `StoredScore`, ids `ProjectId`, `LayerId`, `ClipId`, `SourceId`.
- `crates/dubsim-project/src/edit.rs`: `Edit`.
- `crates/dubsim-effects`: `CadeiaConfig`, `EfeitoConfig`, `TipoEfeito` (formato da V5).
- Espelhos TypeScript: `apps/desktop/src/tipos/projeto.ts`, `tipos/estudio.ts`, `tipos/sessao.ts`.
- Interface da ponte: `apps/desktop/src/servicos/nucleo.ts` (`Nucleo`, `COMANDOS`, `EVENTOS`).

## 3. API Rust esperada pela Integração

### 3.1 `dubsim-project` (Frente P)

```rust
pub struct Editor { .. }                       // dono do Project + pilhas de desfazer/refazer
impl Editor {
    pub fn new(project: Project) -> Self;
    pub fn project(&self) -> &Project;
    pub fn apply(&mut self, edit: Edit) -> Result<(), EditError>;   // desfazível
    pub fn undo(&mut self) -> bool;  pub fn redo(&mut self) -> bool; // >= 100 passos (RF-EDT-07)
    pub fn can_undo(&self) -> bool;  pub fn can_redo(&self) -> bool;
    pub fn is_dirty(&self) -> bool;  pub fn mark_saved(&mut self);
    /// Take novo vira o ativo da fala (RF-DUB-07). Não entra no desfazer.
    pub fn add_take(&mut self, take: Take, source: MediaSource) -> Result<(), EditError>;
    pub fn set_take_score(&mut self, take: &TakeId, score: StoredScore) -> Result<(), EditError>;
}
pub enum EditError { .. }  // thiserror; mensagem em PT-BR pronta para a interface

impl Project {
    /// Projeto novo a partir de MP4 importado (RF-EDT-10): uma camada "Áudio original"
    /// (LayerKind::Original) com um clipe do arquivo inteiro; sem personagens nem falas.
    pub fn from_import(id: ProjectId, name: String, video: VideoRef, original: MediaSource) -> Self;
    pub fn to_script(&self) -> dubsim_domain::Script;   // para o núcleo de sessão
    pub fn validate(&self) -> Result<(), Vec<ProjectError>>; // RF-DUB-02 + clipes válidos
    /// Plano de mixagem: QUEM toca, QUANDO e com que ganho/efeitos. Regra de negócio aqui;
    /// a Frente A só executa o plano.
    pub fn mix_plan(&self, purpose: MixPurpose) -> MixPlan;
}
pub enum MixPurpose {
    Editor,                                  // respeita mudo/solo; takes ativos tocam
    Rehearsal { line: LineId },              // tudo, com a voz original (ensaio, RF-DUB-04)
    Recording { line: LineId },              // sem a voz do personagem da fala (RF-DUB-04)
    Export,                                  // takes ativos substituem a voz original
}
pub struct MixPlan { pub duration_ms: Ms, pub items: Vec<MixItem> }
pub struct MixItem {
    pub source: SourceId, pub source_in_ms: Ms, pub start_ms: Ms, pub duration_ms: Ms,
    pub gain_db: f32,                         // clipe/take + camada somados
    pub effects: Vec<CadeiaConfig>,           // na ordem: do clipe/take, depois da camada
    pub mute_ranges: Vec<(Ms, Ms)>,           // trechos silenciados (tempo da timeline)
}
// persistência (RF-PRJ-01 a 05): arquivo `projeto.json` na pasta do projeto
pub fn save(dir: &Path, p: &Project) -> Result<(), PersistError>;       // temp + rename
pub fn load(dir: &Path) -> Result<Project, PersistError>;               // recusa versão futura
pub fn save_autosave(dir: &Path, p: &Project) -> Result<(), PersistError>;
pub fn recover(dir: &Path) -> Result<Option<Project>, PersistError>;    // autosave mais novo
```

Regras do `mix_plan` (mudo de voz original), revistas em 29/11/2026:
- Em `Editor`, `Recording` e `Export`, toda fala com take ativo tem a voz original (camada
  `Character { c }` do personagem e camada `Original`) muda na janela da fala, com margem de
  150 ms: o take substitui a voz. Personagem sem take mantém a voz original.
- `Recording { line }`: além disso, a fala gravada fica sem voz original e sem o próprio take.
- `Rehearsal { line }`: tudo com a voz original e sem takes (ensaio, RF-DUB-04).
- Mudo/solo valem em `Editor`; em `Export` valem mudo e volume, solo não; `Rehearsal` e
  `Recording` ignoram mudo e solo.

### 3.2 `dubsim-effects` (Frente A)

Já é a V5 promovida. Acrescentar só o necessário para mixagem estéreo (`Cadeia` por canal).

### 3.3 `dubsim-audio` (Frente A)

```rust
pub mod wav;    // read_wav(path) -> Audio { sample_rate, channels, samples: Vec<f32> };
                // WavRecorder: gravação incremental durável (RF-DUB-08): cabeçalho
                // atualizado e sync_all pelo menos a cada 1 s; finish() -> duração.
pub trait SourceLoader: Send + Sync { fn load(&self, id: &SourceId) -> Result<Arc<Audio>, AudioError>; }
pub struct FolderLoader { .. } // carrega <pasta>/<MediaSource.file>, com cache, a partir do Project
pub fn render(plan: &MixPlan, loader: &dyn SourceLoader, from_ms: Ms, to_ms: Ms, sample_rate: u32)
    -> Result<Vec<f32>, AudioError>;           // estéreo intercalado; transição de 5 ms nas bordas
pub fn peaks(audio: &Audio, points: usize) -> Vec<f32>;   // 0..1, para a forma de onda
pub fn write_wav(path: &Path, sample_rate: u32, channels: u16, samples: &[f32]) -> io::Result<()>;

pub struct AudioEngine { .. }                  // cpal; relógio mestre = amostras tocadas
impl AudioEngine {
    pub fn new(sink: Arc<dyn Fn(EngineEvent) + Send + Sync>) -> Result<Self, AudioError>;
    pub fn devices(&self) -> Devices;          // entradas e saídas com id estável e nome
    pub fn set_output(&self, id: Option<&str>) -> Result<(), AudioError>;
    pub fn set_input(&self, participant: &ParticipantId, id: Option<&str>) -> Result<(), AudioError>;
    pub fn load_mix(&self, stereo_48k: Arc<Vec<f32>>);   // mix pronto (render) a tocar
    pub fn play(&self, from_ms: Ms, until_ms: Option<Ms>);
    pub fn pause(&self);  pub fn seek(&self, ms: Ms);
    pub fn position_ms(&self) -> Ms;  pub fn is_playing(&self) -> bool;
    pub fn start_recording(&self, participant: &ParticipantId, path: &Path) -> Result<(), AudioError>;
    pub fn stop_recording(&self, participant: &ParticipantId) -> Result<RecordedTake, AudioError>;
    pub fn set_latency_ms(&self, ms: i64);     // compensação (RF-AUD-05)
}
pub enum EngineEvent { Clock { position_ms: Ms, playing: bool },          // ~30 por segundo
                       Level { participant: ParticipantId, rms_db: f32, peak_db: f32 },
                       DevicesChanged(Devices), Error(String) }
pub struct RecordedTake { pub path: PathBuf, pub timeline_start_ms: Ms, pub duration_ms: Ms, pub sample_rate: u32 }
```
- `RecordedTake.timeline_start_ms` = posição do relógio quando a gravação começou, já
  descontada a latência configurada.
- Dois microfones ao mesmo tempo (mesmo PC, RF-LOC-03): um gravador por participante.
- Abrir o microfone pelo id escolhido, nunca pelo "padrão" (V3).
- Lista de dispositivos verificada a cada 1 s; mudança gera `DevicesChanged` (RF-AUD-04).

### 3.4 `dubsim-media` (Frente A)

```rust
pub struct Ffmpeg { .. }
impl Ffmpeg {
    /// Ordem: variável DUBSIM_FFMPEG; ao lado do executável (`ffmpeg.exe` ou
    /// `ffmpeg-x86_64-pc-windows-msvc.exe`); PATH.
    pub fn locate() -> Result<Self, MediaError>;
    pub fn probe(&self, input: &Path) -> Result<MediaInfo, MediaError>;
    pub fn extract_audio(&self, input: &Path, out_wav: &Path, progress: &dyn Fn(f32), cancel: &AtomicBool)
        -> Result<(), MediaError>;               // WAV PCM 48 kHz estéreo
    pub fn export_mp4(&self, video: &Path, audio_wav: &Path, out: &Path, progress: &dyn Fn(f32),
        cancel: &AtomicBool) -> Result<(), MediaError>;   // -c:v copy + AAC; temp + rename
}
pub struct MediaInfo { pub duration_ms: Ms, pub video: Option<VideoInfo>, pub audio: Option<AudioInfo> }
pub struct VideoInfo { pub width: u32, pub height: u32, pub fps_num: u32, pub fps_den: u32, pub codec: String }
pub struct AudioInfo { pub sample_rate: u32, pub channels: u16 }
```

### 3.5 `dubsim-scoring` (Frente S)

```rust
pub struct Rules { pub version: u32, .. }  impl Rules { pub fn v1() -> Self; }
pub struct TakeWindow { pub line_start_ms: i64, pub line_end_ms: i64 } // relativo ao início do arquivo
pub struct TakeScore { pub total: u8, pub sync: u8, pub coverage: u8, pub technical: u8,
                       pub hint: String, pub rules_version: u32, pub voice_detected: bool }
pub fn score_take(mono: &[f32], sample_rate: u32, w: TakeWindow, rules: &Rules) -> TakeScore; // determinística
impl From<&TakeScore> for dubsim_project::StoredScore;
pub struct SceneScore { pub total: u8, pub grade: String }    // "S","A","B","C","D"
pub fn scene_score(lines: &[(Ms, Option<u8>)], rules: &Rules) -> SceneScore; // ponderada (RF-SCO-03)
pub struct ProfileStore { .. }   // JSON em uma pasta; perfis locais (RF-SCO-06 a 08)
impl ProfileStore {
    pub fn open(dir: &Path) -> Result<Self, ScoringError>;
    pub fn list(&self) -> Vec<Profile>;  pub fn create(&mut self, name: &str) -> Result<Profile, ScoringError>;
    pub fn get(&self, id: &str) -> Option<Profile>;
    pub fn record(&mut self, id: &str, entry: ResultEntry) -> Result<XpGain, ScoringError>;
}
pub fn challenges(scene: &SceneResultInput) -> Vec<ChallengeResult>;   // RF-SCO-05
```
Os nomes dos campos de `Profile` serializado seguem `Perfil` em `tipos/estudio.ts`.

### 3.6 `dubsim-net` (Frente S)

```rust
pub fn room_code() -> String;                                    // 6 caracteres sem ambíguos
pub struct LanTransport { .. }                                   // impl dubsim_transport::Transport
impl LanTransport {
    pub fn host(local: ParticipantId, port: u16) -> io::Result<Self>;    // 0 = porta livre
    pub fn join(local: ParticipantId, host_addr: SocketAddr) -> io::Result<Self>;
    pub fn local_addr(&self) -> SocketAddr;
}
pub mod discovery {   // UDP broadcast na sub-rede
    pub fn announce(code: &str, tcp_port: u16) -> io::Result<AnnounceHandle>;  // para no Drop
    pub fn find(code: &str, timeout: Duration) -> io::Result<Option<SocketAddr>>;
}
```
Precisa passar em `dubsim_transport::contract::run_all` (via `ContractNetwork` em loopback)
e na suíte `dubsim-contract-tests` como terceiro transporte.

## 4. Comandos e eventos Tauri (Integração ↔ Frente U)

Nomes em `servicos/nucleo.ts` (`COMANDOS`, `EVENTOS`). Retornos e eventos usam os tipos de
`tipos/*.ts`. Erros voltam como texto em PT-BR (rejeição da Promise).

| Comando | Argumentos | Retorno |
|---|---|---|
| `projeto_importar_mp4` | `caminhoMp4` | `ProjetoAberto` (projeto criado em Documentos\Simulador de Dublagem\<nome>) |
| `projeto_abrir` / `projeto_salvar` / `projeto_recentes` | `pasta` / — / — | `ProjetoAberto` / `ProjetoAberto` / `ProjetoResumo[]` |
| `biblioteca_listar` | — | `ProjetoResumo[]` (todos os projetos da pasta do app, RF-PRJ-11) |
| `pacote_importar` / `pacote_exportar` | `caminhoDub` / `destino`, `incluirGravacoes` | `ProjetoAberto` / — (RF-PRJ-09 e 10) |
| `editor_aplicar` / `editor_desfazer` / `editor_refazer` | `edicao` / — / — | `ProjetoAberto` |
| `midia_forma_de_onda` | `fonte`, `pontos` | `number[]` |
| `reproducao_tocar` / `_pausar` / `_posicionar` | `deMs`, `ateMs` / — / `ms` | — |
| `estudio_ouvir_original` / `estudio_ouvir_take` | `fala` / `take` | — |
| `dispositivos_listar` / `dispositivo_escolher_entrada` / `dispositivo_escolher_saida` | — / `participante`, `entradaId` / `saidaId` | `Dispositivos` / — / — |
| `sessao_iniciar` | `modo`, `jogadores` | `SessionView` |
| `sessao_lan_entrar` / `sessao_lan_info` | `codigoOuEndereco`, `nome` / — | `SessionView` / `InfoSalaLan \| null` |
| `sessao_comando` | `participante`, `comando` | `SessionView` |
| `gravacao_iniciar` / `gravacao_parar` | `participante`, `fala`, `ouvirOriginal?` (padrão `true`: voz original da fala toca como guia) / `participante` | — / `TakeGravado` |
| `cena_resultado` | — | `ResultadoCena` |
| `exportar_mp4` / `exportar_wav` / `exportar_cancelar` | `destino` / `destino` / — | — |
| `perfil_atual` / `perfis_listar` / `perfil_criar` / `perfil_escolher` | — / — / `nome` / `id` | `Perfil` / `Perfil[]` / `Perfil` / `Perfil` |

Eventos: `relogio` (`Relogio`, ~30/s), `nivel_entrada`, `gravacao_estado` (contagem 3-2-1 antes
de gravar), `sessao_atualizada`, `projeto_atualizado`, `exportacao_progresso`,
`dispositivos_mudaram`.

Fluxo de gravação: `gravacao_iniciar` toca a cena desde `fala.start_ms - 3000` (pré-roll,
RF-DUB-05) sem a voz do personagem, emite `gravacao_estado` com contagem 3, 2, 1, começa a
gravar no início do pré-roll e para sozinho em `fala.end_ms + 1000` (pós-roll) ou em
`gravacao_parar`. O take salvo é pontuado, entra no projeto como ativo e volta em `TakeGravado`.

Vídeo: a interface toca o `<video>` mudo e o escraviza ao evento `relogio` (correção por
`currentTime` quando a diferença passar de 1 quadro; a V1 mede isso no Windows).

## 5. Pacote de cena `.dub` (30/11/2026)

Arquivo ZIP (`crates/dubsim-project/src/pacote.rs`): `dub.json` (manifesto: `formato`, `versao`,
`nome`, `projeto_id`, `inclui_gravacoes`, `personagens`, `falas`, `duracao_ms`), `projeto.json` e os
arquivos de mídia nos mesmos caminhos relativos do projeto. Gravações só com `incluir_gravacoes`.
Importar cria uma pasta nova em `Documentos\Simulador de Dublagem`. Na LAN, a cena só vai para o
participante quando ele pede ("Baixar a cena", RF-LAN-14), como `cena.dub` (sem gravações). O instalador associa a extensão `.dub` ao app.

## Comandos novos (30/11/2026, noite)

| Comando | Argumentos | Retorno |
|---|---|---|
| `midia_importar_audio` | `caminho` | `ProjetoAberto` (faixa A nova, RF-EDT-19) |
| `biblioteca_remover` | `pasta` | — (apaga a pasta; só dentro da biblioteca) |
| `biblioteca_renomear` | `pasta`, `nome` | — |
| `lan_firewall_estado` | — | `bool \| null` (null fora do Windows) |
| `lan_firewall_liberar` | — | — (pede UAC) |
| `reproducao_tocar` | `deMs`, `ateMs?`, `comGravacoes?` (padrão `true`; o editor manda `false`) | — |

Edições novas: `mark_line { layer, start_ms, end_ms, character, text }` e `rename_project { name }`. `Clip` ganhou `line?` (a fala que o clipe é). `InfoSalaLan` ganhou `enderecos`.

## Revisão de 01/12/2026

Camadas: V1 → A0 (`kind: original`, voz guia) → F1.. (falas, só marcações, sem áudio) → A1..
(`kind: background`). Mixagem por finalidade (`MixPurpose`): `Scene` (editor, tudo, mudo/solo),
`Editor` (estreia e nota, sem A0), `Export` (sem A0), `Rehearsal`/`RecordingWithGuide` (só A0;
todas se não houver A0), `Recording` (sem A0).

Cena: `Script` ganhou `name`; `version` = impressão digital do conteúdo (`Project::revision()`,
FNV-1a 64 em hex); `scene` = `project.id`, que não muda ao editar. Mesma cena = mesmo
`scene` e `version`.

| Comando | Argumentos | Retorno |
|---|---|---|
| `sala_baixar_cena` | — | — (participante pede a cena; o progresso chega em `scene_status`) |
| `sala_indicar_cena` | `pasta` | `SessionView` (envia `suggest_scene`) |
| `sala_trocar_cena` | `pasta` | `SessionView` (anfitrião; envia `change_scene`) |
| `sala_usar_indicada` | `cena`, `versao` | `SessionView` (anfitrião; usa a da biblioteca ou pede a quem indicou) |
| `sessao_sair` | — | — (anfitrião fecha a sala; participante desconecta) |
| `perfil_renomear` | `nome` | `Perfil` |
| `perfil_foto` | `caminho \| null` | `Perfil` (PNG/JPG/WEBP/GIF até 4 MB, copiada para a pasta de dados; null tira) |

Comandos de sessão novos (`sessao_comando`): `scene_status { ready, progress }`,
`suggest_scene { scene, version, name, duration_ms, characters, lines }`,
`change_scene { script, ready }` e `new_round` (só o host). Recusa nova: `scene_not_ready`.
`SessionView` ganhou `script`, `scene_status` e `suggestions`. `Perfil` ganhou `avatar`
(caminho ou null); a interface não mostra nível nem XP.

Edições: `split_line { line, at_ms }`, `add_layer_from_source { source, name }`,
`delete_source { source }`, `rename_project { name }`. `mark_line` saiu (falas são marcações:
`add_line`/`update_line`). `Clip.line` ficou só para ler projetos antigos.

LAN: mensagens do host `PedirIndicada { cena, versao }`; do participante `PedirCena`; evento de
transporte `FileProgress { from, file_id, received, total }`.

## Revisão de 01/12/2026 (tarde)

| Comando | Argumentos | Retorno |
|---|---|---|
| `sessao_lan_entrar` | `codigoOuEndereco`, `nome`, `espectador?` (padrão `false`) | `SessionView` |
| `perfil_foto_preparar` | `caminho` | `string` (cópia na pasta de dados; PNG/JPG/WEBP/GIF até 10 MB) |
| `perfil_foto` | `original`, `recorte \| null` (`{x,y,w,h}` em pixels da imagem girada), `quartos?` | `Perfil` (256 × 256; GIF animado) |
| `biblioteca_capa` | `pasta`, `imagem \| null` | — (null = primeiro quadro do vídeo) |
| `aparencia_ler` / `aparencia_salvar` | — / `valor` | JSON da interface (`{versao, sistema, usuarios}`) / — |
| `aparencia_imagem_fundo` | `caminho` | `string` (cópia na pasta de dados, até 10 MB) |

Sessão: comando `watch { participant, name, protocol_version }` (espectador, qualquer estado
menos encerrada); eventos `spectator_joined` e `spectator_left`; recusa `spectator_only`.
`SessionView.spectators`. `Perfil.avatar_original`. `ProjetoResumo.capa` (caminho; a escolhida
`capa.*` ou `.miniatura.jpg` gerada do vídeo). `perfil_foto(caminho)` antigo saiu.
Interface: textos com `tr()` (`src/i18n`), dicionário en-US em `src/i18n/en.ts`; mensagens do
núcleo continuam em PT-BR.

## Revisão de 01/12/2026 (noite)

- Sessão: comando `set_role { spectator }` (lobby, escolha de personagens ou resultados),
  evento `role_changed { participant, spectator }`, recusa `host_must_dub`. `new_round` agora
  solta todos os personagens (`assignments` e `excluded` vazios).
- Mixagem: `Rehearsal`, `Recording` e `RecordingWithGuide` não tocam takes; nova finalidade
  `Take { take }` ("Ouvir minha voz", só o take). `estudio_ouvir_take` usa `Take`.
- Pacote `.dub`: leva `capa.*` da pasta da cena, se existir (opcional na importação).
- Interface: "Entrar em sala" é um popup do início (`sessao_lan_entrar` sem `espectador`);
  a escolha dublar/assistir é feita na sala com `set_role`.

