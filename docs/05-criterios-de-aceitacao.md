# 05 — Critérios de aceitação

Os critérios de cada requisito são os **cenários** das especificações OpenSpec (`#### Scenario`). Este documento não os repete: define quando uma **fase** e o **MVP** estão aceitos, e registra a aceitação desta atualização de planejamento.

## 1. Critérios de saída por fase

Uma fase só é aceita quando **todos** os itens abaixo forem verdadeiros.

### Comuns a todas as fases (1 a 6)

- [ ] Todos os cenários dos requisitos da fase (coluna Fase de `01-requisitos.md`) passam, automatizados ou por roteiro manual registrado.
- [ ] `openspec validate --strict` passa e a change da fase está arquivada.
- [ ] Testes do núcleo passam no CI em Linux e em Windows (RNF-WIN-12).
- [ ] Ciclo da fase executado em Windows 10 22H2 e Windows 11 x64 (RNF-WIN-01).
- [ ] Nenhum take concluído perdido nos testes de falha da fase (RF-DUB-08).
- [ ] Nenhum requisito de fase anterior quebrou (suíte de regressão verde).

### Fase 0 — Fundação arquitetural

- [x] ADR-0006 com status Aceito (Tauri 2, 28/11/2026).
- [ ] Validações V1 a V8 do Tauri registradas no ADR-0006 com resultado aprovado ou contorno documentado.
- [ ] Requisitos mínimos de hardware medidos e registrados (RNF-WIN-03).
- [ ] Suíte de contrato de sessão passando com transporte local e transporte de teste com atraso, perda e queda (RF-SES-06).
- [ ] Single player representado como sessão de um participante nos testes (RF-SES-02).
- [ ] Esqueleto do instalador NSIS instala e desinstala por usuário em VM limpa sem internet (RF-WIN-04).
- [ ] App Tauri mínimo abre no Windows 10 22H2 e no Windows 11 e cria uma sessão single player pelo núcleo em Rust.

### Fase 1 — Motor de dublagem

- [ ] Cena de teste de 3 minutos dublada do início ao fim por uma pessoa sem ajuda.
- [ ] Teste de impulso com desvio de no máximo 20 ms em pelo menos 3 pares de dispositivos (RNF-AUD-06).
- [ ] Encerramento forçado durante a gravação não perde takes concluídos (RF-DUB-08).
- [ ] Reprodução com no máximo 1% de quadros descartados na máquina mínima (RNF-WIN-13).

### Fase 2 — Editor

- [ ] Todas as operações de RF-EDT-01 a 08 com desfazer e refazer.
- [ ] Revisão de interface confirma que só as ferramentas de RF-EDT-09 aparecem.
- [ ] Teste com usuários: pelo menos 6 de 8 participantes ajustam um take atrasado sem ajuda.
- [ ] Autotune, reverb e compressor nativos aplicados por predefinição e removidos sem alterar o arquivo do take (RF-FX-02, 03).
- [ ] 4 faixas com 3 efeitos nativos cada, sem falha de buffer na máquina mínima (RNF-FX-10).
- [ ] Teste com usuários: pelo menos 6 de 8 aplicam uma predefinição de efeito a um personagem sem ajuda (RF-FX-04).

### Fase 3 — Salvamento e exportação

- [ ] Projeto salvo, fechado e reaberto com estado idêntico (comparação do manifesto).
- [ ] Queda durante salvamento automático não corrompe o projeto (RF-PRJ-03).
- [ ] MP4 exportado toca no aplicativo de mídia padrão do Windows 10 e 11 e tem a duração da cena com diferença de no máximo um quadro (RF-PRJ-06).
- [ ] Exportação com efeitos nativos difere da pré-visualização em menos de -60 dB (RNF-FX-11); revisão final com A/B funcionando (RF-FX-09).

### Fase 4 — Pontuação e gamificação

- [ ] Pontuação determinística na suíte de fixtures de áudio (RF-SCO-01).
- [ ] Desafios, níveis e histórico funcionando com 2 perfis no mesmo PC.
- [ ] Nota do take não muda ao adicionar ou remover efeitos (RF-FX-12).
- [ ] Teste com jogadores: pelo menos 6 de 8 concluem a primeira cena sem abrir o editor (objetivo O2).

### Fase 5 — Multiplayer local

- [ ] Dupla conclui cena nos modos de controle compartilhado e dividido (RF-LOC-05).
- [ ] Sessão com um microfone para dois e com dois microfones (RF-LOC-03).
- [ ] Falas sobrepostas montadas nas posições corretas (RF-LOC-06).
- [ ] Mesma suíte de regras de sessão da Fase 0 passando no modo local (RF-SES-01).

### Fase 6 — Multiplayer LAN e release

- [ ] Sessão com 2, 3 e 4 computadores em Wi-Fi e em cabo, sem internet (RNF-LAN-11).
- [ ] Suíte de contrato de sessão passando com o transporte LAN (RF-SES-06).
- [ ] Queda e reentrada de participante e queda do host sem perda de takes (RF-LAN-08, 09).
- [ ] Instalador público assinado, atualização preservando dados, recusa em sistema não suportado (RF-WIN-04, 05, RNF-WIN-02, 06).
- [ ] Firewall: primeira hospedagem com o firewall ativo funciona após a liberação (RF-WIN-08).

## 2. Aceitação do MVP

O MVP é aceito quando:

1. As Fases 0 a 6 estão aceitas.
2. Os 104 requisitos estão implementados, com cenários passando.
3. Os objetivos O1 a O6 de `00-visao-e-objetivos.md` foram medidos e atingidos.
4. Não há requisito marcado como [Proposta] sem revisão em `01-requisitos.md`.

## 3. Aceitação desta atualização de planejamento (28/11/2026)

| Critério pedido | Situação | Evidência |
|---|---|---|
| Decisões registradas na documentação | Atendido | `00-visao-e-objetivos.md`, ADR-0001 a ADR-0004 |
| Especificações OpenSpec refletem as decisões | Atendido | 11 capacidades em `openspec/specs/` (inclui `voice-effects`), após o arquivamento da change base; `openspec validate --strict` sem erros |
| Roadmap atualizado | Atendido | `04-mvp-e-roadmap.md` |
| Requisitos de Windows explícitos | Atendido | `windows-platform` (13 requisitos), seção 9 de `02-arquitetura.md` |
| Dois modos multiplayer documentados | Atendido | `local-multiplayer`, `lan-multiplayer`, `session-core`, seções 4 e 5 de `02-arquitetura.md`, seções 7 e 8 de `03-design-interface.md` |
| Critérios de aceitação definidos | Atendido | Este documento e os cenários das especificações |
| Sem requisitos contraditórios com as decisões | Atendido | Tabela de verificação em `01-requisitos.md` (inclui o ajuste de RF-EDT-09 para os efeitos de voz) |
| Efeitos de voz nativos registrados (pedido de 28/11/2026) | Atendido | `voice-effects` (10 requisitos), ADR-0010, critérios C12 e C14 no ADR-0006 |
| Tauri 2 registrado | Atendido | ADR-0006 (Aceito), ADR-0011 |
| Plugins de terceiros depois do MVP | Atendido | `08-backlog-pos-mvp.md` (B1), IDs reservados |
| Primeira change de implementação pronta | Atendido | `openspec/changes/setup-project-foundation/` |
| Prós e contras das tecnologias | Atendido | `07-comparativo-tecnologias.md` |
