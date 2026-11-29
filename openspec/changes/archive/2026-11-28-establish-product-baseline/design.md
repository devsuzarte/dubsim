# Design

## Context

Projeto novo, sem código. As decisões aprovadas estão em `proposal.md` e nos ADR-0001 a ADR-0004. A tecnologia base é o Tauri 2 (ADR-0006), com a arquitetura de implementação no ADR-0011; as especificações continuam sem nomear bibliotecas. O detalhamento completo está em `docs/02-arquitetura.md`; aqui ficam só as decisões que moldam as especificações e as tarefas desta change.

## Goals / Non-Goals

**Goals:**
- Uma única lógica de sessão para single player, multiplayer local e LAN, testável sem rede e sem Windows.
- Contratos de plataforma (áudio, vídeo, arquivos, rede, exportação) que permitam trocar a implementação do Windows por Linux e macOS depois.
- Critérios objetivos para validar os riscos do Tauri 2 na Fase 0.

**Non-Goals:**
- Implementar qualquer funcionalidade nesta change (a implementação começa em `setup-project-foundation`).
- Plugins de terceiros VST3/CLAP (pós-MVP, `docs/08-backlog-pos-mvp.md`).
- Serviços online, contas, comunidade e builds para Linux e macOS (Fase 7 e depois).
- Gravação simultânea de dois microfones no mesmo computador no MVP (RF-LOC-06 define gravação por vez).
- Efeitos de vídeo e plugins de instrumento (sintetizadores); só efeitos de áudio para voz.

## Decisions

### D1. Núcleo de sessão com host autoritativo e transporte plugável (ADR-0004)
O núcleo recebe comandos, valida contra o estado e emite eventos. O host mantém o estado oficial. Existem dois transportes com o mesmo contrato: **local** (no mesmo processo, para single player e multiplayer local) e **LAN** (rede). Single player é sessão de um participante (RF-SES-02).
- Alternativa descartada: implementar single player direto no motor e adaptar para multiplayer depois. Isso adiaria as decisões de multiplayer para depois do editor, o que a decisão aprovada proíbe.
- Alternativa descartada: estado replicado ponto a ponto, sem host. É mais complexo de validar e não combina com o envio das gravações ao host.

### D2. Gravação local, posição pelo tempo da cena e envio de arquivos (ADR-0007)
Cada participante reproduz a cena localmente e registra o take com a posição no tempo da cena, já compensada pela latência de áudio calibrada. O áudio não é transmitido em tempo real: o take vira arquivo, é salvo em disco e depois enviado ao host com verificação de integridade. Assim a latência de rede não afeta a sincronia (RF-LAN-05) e uma queda não perde takes (RF-DUB-08, RF-LAN-09).
- Alternativa descartada: transmitir o áudio ao vivo para o host gravar. A sincronia passaria a depender da rede, e uma queda perderia o take.

### D3. Arquitetura em camadas com portas e adaptadores (ADR-0005)
Camadas: domínio (cena, fala, take, timeline, pontuação), aplicação (casos de uso e núcleo de sessão), portas (interfaces de áudio, vídeo, relógio, armazenamento, exportação, transporte, descoberta) e adaptadores (Windows, transporte local, transporte LAN). O domínio e a aplicação não importam nada de plataforma (RNF-WIN-12).

### D4. Pontuação por análise de sinal, determinística e versionada (ADR-0008)
Detecção de atividade de voz no take para medir sincronia e cobertura, mais medidas de nível e saturação. Não usa reconhecimento de fala no MVP. Pesos e limites ficam em configuração versionada (RF-SCO-04).

### D5. Projeto como pasta com manifesto e takes em arquivo (ADR-0009)
O projeto é uma pasta com um manifesto versionado e os takes como arquivos de áudio sem perdas. O manifesto é gravado de forma atômica (arquivo temporário e troca), o que atende RF-PRJ-03.

### D7. Efeitos de voz como configuração (ADR-0010)
Os efeitos são uma lista de parâmetros guardada no take e na faixa; o áudio gravado nunca é alterado. O mesmo motor de efeitos serve à pré-visualização e à exportação, o que permite comparar os dois sinais (RNF-FX-11). Efeitos nativos rodam no motor de áudio em Rust. Cada efeito é tipo + parâmetros + estado, o que deixa espaço para plugins de terceiros num processo separado depois do MVP. A pontuação lê o take sem efeitos (RF-FX-12).
- Alternativa descartada: gravar o take já processado. Impede desfazer o efeito e muda a nota.
- Alternativa descartada: incluir plugins de terceiros no MVP. Adiado por decisão de 28/11/2026.

### D6. Tauri 2 e validações da Fase 0 (ADR-0006, ADR-0011)
Tauri 2 escolhido em 28/11/2026 com base em `docs/07-comparativo-tecnologias.md`: interface React + TypeScript e todas as regras, áudio, efeitos, pontuação, projeto, exportação e rede em Rust. O relógio mestre é o fluxo de saída de áudio, e o vídeo da cena toca mudo no WebView2, escravizado a ele. A exportação copia o vídeo da cena e codifica só o áudio. Como a escolha não foi medida, os critérios eliminatórios C1 a C7, C10, C12 e C14 viram validações V1 a V8 da change `setup-project-foundation`; o plano B é o Electron, reaproveitando a interface.

## Risks / Trade-offs

- [WebView2 não sustentar seek preciso ou sincronia do vídeo com o relógio de áudio] → validação V1 antes da Fase 1; contorno: decodificar quadros no Rust e desenhar no WebView; plano B: Electron.
- [Latência de captura variável entre dispositivos no Windows] → calibração por par de dispositivos salva no perfil (RF-AUD-05) e teste de impulso automatizado (RNF-AUD-06).
- [Licenciamento de H.264/AAC na distribuição] → exportação copia o vídeo sem recodificar; FFmpeg em build LGPL; revisão de patentes antes da versão pública.
- [Conteúdo sem trilha M&E ou sem direitos de uso] → dependência aberta; o formato de pacote de cena já exige M&E, e a Fase 1 pode usar cenas próprias de teste.
- [Firewall e SmartScreen afastando usuários na primeira execução] → regra de firewall pelo instalador, orientação na interface (RF-WIN-08) e assinatura de código nas versões públicas (RNF-WIN-06).
- [Escopo do editor crescer] → lista fechada em RF-EDT-09; ferramenta nova só por mudança de especificação.
- [Autotune de baixa qualidade] → algoritmo avaliado na validação V5 com gravações reais; plugins de terceiros no pós-MVP como complemento.
- [Carga de CPU com muitos efeitos] → limite medido em RNF-FX-10; pré-visualização pode congelar (pré-renderizar) faixas se necessário.
- [Windows 10 fora do suporte da Microsoft desde 14/10/2025] → manter 22H2 como mínimo e revisar a cada versão se o suporte da tecnologia base continua.

## Migration Plan

Não se aplica: não há código nem dados existentes. No "pode começar", esta change é arquivada e as especificações passam a ser a base em `openspec/specs/`; em seguida a change `setup-project-foundation` é aplicada.

## Open Questions

- Origem e licença das cenas do MVP (próprias, licenciadas ou importadas pelo usuário). Não altera as especificações atuais, porque o pacote de cena é o mesmo em todos os casos.
- Nomes finais das classificações de cena (por exemplo, bronze, prata, ouro). Ficam na configuração.
