# 02 — Arquitetura

> Os requisitos estão nas especificações OpenSpec. Este documento explica como a arquitetura os atende. As decisões estão nos ADRs de `docs/adr/`.

## 1. Princípios

1. **Multiplayer desde o primeiro dia.** Single player é uma sessão de um jogador do mesmo núcleo usado no multiplayer (RF-SES-02, ADR-0004). **[Aprovado/Derivado]**
2. **Regras separadas do transporte.** O núcleo de sessão conversa com um contrato de transporte; local e LAN são implementações desse contrato (RF-SES-06). **[Aprovado]**
3. **Núcleo portável.** Domínio e aplicação não usam APIs do Windows; tudo que é plataforma fica atrás de portas (RNF-WIN-12, ADR-0005). **[Aprovado; padrão portas e adaptadores: Proposta]**
4. **Gravação nunca se perde.** Take vai para o disco antes de ser considerado concluído e só sai do participante depois de confirmado pelo host (RF-DUB-08, RF-SES-08, ADR-0007). **[Proposta]**
5. **Tauri 2.** Interface em React + TypeScript; domínio, sessão, áudio, efeitos, pontuação, projeto, exportação e rede em Rust (ADR-0006, ADR-0011). A interface só apresenta e envia comandos. **[Aprovado; divisão: Proposta]**

## 2. Camadas

```
┌──────────────────────────────────────────────────────────────────┐
│ Apresentação: Hub · Estúdio · Editor · Resultados · Lobby LAN    │
│ (telas, entrada de teclado/controle, mapeamento por jogador)     │
├──────────────────────────────────────────────────────────────────┤
│ Aplicação: casos de uso (gravar take, mover take, exportar...)   │
│            Núcleo de sessão (comandos → validação → eventos)     │
│            Serviço de pontuação · Serviço de progressão          │
├──────────────────────────────────────────────────────────────────┤
│ Domínio (puro, sem I/O): Cena · Fala · Personagem · Take ·       │
│   Timeline · Projeto · Sessão · Regras de pontuação · Perfil     │
├──────────────────────────────────────────────────────────────────┤
│ Portas (interfaces):                                             │
│   AudioInput · AudioOutput · VideoPlayback · SceneClock ·        │
│   Storage · ProjectRepository · Exporter · Transport ·           │
│   FileTransfer · Discovery · PlatformInfo · Log ·                │
│   EffectEngine · (PluginHost: pós-MVP)                           │
├──────────────────────────────────────────────────────────────────┤
│ Adaptadores: Windows (áudio, vídeo, arquivos, firewall, info)    │
│   Transporte local (mesmo processo) · Transporte LAN (rede)      │
│   Exportador (codificador de vídeo) · Futuro: Linux, macOS       │
└──────────────────────────────────────────────────────────────────┘
```

Regra de dependência: cada camada só depende das camadas abaixo dela; o domínio não depende de nada. Os adaptadores implementam as portas e são injetados na inicialização. **[Proposta]**

## 3. Módulos e capacidades

| Módulo | Capacidade OpenSpec | Responsabilidade |
|---|---|---|
| `domain` | todas | Entidades e regras puras |
| `session` | `session-core` | Máquina de estados da sessão, validação de comandos, eventos, consolidação |
| `transport-local` | `session-core`, `local-multiplayer` | Entrega de comandos e eventos no mesmo processo |
| `transport-lan` | `lan-multiplayer` | Mensagens confiáveis, transferência de arquivos, descoberta, reconexão |
| `recording` | `dubbing-engine`, `audio-devices` | Pré-roll, captura, compensação de latência, gravação durável do take |
| `playback` | `dubbing-engine`, `timeline-editor` | Vídeo e mixagem sincronizados ao relógio da cena |
| `editor` | `timeline-editor` | Operações não destrutivas sobre a timeline, histórico de desfazer |
| `project` | `project-persistence` | Manifesto versionado, gravação atômica, migração, recuperação |
| `export` | `project-persistence` | Mixagem final e codificação de vídeo e áudio |
| `effects` | `voice-effects` | Cadeia de efeitos nativos, predefinições, render igual na pré-visualização e na exportação |
| `plugin-host` (pós-MVP) | — | Processo separado para VST3/CLAP; ver B1 em `08-backlog-pos-mvp.md` |
| `scoring` | `scoring-progression` | Detecção de voz, componentes da nota, regras versionadas |
| `progression` | `scoring-progression` | Perfis, experiência, níveis, desafios, histórico |
| `platform-windows` | `windows-platform`, `audio-devices` | Adaptadores Windows, permissão de microfone, firewall, caminhos padrão |
| `ui` | `hybrid-experience` | Telas e fluxo guiado |

## 4. Núcleo de sessão (ADR-0004)

### 4.1 Modelo

- **Sessão**: id, versão do protocolo, cena (id e versão), host, participantes, atribuições, estado, progresso por fala.
- **Comando**: intenção de um participante (entrar, escolher personagem, iniciar take, concluir gravação, encerrar gravação, mover take na revisão...).
- **Evento**: fato confirmado pelo host (participante entrou, personagem atribuído, take entregue, estado mudou...).
- O host valida cada comando contra o estado e as regras e só então emite eventos. Participantes aplicam apenas eventos (RF-SES-04).

### 4.2 Estados (RF-SES-03) [Proposta]

```
lobby → selecao_personagens → gravacao → consolidacao → revisao → resultados → encerrada
           ↑______________________|  (host pode voltar à seleção antes de qualquer take)
```

### 4.3 Como cada modo usa o núcleo

| Modo | Host | Participantes | Transporte | Entrada |
|---|---|---|---|---|
| Single player | o próprio jogador | 1 | local | teclado, mouse, controle |
| Local (mesmo PC) | o próprio computador | 2, cada um com perfil e dispositivos | local | controle compartilhado ou dividido (RF-LOC-05) |
| LAN | computador que criou a sala | 2 a 4 [Proposta], um por computador | LAN | cada computador com sua entrada |

No modo local, os dois participantes vivem no mesmo processo. O transporte local entrega os comandos ao host sem rede, e o mapeamento de entrada decide de qual jogador é cada comando.

### 4.4 Contrato de transporte (RF-SES-06)

- `send(mensagem)`: entrega ordenada e confiável ao destino.
- `onMessage(handler)`.
- `sendFile(id, arquivo, hash)` e `onFileReceived`, com confirmação do host e retomada.
- `onPeerConnected` e `onPeerDisconnected`.
- Uma única suíte de testes de contrato roda contra o transporte local e o LAN. Também roda contra um transporte de teste que injeta atraso, perda e queda.

## 5. Gravação e sincronia (ADR-0007)

1. Cada computador reproduz a cena localmente, guiado pelo **relógio da cena** (posição em ms desde o início do vídeo).
2. Ao gravar, o take registra a posição na cena do primeiro sample capturado, descontada a latência de entrada e saída calibrada do par de dispositivos (RF-AUD-05).
3. O take é escrito em disco como PCM sem perdas e sincronizado com o disco antes de aparecer como concluído (RF-DUB-08).
4. No multiplayer, o arquivo é enviado ao host com hash. O host confirma, e só então o participante marca o take como entregue (RF-SES-08).
5. Como a posição vem do relógio local da cena, a latência de rede não afeta a sincronia (RF-LAN-05).

## 6. Efeitos de voz (ADR-0010) [Proposta]

```
take.wav (nunca alterado) ─► cadeia do take ─► cadeia da faixa ─► mix ─┬─► pré-visualização / retorno no fone
                                  │                                     └─► exportação (mesmo motor)
pontuação ◄── take.wav sem efeitos
```

- Efeitos são dados (tipo, parâmetros, ordem, bypass) guardados no manifesto do projeto.
- No MVP só há efeitos nativos, em Rust. A cadeia trata cada efeito como tipo + parâmetros + estado, para que plugins de terceiros (pós-MVP) entrem como um tipo novo, num processo separado.
- No multiplayer, a configuração de efeitos viaja com o take; o host aplica no projeto consolidado (RF-FX-13).

## 7. Pontuação (ADR-0008) [Proposta]

- **Sincronia**: diferença entre o início e o fim da voz detectada e a janela da fala, com tolerância e penalidade configuráveis.
- **Cobertura**: fração da janela da fala com voz detectada.
- **Qualidade técnica**: saturação e nível médio dentro da faixa.
- Nota = soma ponderada, com pesos na configuração versionada. A detecção de voz é determinística (sem aleatoriedade), então o mesmo arquivo dá a mesma nota (RF-SCO-01).

## 8. Projeto e formatos (ADR-0009) [Proposta]

```
MeuProjeto.dubproj/
  manifest.json        # versão do formato, cena (id, versão), takes, edições, notas
  takes/<take-id>.wav  # PCM mono sem perdas
  autosave/            # snapshots para recuperação
```

- Manifesto gravado em arquivo temporário e depois trocado de forma atômica (RF-PRJ-03).
- Migrações de formato encadeadas: v1 → v2 → … (RF-PRJ-05).
- Pacote de cena: vídeo, trilha M&E, trilha guia opcional, roteiro (personagem, início, fim, texto), id e versão (RF-DUB-01).

## 9. Requisitos de Windows

| Tema | Requisito | Abordagem |
|---|---|---|
| Versões | RNF-WIN-01 e 02 | Windows 10 22H2 e Windows 11 x64; verificação no instalador |
| Hardware mínimo | RNF-WIN-03 | **A definir na validação V8** da change `setup-project-foundation` (medido, não estimado) |
| Instalador | RF-WIN-04 e 05 | Instalação por usuário, sem administrador, dependências embutidas, atualização preservando dados |
| Assinatura | RNF-WIN-06 | Certificado de assinatura de código para versões públicas; custo e fornecedor levantados antes da Fase 6 |
| Microfone | RF-WIN-07 | Detectar acesso negado e orientar para Configurações > Privacidade e segurança > Microfone, opção de aplicativos da área de trabalho **[Verificado]** |
| Firewall | RF-WIN-08 | Regra criada pelo instalador ou pedida na primeira hospedagem, porta configurável |
| Áudio | RF-AUD-* | cpal sobre WASAPI, host padrão no Windows **[Verificado]**; relógio mestre no fluxo de saída; calibração por par de dispositivos; latência medida na validação V2 |
| Vídeo | RF-DUB-04, RF-EDT-02 | MP4 H.264 num `<video>` mudo do WebView2, escravizado ao relógio de áudio; o Edge suporta H.264 **[Verificado]**; seek e sincronia confirmados na validação V1 |
| Exportação | RF-PRJ-06 | FFmpeg LGPL como sidecar: copia o vídeo H.264 da cena sem recodificar e codifica só o áudio final; validação V4 |
| Dados | RNF-WIN-10 | Projetos em Documentos; perfis, configuração e logs na pasta de dados do aplicativo do usuário |
| Escala | RNF-WIN-09 | Interface com suporte a DPI de 100% a 200% |

## 10. Preparação para Linux e macOS

- Só os adaptadores de `platform-windows` e o instalador são específicos do Windows.
- A integração contínua roda os testes do núcleo também em Linux desde a Fase 0 (RNF-WIN-12).
- Caminhos, separadores e nomes de dispositivos passam pela porta `PlatformInfo` e `Storage`.
- Nenhum formato de arquivo do produto (projeto, cena, perfil) depende do sistema operacional.

## 11. Dependências técnicas identificadas

| # | Dependência | Usada por | Situação |
|---|---|---|---|
| T1 | Tecnologia base | Todos os adaptadores e a interface | **Resolvida**: Tauri 2 (ADR-0006); arquitetura de implementação no ADR-0011 |
| T2 | Reprodução de vídeo com seek preciso e formato das cenas | RF-DUB-04, RF-EDT-02 | MP4 H.264 no WebView2, escravizado ao relógio de áudio; validação V1 |
| T3 | Captura de áudio de baixa latência e enumeração de dispositivos a quente | RF-AUD-01 a 06 | cpal/WASAPI; validações V2 (impulso) e V3 (conexão a quente) |
| T4 | Exportação MP4 e licença de distribuição | RF-PRJ-06 | FFmpeg LGPL como sidecar, vídeo copiado sem recodificar; `h264_mf` (Media Foundation) se for preciso recodificar **[Verificado]**; patentes de H.264/AAC a revisar antes da versão pública **[A verificar]** |
| T5 | Ferramenta de instalador por usuário | RF-WIN-04 e 05 | NSIS do Tauri em modo por usuário (instala em `%LOCALAPPDATA%`) **[Verificado]**; validação V6 |
| T6 | Certificado de assinatura de código | RNF-WIN-06 | Custo a levantar antes da Fase 6 |
| T7 | Transporte LAN: mensagens confiáveis, arquivos, descoberta | RF-LAN-*, RF-SES-06 a 08 | Rust: TCP + anúncio UDP **[Proposta]**; validação V7 |
| T8 | Detecção de atividade de voz determinística | RF-SCO-01 | Implementação própria ou biblioteca; a verificar |
| T9 | Conteúdo: cenas com trilha M&E e direitos de uso | RF-DUB-01 | Em aberto: Q2 e Q3 da visão |
| T11 | Algoritmo de autotune (detecção de afinação e correção) | RF-FX-02 | Implementação própria em Rust **[Proposta]**; qualidade avaliada na validação V5 |
| T12 | Host de plugins VST3/CLAP fora do processo | Pós-MVP (B1) | VST 3 (desde a 3.8) e CLAP sob licença MIT **[Verificado]**; fora do MVP |
| T10 | Runtime WebView2 | Toda a interface | Recebe atualizações no Windows 10 22H2 até pelo menos outubro de 2028 **[Verificado]**; embutido no instalador em modo offline |
| T13 | Ambiente de desenvolvimento Windows | Build e execução | Microsoft C++ Build Tools ("Desktop development with C++"), WebView2, Rust **[Verificado]** e Node.js LTS; repositório fora do OneDrive recomendado (ADR-0011) |
| T14 | Repositório Git e CI | Todas as fases | Repositório no GitHub para o CI Linux + Windows; a criar |

## Fontes

- ADR-0011 (fontes de cpal, sidecar, FFmpeg, NSIS e pré-requisitos do Tauri)
- Microsoft — Problemas de reprodução de vídeo no Edge (H.264): https://learn.microsoft.com/troubleshoot/microsoft-edge/development/video-playback-issues
- cpal — host WASAPI: https://docs.rs/crate/cpal/0.15.3/source/src/host/wasapi/mod.rs

- Comparativo de tecnologias (com fontes de áudio e plugins): `docs/07-comparativo-tecnologias.md`
- Steinberg — VST 3 License: https://steinbergmedia.github.io/vst3_dev_portal/pages/VST+3+Licensing/VST3+License
- CLAP — An Open License: https://cleveraudio.org/1-feature-overview/_open_licnese/

- Electron — Farewell, Windows 7/8/8.1: https://electronjs.org/blog/windows-7-to-8-1-deprecation-notice
- Windows Latest — Edge e WebView2 no Windows 10 até outubro de 2028 (cita documento de suporte da Microsoft): https://windowslatest.com//2025/08/10/microsoft-wont-end-support-for-chromium-edge-and-pwas-on-windows-10-until-october-2028/
- Microsoft — Permissões do microfone no Windows: https://support.microsoft.com/en-us/windows/turn-on-app-permissions-for-your-microphone-94991183-f69d-b4cf-4679-c98ca45f577a
