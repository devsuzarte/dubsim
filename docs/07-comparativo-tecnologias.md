# 07 — Comparativo de tecnologias: Godot 4, Electron e Tauri

> **Decisão tomada em 28/11/2026: Tauri 2** (ADR-0006). Este documento fica como registro do comparativo que embasou a escolha.

> Insumo para o ADR-0006. Fatos marcados **[Verificado]** têm fonte no fim do documento. Notas e recomendações são **[Avaliação]**: julgamento técnico a confirmar no spike, não medição.

## 1. Como cada uma funcionaria no Simulador de Dublagem

| | Godot 4 | Electron | Tauri |
|---|---|---|---|
| Interface | Nós de UI do motor (Control), GDScript ou C# | HTML/CSS/JS (por exemplo React) num Chromium embutido | HTML/CSS/JS (por exemplo React) no WebView do sistema (WebView2 no Windows) |
| Motor de áudio (captura, efeitos, plugins) | Barramentos de áudio do Godot + extensão nativa em C++ (GDExtension) | Web Audio para o básico + módulo nativo do Node em C++ para baixa latência e plugins | Núcleo em Rust (processo nativo) |
| Vídeo | Reprodutor do Godot (Ogg Theora no núcleo) ou extensão | `<video>` do Chromium | `<video>` do WebView2 |
| Exportação MP4 | Codificador externo empacotado | Codificador externo empacotado ou nativo | Codificador externo empacotado ou nativo |
| Rede LAN | APIs de rede do motor | Node.js | Rust |

Nas três opções, **hospedar plugins VST3/CLAP de terceiros exige código nativo** (C++ ou Rust). Nenhuma delas faz isso pronta para uso. **[Verificado]**

## 2. Prós e contras por critério

### 2.1 Experiência do usuário e sensação de jogo

| | Prós | Contras |
|---|---|---|
| **Godot** | É um motor de jogo: animações, partículas, shaders, transições e "eventos de jogo" (RF-EXP-06) são naturais e fluidos. O app inteiro roda num único renderizador, sem ponte entre UI e áudio. | Padrões de aplicativo desktop (menus nativos, seleção de texto, campos de formulário, atalhos do sistema) precisam de mais cuidado para parecer "aplicativo" e não "jogo". |
| **Electron** | Padrões de aplicativo desktop prontos (formulários, listas, rolagem, seleção, acessibilidade do navegador). Animações de jogo viáveis com CSS, Canvas/WebGL ou bibliotecas de animação. | Sensação de jogo depende de mais trabalho de front-end; partes muito animadas exigem otimização para não pesar. |
| **Tauri** | Mesmos prós de UI web do Electron. Abre mais rápido e o instalador é menor, o que melhora a primeira impressão. | Mesmos contras de UI web do Electron. |

### 2.2 Design e personalização visual

| | Prós | Contras |
|---|---|---|
| **Godot** | Sistema de temas próprio, controle total do visual, efeitos gráficos fáceis. O próprio editor do Godot e aplicativos como Pixelorama e Material Maker são feitos com a UI do Godot. **[Verificado]** | Menos bibliotecas prontas de componentes de UI (timeline, waveform, tabelas) do que o ecossistema web: mais componentes feitos do zero. **[Avaliação]** |
| **Electron** | Maior ecossistema de componentes, design systems e bibliotecas de waveform e timeline. Renderização idêntica em todas as plataformas, porque o Chromium vem junto. **[Verificado]** | Nenhum relevante para design. |
| **Tauri** | Mesmo ecossistema web do Electron. | O WebView muda por sistema (WebView2, WKWebView, WebKitGTK), que não implementam os padrões web de forma idêntica: risco de diferenças visuais quando chegar Linux e macOS. **[Verificado]** No Windows, só WebView2. |

### 2.3 Fluidez e desempenho

| | Prós | Contras |
|---|---|---|
| **Godot** | Renderização por GPU, mixer de áudio próprio com latência de saída configurável (padrão de 15 ms). **[Verificado]** Binário único. | No Windows, o único driver de áudio do Godot é o WASAPI (sem ASIO). **[Verificado]** O `AudioServer` usa um dispositivo de entrada por vez. **[Verificado]** Vídeo Theora decodificado na CPU. **[Verificado]** |
| **Electron** | Chromium otimizado para vídeo e UI. Web Audio com AudioWorklet roda o processamento em thread separada, de baixa latência. **[Verificado]** | Instalador e memória maiores. Em testes independentes, o Electron gerou pacotes e consumo de memória bem maiores que o Tauri. **[Verificado]** O captador de microfone do navegador aplica por padrão cancelamento de eco, supressão de ruído e controle automático de ganho, que precisam ser desligados para gravação de voz. **[Verificado]** |
| **Tauri** | Instalador muito menor e abertura mais rápida que Electron. **[Verificado]** Motor de áudio em Rust nativo, sem coletor de lixo no caminho do áudio. | No Windows o WebView2 também é Chromium, então a memória da janela pode ficar parecida com a do Electron. **[Verificado]** Mesma ressalva do microfone do navegador, se a captura for feita pela UI web e não pelo Rust. |

### 2.4 Intuitividade para o usuário

| | Prós | Contras |
|---|---|---|
| **Godot** | Fácil criar onboarding animado, feedback forte e telas de jogo. | Mais esforço para comportamentos que o usuário espera de app (arrastar arquivo, menus de contexto, rolagem fina). |
| **Electron / Tauri** | Comportamentos de app desktop e acessibilidade vêm do navegador. Fácil seguir padrões conhecidos de editores web. | Risco de virar "site dentro de janela" se o design de jogo não for cuidado. |

A intuitividade depende mais do design (`03-design-interface.md`) do que da tecnologia. **[Avaliação]**

### 2.5 Áudio: efeitos nativos e plugins do usuário

| | Prós | Contras |
|---|---|---|
| **Godot** | Já traz efeitos de barramento: reverb, compressor, EQ de 6/10/21 bandas, delay, chorus, distorção, limitador, pitch shift, captura e gravação. **[Verificado]** Efeitos próprios entram como extensões C++ no mesmo mixer. | Sem hospedagem de VST3/CLAP: precisa de GDExtension própria. **[Verificado]** Pitch shift não é autotune; autotune teria de ser implementado. Abrir a janela gráfica de um plugin de terceiros dentro do Godot exige trabalho nativo. |
| **Electron** | Web Audio já tem compressor (DynamicsCompressorNode) e reverb por convolução (ConvolverNode); efeitos próprios por AudioWorklet, inclusive em WebAssembly. **[Verificado]** Existem módulos nativos do Node que hospedam VST3/CLAP (alguns em processo separado), e apps Electron que hospedam VST3 com um motor C++ como módulo nativo. **[Verificado]** | Plugins de terceiros rodam fora do grafo Web Audio: é preciso um motor de áudio nativo paralelo e a ponte entre ele e a UI. Módulos nativos acompanham as versões do Electron, que tem nova versão principal a cada 8 semanas. **[Verificado]** As bibliotecas Node de hospedagem encontradas são experimentais. **[Verificado]** |
| **Tauri** | O lado nativo já é Rust: existe hospedagem de CLAP em Rust (clack-host) e crates de VST3 com proteção contra falhas e sandbox. **[Verificado]** Efeitos próprios em Rust no mesmo motor que grava e exporta. | Os crates de hospedagem são jovens: o clack é de baixo nível, e o `rack` ainda pede testes de VST3 no Windows. **[Verificado]** Exige domínio de Rust e de áudio em tempo real. |

Licenças dos formatos de plugin: o VST 3 está sob licença MIT desde a versão 3.8 (outubro de 2025), e o CLAP também é MIT. **[Verificado]** Não há impedimento de licença para hospedá-los em produto comercial.

### 2.6 Vídeo e exportação

| | Prós | Contras |
|---|---|---|
| **Godot** | Controle total do relógio de reprodução. | Núcleo só reproduz Ogg Theora; H.264/H.265 só por extensão. **[Verificado]** As cenas teriam de ser convertidas no empacotamento. Seek precisa ser medido. |
| **Electron** | Reprodução de vídeo madura no Chromium. | H.264/AAC no Chromium dependem de build com codecs proprietários; conferir o build usado. **[Verificado]** |
| **Tauri** | WebView2 é o motor do Edge. | Codecs do WebView2 a confirmar na validação V1. **[A verificar]** |

Nas três, a exportação MP4 depende de um codificador externo ou do sistema (dependência T4).

### 2.7 Manutenção e equipe

| | Prós | Contras |
|---|---|---|
| **Godot** | Um só projeto, um só binário, sem cadeia de build web. GDScript é simples. Atualizações do motor são opcionais. | Código nativo (C++/GDExtension) para áudio avançado e plugins. Menos gente com experiência em apps não-jogo em Godot. |
| **Electron** | Maior comunidade e mais exemplos. Mesmo Chromium em todas as plataformas facilita Linux e macOS depois. | Atualizar o Electron com frequência por segurança; módulos nativos precisam ser recompilados para cada versão. Dois mundos (JS e C++) para o áudio. |
| **Tauri** | Rust dá segurança de memória no motor de áudio e no host de plugins. Atualizações do WebView chegam pelo sistema. **[Verificado]** | Duas linguagens (TS e Rust). Compilação inicial mais lenta. **[Verificado]** Diferenças entre WebViews quando houver Linux e macOS. |

### 2.8 Windows (requisitos do MVP)

| | Prós | Contras |
|---|---|---|
| **Godot** | Exportação nativa para Windows 10+. **[Verificado]** Binário sem runtime externo. | Instalador precisa ser feito à parte (o Godot exporta executável, não instalador). **[Avaliação]** |
| **Electron** | Electron 23+ roda no Windows 10 ou superior. **[Verificado]** Ferramentas de instalador maduras. | Instalador grande (Chromium embutido). |
| **Tauri** | Gera instaladores MSI e NSIS. Pode embutir o instalador offline do WebView2 (cerca de 127 MB), o que atende a instalação sem internet (RF-WIN-04). **[Verificado]** A Microsoft mantém o WebView2 no Windows 10 22H2 até pelo menos outubro de 2028. **[Verificado]** | Com o instalador offline do WebView2 embutido, a vantagem de tamanho diminui. |

## 3. Notas por critério [Avaliação]

Escala de 1 (fraco) a 5 (forte) para este produto específico. São julgamentos iniciais; o spike substitui por medições.

| Critério | Godot 4 | Electron | Tauri |
|---|---|---|---|
| Sensação de jogo e animação | 5 | 3 | 3 |
| Editor/timeline e componentes de UI | 3 | 5 | 5 |
| Consistência visual entre sistemas (futuro) | 5 | 5 | 3 |
| Fluidez e leveza | 4 | 3 | 4 |
| Vídeo (formatos, seek) | 2 | 4 | 4 |
| Efeitos nativos prontos | 4 | 3 | 2 |
| Plugins VST3/CLAP de terceiros | 2 | 3 | 4 |
| Tamanho e instalação no Windows | 4 | 2 | 4 |
| Manutenção de longo prazo | 4 | 3 | 4 |
| Aproveitamento de experiência em web (React, animação web) | 2 | 5 | 4 |

## 4. Leitura do comparativo [Avaliação]

- **Godot** é a melhor opção se a prioridade for **sensação de jogo**. Os pontos fracos caem justamente no centro do produto: vídeo (só Theora), entrada de áudio única, editor de timeline sem componentes prontos e plugins de terceiros por conta própria.
- **Electron** é a opção **mais segura para a interface e o vídeo**, com maior ecossistema e visual idêntico em todos os sistemas. Paga com tamanho, memória e um motor de áudio nativo em C++ paralelo à UI para os plugins.
- **Tauri** combina a **UI web** com um **motor de áudio nativo em Rust**, que é onde ficam gravação, efeitos, plugins e exportação. Tem o melhor tamanho de instalador. O custo é Rust, crates de hospedagem ainda jovens e diferenças de WebView quando o produto sair do Windows.

Recomendação para o spike: **Tauri como candidata principal, Electron como alternativa direta** (mesma UI web, troca só o lado nativo) e **Godot como controle**, medido nos mesmos critérios. Como a UI seria web nas duas primeiras, o protótipo de interface serve para as duas e o spike se concentra no motor de áudio e no vídeo.

## Fontes

- Godot — Audio effects (estável): https://docs.godotengine.org/en/stable/tutorials/audio/audio_effects.html
- Godot — Audio effects 4.6 (compressor): https://docs.godotengine.org/en/4.6/tutorials/audio/audio_effects.html
- Godot — Audio effects 4.0 (EQ, distorção): https://docs.godotengine.org/en/4.0/tutorials/audio/audio_effects.html
- Godot — AudioServer: https://docs.godotengine.org/cs/4.x/classes/class_audioserver.html
- Godot — Playing videos: https://docs.godotengine.org/en/stable/_sources/tutorials/animation/playing_videos.rst.txt
- Godot — System requirements: https://docs.godotengine.org/fr/4.x/about/system_requirements.html
- Godot — código do AudioServer (latência de saída padrão 15 ms): https://remotebranch.eu/Stowage/godot/src/commit/415a901b685997c8949b9705ef5b8fe6eaeda613/servers/audio_server.h
- Fórum Godot — WASAPI como único driver no Windows: https://forum.godotengine.org/t/get-audio-input-using-windows-wasapi/36940/2
- Fórum HISE — Godot sem suporte a VST, extensão via GDExtension: https://forum.hise.audio/post/86167
- GameFromScratch — aplicativos não-jogo feitos com Godot: https://gamefromscratch.com/godot-developed-non-game-applications/
- MDN — Web Audio API: https://developer.mozilla.org/en/docs/Web/API/Web_Audio_API
- MDN — AudioWorklet: https://developer.mozilla.org/docs/Web/API/Web_Audio_API/Using_AudioWorklet
- Firefox — teste de restrições padrão de áudio (eco, ruído, ganho ligados por padrão): https://arai.searchfox.org/firefox-main/source/dom/media/webrtc/tests/mochitests/test_defaultAudioConstraints.html
- Electron — Native Code and Electron: https://electronjs.org/docs/latest/tutorial/native-code-and-electron
- Electron — cadência de versões: https://electronjs.org/blog/tags/release/page/3
- Electron — Farewell, Windows 7/8/8.1: https://electronjs.org/blog/windows-7-to-8-1-deprecation-notice
- vst.js (experimental, processo separado): https://www.npmjs.com/package/vstjs
- @audio/host (VST3 e CLAP em JavaScript): https://github.com/audiojs/host
- Slopsmith Desktop (Electron + JUCE como módulo nativo hospedando VST3): https://github.com/xpoppyxseedx/slopsmith-desktop
- Chromium — Audio/Video: https://www.chromium.org/audio-video/
- clack-host: https://docs.rs/clack-host
- vst3-host (Rust, proteção contra falhas): https://docs.rs/crate/vst3-host/0.4.2
- plugin_host (Rust, sandbox): https://docs.rs/crate/plugin_host/0.1.0
- rack (Rust): https://docs.rs/crate/rack/0.4.5/source/README.md
- Steinberg — VST 3 License: https://steinbergmedia.github.io/vst3_dev_portal/pages/VST+3+Licensing/VST3+License
- CLAP — An Open License: https://cleveraudio.org/1-feature-overview/_open_licnese/
- Tauri v2 — Windows Installer: https://v2.tauri.app/distribute/windows-installer/
- Tauri v1 — Windows Installer (modos do WebView2): https://v1.tauri.app/v1/guides/building/windows
- DEV (Hopp) — Tauri vs Electron, benchmark: https://dev.to/gethopp/tauri-vs-electron-performance-bundle-size-and-the-real-trade-offs-1el4
- Tech Insider — Tauri vs Electron 2026: https://tech-insider.org/tauri-vs-electron-2026/
- Issue do Tauri sobre memória com WebView2: https://github.com/tauri-apps/tauri/issues/5889
- Windows Latest — WebView2 no Windows 10 até 2028: https://windowslatest.com//2025/08/10/microsoft-wont-end-support-for-chromium-edge-and-pwas-on-windows-10-until-october-2028/
