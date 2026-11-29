# ADR-0011 — Arquitetura de implementação no Tauri 2

- Status: Aceito (28/11/2026, no "pode começar" da implementação)
- Data: 28/11/2026
- Origem: proposta técnica derivada do ADR-0006 (Tauri 2), ADR-0004 (núcleo de sessão), ADR-0005 (portas e adaptadores), ADR-0007 (gravação local) e ADR-0010 (efeitos)

## Contexto
Com o Tauri escolhido, é preciso fixar onde cada responsabilidade vive (Rust ou interface web), como áudio e vídeo ficam sincronizados, como a exportação funciona e como o projeto é construído e testado.

## Decisão proposta

### 1. Divisão de responsabilidades
- **Rust** (fonte da verdade): domínio, núcleo de sessão, transportes, motor de áudio, efeitos, pontuação, projeto, exportação e rede LAN.
- **Interface** em **React + TypeScript** (build com Vite): só apresentação. Envia **comandos** ao Rust pelos comandos do Tauri e recebe **eventos** do Rust. Nenhuma regra de sessão, pontuação ou projeto fica no TypeScript.

### 2. Estrutura do repositório
```
dubsim/
  apps/desktop/
    src/                 # React + TypeScript (Hub, Estúdio, Editor, Resultados, Lobby)
    src-tauri/           # shell do app: comandos, eventos, injeção dos adaptadores
  crates/
    dubsim-domain/       # cena, fala, personagem, take, timeline, projeto (puro)       — Fase 0
    dubsim-session/      # comandos, eventos, estados, regras, consolidação          — Fase 0
    dubsim-transport/    # contrato Transport + LocalTransport + TestTransport        — Fase 0
    dubsim-audio/        # captura e reprodução, relógio da cena, calibração         — Fase 1
    dubsim-effects/      # autotune, reverb, compressor, cadeia                       — Fase 2
    dubsim-project/      # manifesto, gravação atômica, migração, exportação         — Fase 3
    dubsim-scoring/      # detecção de voz e notas                                    — Fase 4
    dubsim-transport-lan/# rede local                                                 — Fase 6
  spikes/                # protótipos descartáveis das validações da Fase 0
  docs/  openspec/
```
Só `apps/desktop/src-tauri` e `dubsim-audio` (adaptador) usam APIs de plataforma; os demais crates compilam e testam em Linux (RNF-WIN-12).

### 3. Áudio
- Captura e reprodução com **cpal**, que usa WASAPI como host padrão no Windows **[Verificado]** e permite ASIO como opção **[Verificado]** (fora do MVP).
- **Relógio mestre = fluxo de saída de áudio do Rust.** Toda posição da cena (takes, falas, pontuação) é medida nesse relógio, descontada a latência calibrada (RF-AUD-05).
- Mixagem (M&E + takes + efeitos) feita no Rust. O WebView não toca áudio da cena.

### 4. Vídeo
- O vídeo da cena toca num `<video>` **mudo** no WebView2, **escravizado ao relógio de áudio**: a interface recebe a posição do relógio e corrige o vídeo quando a diferença passar de meio quadro.
- Formato das cenas: MP4 com vídeo H.264. O Edge, base do WebView2, suporta H.264 **[Verificado]**; a reprodução com seek no WebView2 é confirmada na validação V1.

### 5. Pacote de cena
```
<cena>/
  scene.json   # id, versão, personagens, falas (personagem, início, fim, texto)
  video.mp4    # H.264, sem trilha de áudio ou com áudio ignorado
  me.wav       # música e efeitos, sem vozes
  guia.wav     # opcional: vozes originais
```

### 6. Exportação
- **FFmpeg** embarcado como sidecar do Tauri (`externalBin`, com o nome do binário seguido do target triple) **[Verificado]**, em build **LGPL** (sem componentes GPL).
- O vídeo H.264 da cena é **copiado sem recodificar** e só o áudio final (mixado pelo Rust) é codificado em AAC. Isso mantém a resolução da fonte (RF-PRJ-06) e evita recodificar vídeo.
- Se um dia for preciso recodificar vídeo, o codificador `h264_mf` do FFmpeg usa o codificador H.264 do Media Foundation do Windows **[Verificado]**, e o wrapper Media Foundation do FFmpeg é LGPL 2.1 **[Verificado]**.
- Licenciamento de patentes de H.264 e AAC para distribuição comercial: revisar antes da versão pública. **[A verificar]**

### 7. Efeitos
Implementação própria em Rust no `dubsim-effects`: compressor, reverb e autotune (detecção de afinação e correção). Mesmo código na pré-visualização e na exportação (RNF-FX-11). **[Proposta]** Nota da Fase 0: no protótipo V5, todo efeito decide pelo índice global da amostra, nunca pelo tamanho do bloco; isso fez o render em blocos de qualquer tamanho ser idêntico ao offline (C14). A regra passa a valer para o `dubsim-effects`.

### 8. Projeto
Manifesto JSON versionado, escrita em arquivo temporário seguida de troca atômica, takes em WAV PCM mono (ADR-0009).

### 9. Rede LAN (Fase 6)
TCP para mensagens e arquivos, anúncio de salas por UDP na sub-rede, porta configurável. **[Proposta]**

### 10. Instalador
NSIS do Tauri com `installMode` por usuário, que instala em `%LOCALAPPDATA%` **[Verificado]**, e WebView2 em modo de instalador offline embutido para atender à instalação sem internet (RF-WIN-04). Regra de firewall pedida na primeira hospedagem LAN (RF-WIN-08). Nota da Fase 0: o idioma português do NSIS foi retirado do `tauri.conf.json` porque o nome aceito pelo Tauri não foi confirmado; o instalador sai em inglês até a verificação. **[A verificar]**

### 11. Testes e CI
- `cargo test` em Linux e Windows para todos os crates; suíte de contrato de transporte compartilhada (RF-SES-06).
- Vitest para a interface.
- Teste ponta a ponta do app Tauri: ferramenta a definir na Fase 1. **[A verificar]**
- CI no GitHub Actions com um job Linux (núcleo) e um job Windows (build completo e instalador). Depende de um repositório no GitHub.

### 12. Ambiente de desenvolvimento
- Para compilar e rodar o app no Windows: **Microsoft C++ Build Tools** com a carga "Desktop development with C++", **WebView2** e **Rust** **[Verificado]**, mais **Node.js LTS** para a interface.
- Fluxo de trabalho: os crates do núcleo são escritos e testados no ambiente Linux do assistente; o build e a execução do app Windows acontecem no PC do desenvolvedor ou no job Windows do CI.
- Recomendação: manter o repositório **fora do OneDrive** (por exemplo `C:\dev\dubsim`), porque `target/` e `node_modules/` geram dezenas de milhares de arquivos que o OneDrive tenta sincronizar. **[Avaliação]** Pasta adotada: `D:\dev\dubsim`. **[Aprovado]** em 29/11/2026, por falta de espaço no C:.

## Consequências
- Toda regra de negócio tem teste em Rust; a interface pode ser refeita sem perder regras.
- A sincronia depende de um único relógio (áudio), o que simplifica RNF-AUD-06 e RF-LAN-05.
- O FFmpeg aumenta o instalador; o tamanho entra na medição C10.
- Plano B (Electron) reaproveita a interface React e troca o lado nativo.

## Alternativas consideradas
- Regras de sessão em TypeScript: mais rápido no começo, mas o núcleo deixaria de ser testável sem o WebView e duplicaria lógica com a LAN em Rust.
- Áudio da cena tocado pelo `<video>`: dois relógios (WebView e Rust) para sincronizar com a gravação; descartado.
- Recodificar o vídeo na exportação: mais lento e com questões de codificador; desnecessário porque a imagem não muda.

## Fontes
- cpal — host WASAPI padrão no Windows: https://docs.rs/crate/cpal/0.15.3/source/src/host/wasapi/mod.rs
- cpal — README (WASAPI padrão, ASIO opcional): https://docs.rs/crate/cpal/0.17.2/source/README.md
- Microsoft — Problemas de reprodução de vídeo no Edge (suporte a H.264): https://learn.microsoft.com/troubleshoot/microsoft-edge/development/video-playback-issues
- Tauri v2 — Embedding External Binaries (sidecar): https://v2.tauri.app/develop/sidecar
- FFmpeg — encoder h264_mf: https://gist.github.com/nico-lab/8445dbe9f052a9c5faaf3b25f69a7e9a
- FFmpeg — wrapper Media Foundation (LGPL 2.1): https://ffmpeg.org/pipermail/ffmpeg-devel/2020-May/262423.html
- Microsoft — H.264 Video Encoder (Media Foundation): https://learn.microsoft.com/en-ie/Windows/Win32/medfound/h-264-video-encoder
- Tauri — issue sobre caminhos do NSIS (`currentUser` em `%LOCALAPPDATA%`): https://github.com/tauri-apps/tauri/issues/6928
- Tauri v2 — Windows Installer (modos do WebView2): https://v2.tauri.app/distribute/windows-installer/
- Tauri v2 — Prerequisites: https://v2.tauri.app/start/prerequisites
