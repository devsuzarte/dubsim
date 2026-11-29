# ADR-0006 — Tecnologia base

- Status: Aceito — **Tauri 2**
- Data: 28/11/2026 (aberto às 20:04, decidido às 21:02)
- Origem: decisão do responsável do produto em 28/11/2026, após o comparativo de `docs/07-comparativo-tecnologias.md`

## Contexto
A tecnologia base define como os adaptadores de áudio, vídeo, rede, exportação, interface e instalador são implementados. A arquitetura (ADR-0004, ADR-0005) não depende dela, mas os requisitos de Windows, a reprodução com seek, a latência de captura e a exportação dependem.

## Candidatas iniciais

| Candidata | Fatos verificados relevantes | Pontos que seriam verificados |
|---|---|---|
| **Godot 4** | Exportação nativa para Windows 10 ou superior na documentação atual **[Verificado]**. O núcleo só reproduz vídeo Ogg Theora; H.264 e H.265 não são suportados no núcleo por patentes; extensões podem adicionar formatos **[Verificado]**. Versões 4.3 e 4.4 da documentação listavam falta de seek e de mudança de velocidade no vídeo; a página estável atual lista apenas streaming por URL e áudio limitado a estéreo **[Verificado]**. O `AudioServer` expõe um único dispositivo de entrada atual (`input_device`) **[Verificado]** | Precisão de seek em Theora; latência de captura; captura de dois dispositivos ao mesmo tempo (exigiria extensão); exportação MP4 (exigiria codificador externo); rede ENet para LAN |
| **Electron** | Electron 23 e posteriores só funcionam no Windows 10 ou superior **[Verificado]**. O Chromium só inclui H.264 e AAC quando compilado com codecs proprietários **[Verificado]** | Se o build do Electron usado reproduz H.264; latência de captura pela pilha web; abertura de dois microfones ao mesmo tempo; codificador MP4 nativo; tamanho do instalador |
| **Tauri** | Usa WebView2 no Windows; o instalador pode baixar ou embutir o bootstrapper do WebView2, ou embutir o instalador offline (cerca de 127 MB) **[Verificado]**. A Microsoft mantém Edge e WebView2 atualizados no Windows 10 22H2 até pelo menos outubro de 2028 **[Verificado]** | Codecs de vídeo do WebView2; latência de captura; captura e exportação pelo lado nativo (Rust); instalador offline exigido por RF-WIN-04 |

Tabela mantida como registro da comparação feita antes da decisão.

O comparativo completo de prós e contras (experiência, design, personalização, fluidez, intuitividade, áudio, vídeo, manutenção e Windows) está em `docs/07-comparativo-tecnologias.md`.

## Critérios de decisão

| # | Critério | Requisitos | Tipo | Limite de aprovação |
|---|---|---|---|---|
| C1 | Roda em Windows 10 22H2 e Windows 11 x64 com suporte do fornecedor | RNF-WIN-01 | Eliminatório | Suporte declarado pelo fornecedor |
| C2 | Reprodução 1080p30 com seek preciso e sincronizado ao áudio | RF-DUB-04, RF-EDT-02, RNF-WIN-13 | Eliminatório | Seek com erro ≤ 1 quadro; ≤ 1% de quadros descartados na máquina mínima |
| C3 | Precisão de sincronia do take após calibração | RNF-AUD-06 | Eliminatório | ≤ 20 ms no teste de impulso |
| C4 | Enumeração e troca de dispositivos a quente | RF-AUD-01, 04 | Eliminatório | Dispositivo novo listado em ≤ 5 s sem reiniciar |
| C5 | Exportação MP4 que toca no aplicativo de mídia padrão do Windows, com licença compatível com distribuição | RF-PRJ-06 | Eliminatório | Arquivo válido e licença documentada |
| C6 | Rede LAN: mensagens confiáveis, arquivos, descoberta | RF-LAN-*, RF-SES-06 a 08 | Eliminatório | 20 takes íntegros entre 2 máquinas |
| C7 | Instalador por usuário, offline, sem administrador | RF-WIN-04 | Eliminatório | Instala em VM limpa sem internet |
| C8 | Captura simultânea de dois dispositivos no mesmo PC | Fora do MVP | Informativo | Registrar se é possível |
| C9 | Caminho para Linux e macOS | RNF-WIN-12 | Classificatório | Plataformas suportadas oficialmente |
| C10 | Tamanho do instalador e uso de memória | RNF-WIN-03 | Classificatório | Registrar valores |
| C11 | Produtividade da equipe para interface de editor e timeline | RF-EDT-* | Classificatório | Tempo para montar o protótipo de timeline |
| C12 | Cadeia de efeitos nativos (autotune, reverb, compressor) em tempo real na pré-visualização | RF-FX-01, 02, RNF-FX-10 | Eliminatório | Cadeia de 3 efeitos em 4 faixas sem falha de buffer na máquina mínima |
| C13 | Hospedagem de plugins VST3 e CLAP do usuário, fora do processo principal, com janela do plugin | Pós-MVP (B1 do backlog) | Fora do MVP | Carregar 3 plugins gratuitos de fabricantes diferentes; plugin de teste que trava não fecha o app |
| C14 | Exportação aplica os mesmos efeitos da pré-visualização | RNF-FX-11 | Eliminatório | Diferença entre pré-visualização gravada e arquivo exportado abaixo de -60 dB com efeitos nativos |

## Decisão

**Tauri 2**, com interface web e núcleo, motor de áudio, rede e exportação em Rust. A arquitetura de implementação está no ADR-0011.

Motivos:
- Interface web para o editor, a timeline e as telas de jogo, com o maior ecossistema de componentes.
- Motor de áudio nativo em Rust no mesmo aplicativo, onde ficam gravação, efeitos, pontuação e exportação.
- Instalador leve, por usuário, com opção de embutir o WebView2 para instalação offline (RF-WIN-04).
- Núcleo em Rust testável em Linux (RNF-WIN-12) e caminho para Linux e macOS.

Alternativas descartadas:
- **Electron**: mesma interface web, mas instalador e memória maiores e um motor de áudio nativo em C++ paralelo. Fica como **plano B**: a interface React é reaproveitável se o Tauri falhar num critério eliminatório.
- **Godot 4**: melhor sensação de jogo, mas vídeo só Ogg Theora no núcleo, um dispositivo de entrada por vez e timeline sem componentes prontos.

C13 (plugins de terceiros) saiu do MVP com a decisão de deixar plugins para depois (`docs/08-backlog-pos-mvp.md`).

## Validações obrigatórias do Tauri na Fase 0

A escolha não foi medida. Os critérios eliminatórios abaixo são confirmados por protótipos na change `setup-project-foundation` (grupo de validação técnica). Se algum falhar sem contorno viável, o plano B (Electron) é reavaliado antes da Fase 1.

| Critério | Validação | Resultado |
|---|---|---|
| C1 | Build e execução em Windows 10 22H2 e Windows 11 x64 | |
| C2 | Vídeo H.264 1080p30 no WebView2 com seek e sincronizado ao relógio de áudio do Rust | |
| C3 | Teste de impulso com desvio ≤ 20 ms após calibração | |
| C4 | Dispositivo conectado listado em ≤ 5 s sem reiniciar | |
| C5 | Exportação MP4 que toca no aplicativo de mídia padrão do Windows | |
| C6 | 20 takes íntegros entre 2 computadores na LAN | |
| C7 | Instalador por usuário instala em VM limpa sem internet | |
| C10 | Tamanho do instalador e memória registrados | |
| C12 | 4 faixas x 3 efeitos nativos sem falha de buffer | |
| C14 | Exportação difere da pré-visualização em menos de -60 dB | |

## Fontes
- Godot — System requirements (4.x): https://docs.godotengine.org/fr/4.x/about/system_requirements.html
- Godot — Playing videos (4.4, limitações): https://docs.godotengine.org/it/4.4/tutorials/animation/playing_videos.html
- Godot — Playing videos (estável): https://docs.godotengine.org/en/stable/_sources/tutorials/animation/playing_videos.rst.txt
- Godot — AudioServer: https://docs.godotengine.org/cs/4.x/classes/class_audioserver.html
- Electron — Farewell, Windows 7/8/8.1: https://electronjs.org/blog/windows-7-to-8-1-deprecation-notice
- Chromium — Audio/Video (codecs proprietários limitados ao Google Chrome): https://www.chromium.org/audio-video/
- Tauri v2 — Windows Installer: https://v2.tauri.app/distribute/windows-installer/
- Tauri v1 — Windows Installer (tamanhos dos modos do WebView2): https://v1.tauri.app/v1/guides/building/windows
- Windows Latest — Edge e WebView2 no Windows 10 até outubro de 2028: https://windowslatest.com//2025/08/10/microsoft-wont-end-support-for-chromium-edge-and-pwas-on-windows-10-until-october-2028/
