# 01 — Requisitos funcionais e não funcionais

> **Aceite:** em 28/11/2026, no início da implementação, o responsável do produto aceitou todas as [Proposta] como padrão; ajustes posteriores entram por mudança de especificação.

O texto normativo de cada requisito, com seus cenários de aceitação, está **somente** nas especificações OpenSpec, em `openspec/specs/<capacidade>/spec.md` (criadas pelo arquivamento da change `establish-product-baseline` em 28/11/2026). Este documento é apenas o índice de rastreabilidade: para cada requisito, a capacidade, a origem e a fase do roadmap em que é implementado. Assim nenhuma regra é escrita em dois lugares.

- **RF** = requisito funcional. **RNF** = requisito não funcional.
- **Origem**: ver legenda em `00-visao-e-objetivos.md`. Quando só um valor numérico é proposta, a coluna diz qual.
- **Fase**: fase do roadmap (`04-mvp-e-roadmap.md`). "Contínuo" = vale a partir da Fase 1 e é verificado em todas; o fechamento é na Fase 6.
- **Status da revisão**: preenchido na tarefa 1.1 (aprovado ou ajuste pedido).

Total: 114 requisitos (99 RF, 15 RNF) em 11 capacidades (104 na base de 28/11/2026 + 10 da change `build-mvp`: RF-DUB-11, RF-EDT-10 a 14, RNF-EXP-07 em 29/11; RF-PRJ-09 a 11 em 30/11/2026). Os IDs RF-FX-06, RNF-FX-07 e RF-FX-08 estão reservados para os plugins de terceiros (pós-MVP, `08-backlog-pos-mvp.md`).

## hybrid-experience

| ID | Requisito | Origem | Fase | Status da revisão |
|---|---|---|---|---|
| RF-EXP-01 | Modos integrados (Hub, Estúdio, Editor, Resultados) | Derivado | 1 a 4 | |
| RF-EXP-02 | Fluxo guiado, editor opcional | Derivado | 1 | |
| RF-EXP-03 | Editor integrado ao fluxo | Derivado | 2 | |
| RF-EXP-04 | Vocabulário de dublagem | Derivado | Contínuo | |
| RF-EXP-05 | Retorno imediato a cada take | Derivado; prazo de 1 s: Proposta | 4 | |
| RF-EXP-06 | Eventos destacados, interface persistente discreta | Proposta | 4 | |
| RNF-EXP-07 | Animações com movimento reduzido | Aprovado (29/11, animações GSAP); limites: Proposta | 1 a 6 | |

## windows-platform

| ID | Requisito | Origem | Fase | Status da revisão |
|---|---|---|---|---|
| RNF-WIN-01 | Windows 10 22H2 e Windows 11 x64 | Aprovado; 22H2 e x64: Proposta | Contínuo | |
| RNF-WIN-02 | Recusa clara em sistema não suportado | Derivado | 6 | |
| RNF-WIN-03 | Requisitos mínimos publicados e testados | Derivado | 0 (medição) e 6 | |
| RF-WIN-04 | Instalador próprio sem administrador | Aprovado; sem administrador: Proposta | 0 (esqueleto) e 6 | |
| RF-WIN-05 | Atualização sem perda de dados | Derivado | 6 | |
| RNF-WIN-06 | Binários públicos assinados | Proposta | 6 | |
| RF-WIN-07 | Orientação quando o Windows bloqueia o microfone | Derivado | 1 | |
| RF-WIN-08 | LAN com Firewall do Windows ativo | Derivado | 6 | |
| RNF-WIN-09 | Escala de tela e resolução | Proposta | Contínuo | |
| RNF-WIN-10 | Locais padrão para dados do usuário | Proposta | 1 | |
| RNF-WIN-11 | Funcionamento offline | Derivado | Contínuo | |
| RNF-WIN-12 | Núcleo portável | Aprovado | 0 | |
| RNF-WIN-13 | Reprodução fluida durante a gravação | Derivado; 1080p30 e 1%: Proposta | 1 | |

## audio-devices

| ID | Requisito | Origem | Fase | Status da revisão |
|---|---|---|---|---|
| RF-AUD-01 | Listagem de dispositivos | Aprovado | 1 | |
| RF-AUD-02 | Dispositivos por jogador lembrados | Aprovado | 1 | |
| RF-AUD-03 | Teste de microfone | Derivado | 1 | |
| RF-AUD-04 | Desconexão e conexão a quente | Derivado | 1 | |
| RF-AUD-05 | Compensação e calibração de latência | Derivado | 1 | |
| RNF-AUD-06 | Precisão de sincronia de 20 ms | Proposta | 1 | |
| RF-AUD-07 | Captura PCM sem perdas | Proposta | 1 | |
| RF-AUD-08 | Aviso de retorno pelo alto-falante | Proposta | 1 | |

## dubbing-engine

| ID | Requisito | Origem | Fase | Status da revisão |
|---|---|---|---|---|
| RF-DUB-01 | Pacote de cena dublável ou projeto de MP4 importado | Derivado; MP4: Aprovado (29/11) | 1 | |
| RF-DUB-02 | Recusa de pacote inválido | Derivado | 1 | |
| RF-DUB-03 | Escolha de personagens | Aprovado | 1 | |
| RF-DUB-04 | Reprodução para gravação | Derivado | 1 | |
| RF-DUB-05 | Pré-roll, pós-roll e contagem | Proposta | 1 | |
| RF-DUB-06 | Take vinculado ao tempo da cena | Derivado | 1 | |
| RF-DUB-07 | Take ativo | Derivado | 1 | |
| RF-DUB-08 | Persistência imediata do take | Proposta | 1 | |
| RF-DUB-09 | Navegação entre falas | Derivado | 1 | |
| RF-DUB-10 | Montagem da dublagem | Derivado | 1 | |
| RF-DUB-11 | Cena a partir de MP4 importado | Aprovado (29/11) | 1 | |

## timeline-editor

| ID | Requisito | Origem | Fase | Status da revisão |
|---|---|---|---|---|
| RF-EDT-01 | Estrutura da timeline em camadas (vídeo no topo) | Aprovado (29/11) | 2 | |
| RF-EDT-02 | Pré-visualização sincronizada | Derivado | 2 | |
| RF-EDT-03 | Troca de take por fala | Derivado | 2 | |
| RF-EDT-04 | Mover take | Derivado; passo de 10 ms: Proposta | 2 | |
| RF-EDT-05 | Aparar sem destruir | Derivado | 2 | |
| RF-EDT-06 | Volume, mudo e solo | Derivado | 2 | |
| RF-EDT-07 | Desfazer e refazer | Derivado; 50 níveis: Proposta | 2 | |
| RF-EDT-08 | Regravar a partir do editor | Derivado | 2 | |
| RF-EDT-09 | Conjunto fechado de ferramentas (cortar, dividir e excluir áudio permitidos; vídeo sem corte) | Aprovado (29/11) | 2 | |
| RF-EDT-10 | Importar MP4 | Aprovado (29/11) | 1 | |
| RF-EDT-11 | Cortar e dividir clipe de áudio | Aprovado (29/11) | 2 | |
| RF-EDT-12 | Camadas de áudio por personagem | Aprovado (29/11) | 2 | |
| RF-EDT-13 | Excluir clipe e camada | Aprovado (29/11) | 2 | |
| RF-EDT-14 | Marcar falas | Derivado (necessário para RF-DUB-11) | 2 | |

## project-persistence

| ID | Requisito | Origem | Fase | Status da revisão |
|---|---|---|---|---|
| RF-PRJ-01 | Salvar e abrir projeto | Aprovado | 3 | |
| RF-PRJ-02 | Salvamento automático | Proposta | 3 | |
| RF-PRJ-03 | Recuperação após falha | Proposta | 3 | |
| RF-PRJ-04 | Projeto autocontido | Proposta | 3 | |
| RF-PRJ-05 | Compatibilidade entre versões do formato | Proposta | 3 | |
| RF-PRJ-06 | Exportar vídeo | Aprovado; MP4: Proposta | 3 | |
| RF-PRJ-07 | Exportar áudio | Proposta | 3 | |
| RF-PRJ-08 | Verificação de espaço em disco | Proposta | 3 | |
| RF-PRJ-09 | Exportar pacote de cena .dub | Aprovado (30/11) | 3 | |
| RF-PRJ-10 | Importar pacote de cena .dub | Aprovado (30/11) | 3 | |
| RF-PRJ-11 | Biblioteca local de cenas | Aprovado (30/11) | 3 | |

## scoring-progression

| ID | Requisito | Origem | Fase | Status da revisão |
|---|---|---|---|---|
| RF-SCO-01 | Nota do take por componentes | Aprovado; componentes: Proposta | 4 | |
| RF-SCO-02 | Explicação da nota | Proposta | 4 | |
| RF-SCO-03 | Nota e classificação da cena | Proposta | 4 | |
| RF-SCO-04 | Regras versionadas | Proposta | 4 | |
| RF-SCO-05 | Desafios por cena | Aprovado | 4 | |
| RF-SCO-06 | Perfis locais e convidado | Derivado | 1 (perfil) e 4 | |
| RF-SCO-07 | Progressão | Aprovado | 4 | |
| RF-SCO-08 | Histórico de desempenho | Aprovado | 4 | |
| RF-SCO-09 | Pontuação em multiplayer | Derivado | 5 | |

## session-core

| ID | Requisito | Origem | Fase | Status da revisão |
|---|---|---|---|---|
| RF-SES-01 | Modelo único de sessão | Aprovado | 0 | |
| RF-SES-02 | Single player como sessão de um jogador | Derivado | 0 e 1 | |
| RF-SES-03 | Estados e transições | Proposta | 0 | |
| RF-SES-04 | Host autoritativo | Derivado | 0 | |
| RF-SES-05 | Atribuição de personagens | Aprovado; regras: Derivado | 0 | |
| RF-SES-06 | Independência de transporte | Aprovado | 0 | |
| RF-SES-07 | Protocolo versionado | Proposta | 0 | |
| RF-SES-08 | Entrega confirmada de takes ao host | Aprovado | 0 (contrato) e 6 | |
| RF-SES-09 | Consolidação no host | Aprovado | 5 | |
| RF-SES-10 | Revisão sobre o projeto consolidado | Proposta | 5 | |
| RF-SES-11 | Saída de participante | Proposta | 5 | |
| RF-SES-12 | Registro de eventos da sessão | Proposta | 0 | |

## local-multiplayer

| ID | Requisito | Origem | Fase | Status da revisão |
|---|---|---|---|---|
| RF-LOC-01 | Sessão local com dois jogadores | Aprovado | 5 | |
| RF-LOC-02 | Seleção de personagens na mesma tela | Aprovado | 5 | |
| RF-LOC-03 | Áudio por jogador | Aprovado | 5 | |
| RF-LOC-04 | Gravação individual por vez | Aprovado | 5 | |
| RF-LOC-05 | Alternância ou divisão do controle | Aprovado | 5 | |
| RF-LOC-06 | Falas sobrepostas gravadas em sequência | Proposta | 5 | |
| RF-LOC-07 | Resultado e progressão por jogador | Derivado | 5 | |

## lan-multiplayer

| ID | Requisito | Origem | Fase | Status da revisão |
|---|---|---|---|---|
| RF-LAN-01 | Criar sala | Aprovado; limite de 2 a 4: Proposta | 6 | |
| RF-LAN-02 | Descobrir salas e entrar | Aprovado; entrada por endereço: Proposta | 6 | |
| RF-LAN-03 | Mesma cena instalada | Proposta | 6 | |
| RF-LAN-04 | Sincronização do estado | Aprovado; 1 s: Proposta | 6 | |
| RF-LAN-05 | Gravação individual em cada computador | Aprovado | 6 | |
| RF-LAN-06 | Envio automático ao host | Aprovado | 6 | |
| RF-LAN-07 | Resultados distribuídos | Aprovado; envio da trilha: Proposta | 6 | |
| RF-LAN-08 | Queda e reentrada de participante | Proposta | 6 | |
| RF-LAN-09 | Queda do host | Proposta | 6 | |
| RF-LAN-10 | Remover participante | Proposta | 6 | |
| RNF-LAN-11 | Sem configuração de roteador | Derivado | 6 | |
| RNF-LAN-12 | Tempo de consolidação | Proposta | 6 | |

## voice-effects

Origem: pedido de 28/11/2026 (efeitos nativos e adicionados pelo usuário, na criação do clipe e antes da publicação). Plugins de terceiros adiados para depois do MVP na mesma data.

| ID | Requisito | Origem | Fase | Status da revisão |
|---|---|---|---|---|
| RF-FX-01 | Cadeia de efeitos por take e por faixa | Derivado | 2 | |
| RF-FX-02 | Efeitos nativos: autotune, reverb, compressor | Aprovado | 2 | |
| RF-FX-03 | Efeitos não destrutivos | Proposta | 2 | |
| RF-FX-04 | Predefinições e até três controles principais | Proposta | 2 | |
| RF-FX-05 | Ouvir com efeitos durante a gravação (opcional) | Derivado ("na hora da criação do clipe"); padrão desligado: Proposta | 2 | |
| RF-FX-09 | Revisão final A/B antes de exportar | Aprovado ("antes da publicação"); A/B: Proposta | 3 | |
| RNF-FX-10 | Efeitos em tempo real (4 faixas x 3 efeitos) | Proposta | 2 | |
| RNF-FX-11 | Exportação igual à pré-visualização (-60 dB) | Proposta | 3 | |
| RF-FX-12 | Pontuação sobre a voz sem efeitos | Proposta | 4 | |
| RF-FX-13 | Efeitos no multiplayer como configuração | Derivado | 5 e 6 | |

## Verificação de consistência com as decisões aprovadas

Revisão feita em 28/11/2026 contra cada decisão aprovada:

| Decisão aprovada | Requisitos que a cobrem | Conflito encontrado |
|---|---|---|
| Experiência híbrida (estúdio, editor simplificado, jogo, gamificação, desafios, progressão, histórico) | RF-EXP-*, RF-EDT-*, RF-SCO-* | Nenhum |
| Editor funcional com controle real, sem complexidade profissional | RF-EDT-01 a 08 (controle), RF-EDT-09 (limite) | Nenhum |
| Usuário sente que dubla, não que opera editor | RF-EXP-02 (editor opcional), RF-EXP-04, RF-EXP-05 | Nenhum |
| Windows 10 e 11 | RNF-WIN-01, RNF-WIN-02 | Nenhum. O mínimo 22H2 restringe dentro do Windows 10, não exclui a versão |
| Instalador próprio | RF-WIN-04, RF-WIN-05 | Nenhum |
| Microfones e dispositivos de áudio | RF-AUD-*, RF-WIN-07 | Nenhum |
| Reprodução e exportação de vídeos | RF-DUB-04, RF-EDT-02, RF-PRJ-06 | Nenhum |
| Multiplayer local e LAN no Windows | RF-LOC-*, RF-LAN-*, RF-WIN-08 | Nenhum |
| Arquitetura preparada para Linux e macOS | RNF-WIN-12 | Nenhum |
| Modo local: dois jogadores, seleção, dispositivos, gravação individual, alternância ou divisão | RF-LOC-01 a 05 | Nenhum. RF-LOC-06 grava falas sobrepostas em sequência, o que é compatível com "gravação individual" |
| Modo LAN: host cria sala, entrada pela rede, sincronização, seleção, gravação individual, envio ao host, consolidação | RF-LAN-01 a 07, RF-SES-08, RF-SES-09 | Nenhum |
| Lógica de sessão separada do transporte | RF-SES-01, RF-SES-06 | Nenhum |
| Multiplayer como requisito arquitetural desde o início | RF-SES-01 a 07 na Fase 0, RF-SES-02 na Fase 1 | Nenhum |
| Efeitos de voz nativos, na criação do clipe e antes da publicação | RF-FX-01 a 05, RF-FX-09 a 13 | Conflito com a versão anterior de RF-EDT-09 (proibia "cadeia de efeitos") e com o item "efeitos de voz fora do MVP" da visão; os dois eram [Proposta] e foram ajustados em 28/11/2026 |
| Editor sem complexidade profissional, agora com efeitos | RF-FX-04 (predefinições, até 3 controles) | Nenhum. Pedido tratado como requisito funcional (com RNF-FX-10 e 11 como não funcionais) |
| Plugins de terceiros depois do MVP | IDs RF-FX-06 a 08 reservados; B1 em `08-backlog-pos-mvp.md` | Nenhum |
| Tecnologia: Tauri 2 | ADR-0006 e ADR-0011; nenhuma especificação nomeia tecnologia | Nenhum |
