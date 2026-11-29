# 06 — Estratégia de testes

## 1. Objetivos

1. Cada cenário das especificações vira teste automatizado ou roteiro manual registrado.
2. As regras de sessão são testadas uma vez e executadas contra todos os transportes (RF-SES-06).
3. Sincronia, durabilidade dos takes e exportação são medidas, não avaliadas no olho.
4. O Windows real (10 22H2 e 11) é testado em todas as fases.

## 2. Níveis de teste

| Nível | O que cobre | Onde roda | Quando |
|---|---|---|---|
| Unidade | Domínio: cena, fala, take, timeline, regras de sessão, pontuação, progressão, migração de projeto (`cargo test`); componentes da interface (Vitest) | CI Linux e Windows | A cada commit |
| Contrato de portas | Mesma suíte contra cada implementação de uma porta: transporte local, LAN e de teste; armazenamento; relógio | CI (LAN em loopback) | A cada commit |
| Integração | Gravação com adaptador real de áudio, reprodução de vídeo, exportação | Agente Windows | A cada merge |
| Sistema (ponta a ponta) | Ciclo completo por modo: single player, local, LAN | Máquinas Windows de teste | Fim de cada fase |
| Desempenho | Quadros descartados, falhas de buffer, tempo de consolidação | Máquina mínima | Fim das Fases 1, 3, 6 |
| Instalação | Instalar, atualizar, desinstalar, recusa de sistema não suportado | VMs limpas Windows 10 22H2 e 11 | Fases 0 e 6 |
| Usabilidade | Fluxo guiado, editor, multiplayer local | 5 a 8 jogadores novos | Fim das Fases 2, 4, 5 |

## 3. Testes específicos

### 3.1 Sincronia (RNF-AUD-06)
- **Teste de impulso**: a cena de teste tem um clique em instante conhecido; o clique sai pelo fone, é captado pelo microfone e a posição no take é comparada com a esperada. Limite: 20 ms.
- Executado por par de dispositivos: microfone USB, headset P2, headset USB e microfone integrado de notebook.
- No CI, uma versão sintética injeta áudio com atraso conhecido no adaptador de teste para validar a compensação.

### 3.2 Durabilidade (RF-DUB-08, RF-PRJ-03, RF-LAN-09)
- Encerrar o processo à força: logo após concluir um take, durante um salvamento automático e durante um envio LAN.
- Critério: todos os takes concluídos aparecem na reabertura; o manifesto abre no último estado completo.

### 3.3 Sessão e rede
- Suíte de contrato com casos de regras (atribuição, estados, comandos inválidos, versão de protocolo) executada contra transporte local, LAN em loopback e transporte de teste.
- Injeção de falhas no transporte de teste: atraso de 0 a 500 ms, perda de 5%, duplicação, queda e reconexão de participante, queda do host.
- Convergência: após cada roteiro de falhas, o estado de todos os participantes é igual ao do host (RF-SES-04).
- Integridade: take com hash alterado é recusado e reenviado (RF-SES-08).

### 3.4 Pontuação (RF-SCO-01 a 04)
- Fixtures de áudio gerados por script (voz sintética ou tom modulado, silêncio, saturação, entrada atrasada em 100, 250 e 500 ms).
- Nota esperada por fixture registrada; o teste falha se a nota mudar sem mudança de versão das regras.

### 3.5 Efeitos de voz (RF-FX-*)
- **Teste nulo**: take com cadeia em bypass deve ser idêntico, amostra a amostra, ao arquivo gravado (RF-FX-03).
- **Pré-visualização x exportação**: renderizar a mesma cena pelos dois caminhos e medir a diferença; limite -60 dB com efeitos nativos (RNF-FX-11).
- **Autotune**: tons de teste desafinados em ±30 e ±50 cents devem sair dentro de ±5 cents da nota da escala com correção máxima **[Proposta de limite]**; avaliação auditiva com 10 gravações reais.
- **Carga**: 4 faixas x 3 efeitos nativos na máquina mínima (RNF-FX-10).
- **Pontuação**: mesmo take com e sem efeitos tem a mesma nota (RF-FX-12).

### 3.6 Exportação (RF-PRJ-06, 07)
- Inspeção automática do arquivo gerado: duração, faixas de vídeo e áudio, resolução.
- Abertura manual no aplicativo de mídia padrão do Windows 10 e 11 em cada release candidate.

### 3.7 Windows
| Item | Como testar |
|---|---|
| Microfone bloqueado (RF-WIN-07) | Desligar o acesso de aplicativos da área de trabalho ao microfone nas Configurações e seguir o roteiro |
| Firewall (RF-WIN-08) | VM com firewall ativo, negar e depois aceitar a liberação |
| Escala (RNF-WIN-09) | Capturas de tela em 1280x720 a 100%, 1920x1080 a 150% e 3840x2160 a 200% |
| Usuário padrão (RF-WIN-04, RNF-WIN-10) | Instalar e usar com conta sem administrador e pasta de instalação somente leitura |
| Offline (RNF-WIN-11) | Rede sem internet em todos os modos |
| Conexão a quente (RF-AUD-04) | Remover e reconectar microfone USB durante o take |

## 4. Matriz mínima de ambientes

| Ambiente | Uso |
|---|---|
| Windows 10 22H2 x64, máquina mínima | Desempenho e ciclo completo |
| Windows 11 x64 atualizado | Ciclo completo e instalação |
| VMs limpas Windows 10 22H2 e 11 | Instalação e atualização |
| 4 computadores na mesma rede (cabo e Wi-Fi) | LAN |
| Agente Linux de CI | Testes do núcleo (portabilidade) |

## 5. Ferramentas (ADR-0011)

- Rust: `cargo test` em todos os crates; `cargo clippy` e `cargo fmt --check` no CI.
- Interface: Vitest; verificação de tipos com `tsc --noEmit`.
- Ponta a ponta do app Tauri: ferramenta definida na Fase 1. **[A verificar]**
- Protótipos de validação da Fase 0 ficam em `spikes/` e registram resultados no ADR-0006.

## 6. Rastreabilidade

- Cada teste automatizado leva no nome o ID do requisito (por exemplo, `RF-SES-05_personagem_sem_dono`).
- Cada roteiro manual cita o ID do requisito e o nome do cenário.
- O relatório de fim de fase lista os IDs da fase com resultado de cada cenário.
