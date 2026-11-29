# Tasks

Marcação: **(Windows)** = tarefa executada pelo responsável do produto no PC Windows ou pelo CI Windows; as demais o assistente executa.

## 1. Repositório e ambiente

- [x] 1.1 Confirmar a pasta definitiva do repositório (recomendado `C:\dev\dubsim`, fora do OneDrive) e mover o conteúdo atual se aprovado; verificar com `openspec validate --all --strict` na pasta nova
- [x] 1.2 Inicializar o Git com `.gitignore` (`target/`, `node_modules/`, `dist/`, `spikes/**/target/`, binários do FFmpeg) e fazer o primeiro commit; verificar com `git status` limpo
- [ ] 1.3 (Windows) Instalar os pré-requisitos do README (C++ Build Tools, Rust, Node.js LTS) e colar a saída de `rustc --version`, `cargo --version` e `node --version`; verificar que os três respondem

## 2. Workspace Rust e domínio

- [x] 2.1 Criar o workspace Cargo com `crates/dubsim-domain`, `crates/dubsim-session` e `crates/dubsim-transport`; verificar com `cargo build --workspace` e `cargo clippy --workspace -- -D warnings` sem erros
- [x] 2.2 Implementar os identificadores, tempos em milissegundos e a validação básica de roteiro (base de RF-DUB-02) em `dubsim-domain`; verificar com testes unitários nomeados pelo ID do requisito
- [x] 2.3 Implementar o envelope de protocolo versionado com serde (RF-SES-07); verificar com testes de ida e volta da serialização e de recusa de versão incompatível

## 3. Núcleo de sessão

- [x] 3.1 Implementar estados e transições com recusa de comando inválido sem alterar o estado (RF-SES-03); verificar com testes de cada transição válida e de comandos inválidos por estado
- [x] 3.2 Implementar host autoritativo e atribuição de personagens (RF-SES-04, RF-SES-05), inclusive o bloqueio de início da gravação com personagem sem dono; verificar com os cenários de `session-core` como testes
- [x] 3.3 Implementar o modelo único de sessão e o single player como sessão de um participante (RF-SES-01, RF-SES-02); verificar com teste que compara a sequência de estados de uma sessão de 1 e de 2 participantes
- [x] 3.4 Implementar o registro de eventos da sessão sem áudio (RF-SES-12); verificar com teste que lê o log de uma sessão concluída e encontra estados, recusas e entregas

## 4. Transportes e suíte de contrato

- [x] 4.1 Definir o trait `Transport` com mensagens ordenadas e confiáveis e envio de arquivo com hash e confirmação; verificar com `cargo doc` gerando a documentação do trait sem avisos
- [x] 4.2 Implementar `LocalTransport` em memória; verificar com testes de ordem e entrega
- [x] 4.3 Implementar `TestTransport` com atraso, perda com retransmissão, duplicação, queda e reconexão controlados por semente; verificar com testes que reproduzem o mesmo roteiro com a mesma semente
- [x] 4.4 Implementar a suíte de contrato genérica e executá-la contra `LocalTransport` e `TestTransport` (RF-SES-06), incluindo convergência após falhas (RF-SES-04) e recusa de arquivo com hash inválido (RF-SES-08); verificar com `cargo test --workspace` verde

## 5. App Tauri mínimo

- [x] 5.1 Criar `apps/desktop` com Tauri 2 + React + TypeScript + Vite, com `src-tauri` dependendo dos crates do núcleo; verificar com `npx tsc --noEmit` sem erros
- [x] 5.2 Expor o comando `criar_sessao_single` e o evento `sessao_atualizada`, com o Hub mínimo mostrando o estado da sessão em pt-BR; verificar com teste Vitest do componente do Hub
- [ ] 5.3 (Windows) Rodar `npm run tauri dev` em Windows 10 22H2 e Windows 11, criar uma sessão single player e anotar o resultado; verificar que o Hub mostra o estado "lobby" vindo do Rust

## 6. Validações técnicas do Tauri (spikes/)

- [ ] 6.1 V1 vídeo: escrever o protótipo com relógio de áudio (cpal) e `<video>` H.264 1080p30 mudo escravizado a ele, com 50 seeks aleatórios e reprodução de 3 minutos; (Windows) medir e registrar no ADR-0006 (C2); verificar erro de seek ≤ 1 quadro, deriva ≤ 1 quadro e quadros descartados ≤ 1%
- [ ] 6.2 V2 latência: escrever o teste de impulso com cpal/WASAPI e a calibração; (Windows) medir com 3 pares de dispositivos e registrar (C3); verificar desvio ≤ 20 ms após calibração
- [ ] 6.3 V3 conexão a quente: escrever o protótipo de listagem contínua de dispositivos; (Windows) conectar e remover um microfone USB e registrar (C4); verificar dispositivo novo listado em ≤ 5 s
- [ ] 6.4 V4 exportação: escrever o protótipo que copia o vídeo da cena e codifica o áudio mixado em AAC com FFmpeg LGPL como sidecar; (Windows) abrir o MP4 no aplicativo de mídia padrão do Windows 10 e 11 e registrar (C5) com a origem e a licença do build do FFmpeg; verificar duração igual à da cena com diferença ≤ 1 quadro
- [ ] 6.5 V5 efeitos: escrever compressor, reverb e autotune de protótipo em Rust e o render offline; (Windows) rodar 4 faixas x 3 efeitos e comparar render offline com tempo real (C12, C14); verificar ausência de falhas de buffer, diferença < -60 dB e avaliação do autotune com 10 gravações registrada no ADR-0010
- [ ] 6.6 V6 instalador: configurar NSIS por usuário com WebView2 offline; (Windows) instalar e desinstalar em VM limpa sem internet com conta padrão e registrar tamanho e memória (C7, C10); verificar instalação sem pedido de administrador
- [ ] 6.7 V7 LAN: escrever o protótipo TCP com envio de 20 takes com hash; (Windows) rodar entre 2 computadores da mesma rede e registrar o comportamento do Firewall (C6); verificar os 20 takes íntegros
- [ ] 6.8 V8 hardware mínimo: (Windows) repetir V1, V2 e V5 numa máquina modesta e registrar a configuração como mínimo publicado em `docs/02-arquitetura.md` (RNF-WIN-03); verificar que nenhum valor ficou "a definir"
- [ ] 6.9 Consolidar as validações no ADR-0006; se algum critério eliminatório falhar sem contorno, registrar e reavaliar o plano B antes da Fase 1; verificar a tabela de validações sem linhas vazias

## 7. CI e instalador

- [ ] 7.1 Criar `.github/workflows/ci.yml` com o job `core` (Ubuntu: fmt, clippy, test) e o job `desktop` (Windows: tsc, Vitest, `tauri build` com o instalador como artefato); verificar com o pipeline verde no GitHub (depende do repositório criado pelo responsável do produto)
- [ ] 7.2 Configurar em `tauri.conf.json` o NSIS em modo por usuário e o WebView2 em modo offline; verificar que o job `desktop` publica o instalador

## 8. Documentação

- [ ] 8.1 Atualizar ADR-0006 (validações), ADR-0011 (ajustes vindos dos protótipos), `docs/02-arquitetura.md` (hardware mínimo) e `docs/05-criterios-de-aceitacao.md` (Fase 0); verificar com `openspec validate --all --strict` e com os critérios da Fase 0 marcados

## Workflow follow-up

- Arquivar esta change quando os critérios da Fase 0 estiverem aceitos (marco M0).
- Propor a change da Fase 1 (`add-audio-device-setup`).
