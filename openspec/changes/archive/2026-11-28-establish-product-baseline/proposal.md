# Proposal

## Why

As decisões de produto do Simulador de Dublagem foram aprovadas em 28/11/2026: experiência híbrida (estúdio + editor simplificado + jogo), Windows como plataforma prioritária do MVP e multiplayer no mesmo computador e em LAN dentro do escopo. O projeto ainda não tinha nenhuma especificação, então esta change cria a base de especificações que traduz essas decisões em requisitos testáveis, antes de qualquer implementação, para que a arquitetura de multiplayer seja definida desde o início e não depois do editor.

## What Changes

- Cria as especificações base do produto em onze capacidades, cobrindo requisitos funcionais (RF) e não funcionais (RNF) com cenários de aceitação.
- Inclui efeitos de voz nativos (`voice-effects`) e ajusta RF-EDT-09 para permitir efeitos de voz, mantendo fora os efeitos de vídeo. Plugins de terceiros ficam para depois do MVP (IDs RF-FX-06 a 08 reservados).
- Torna o single player uma sessão de um jogador do mesmo núcleo de sessão usado no multiplayer local e na LAN (RF-SES-02), de modo que as regras multiplayer existam desde a Fase 1.
- Fixa os requisitos de Windows: Windows 10 22H2 e Windows 11 x64, instalador próprio por usuário, permissão de microfone, firewall para LAN, escala de tela, dados do usuário e núcleo portável.
- Define o escopo fechado do editor (RF-EDT-09) para manter o controle real sem a complexidade de editores profissionais.
- Registra a Fase 0 (fundação arquitetural e validação técnica do Tauri 2, tecnologia escolhida em 28/11/2026) como pré-requisito das Fases 1 a 7 do roadmap aprovado.
- Não implementa nenhuma funcionalidade.

## Capabilities

### New Capabilities
- `hybrid-experience`: modos Hub, Estúdio, Editor e Resultados, fluxo guiado, vocabulário de dublagem e retorno de jogo.
- `windows-platform`: versões do Windows, instalador, atualização, assinatura, permissões, firewall, escala, dados do usuário, offline, portabilidade e desempenho.
- `audio-devices`: dispositivos por jogador, teste, conexão a quente, calibração de latência, precisão de sincronia e formato de captura.
- `dubbing-engine`: pacote de cena, reprodução, pré-roll, gravação de takes, take ativo, persistência imediata e montagem.
- `timeline-editor`: timeline simplificada, pré-visualização, troca, movimento e aparo de takes, volume, desfazer e conjunto fechado de ferramentas.
- `project-persistence`: salvar, abrir, salvamento automático, recuperação, versionamento do formato e exportação de vídeo e áudio.
- `scoring-progression`: nota por take e por cena, explicação, regras versionadas, desafios, perfis, progressão e histórico.
- `session-core`: modelo único de sessão, estados, host autoritativo, atribuição de personagens, independência de transporte, entrega e consolidação de takes.
- `local-multiplayer`: dois jogadores no mesmo computador, áudio por jogador, gravação por vez, controle compartilhado ou dividido.
- `lan-multiplayer`: salas, descoberta, entrada, sincronização, gravação em cada computador, envio ao host, quedas e resultados distribuídos.
- `voice-effects`: efeitos de voz nativos (autotune, reverb, compressor), não destrutivos, aplicados na criação do clipe e revistos antes da exportação (pedido de 28/11/2026). Plugins de terceiros: pós-MVP.

### Modified Capabilities
- Nenhuma. Não havia especificações anteriores no projeto.

## Impact

- Documentação: `docs/` (visão, requisitos, arquitetura, interface, MVP e roadmap, critérios de aceitação, testes) e `docs/adr/` (ADR-0001 a ADR-0009).
- Tecnologia: Tauri 2 (ADR-0006), com arquitetura de implementação no ADR-0011. Riscos a validar na Fase 0: vídeo H.264 com seek no WebView2 sincronizado ao áudio, latência de captura, exportação com FFmpeg, instalador offline, efeitos em tempo real e transporte LAN. Ainda a levantar: certificado de assinatura de código e licenciamento de H.264/AAC.
- Dependência de conteúdo: cenas com trilha M&E (sem vozes) e direitos de uso, ainda sem fonte definida.
- Nenhum código existente é afetado; o repositório não tinha código.
