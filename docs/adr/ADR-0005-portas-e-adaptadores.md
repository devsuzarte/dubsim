# ADR-0005 — Arquitetura em camadas com portas e adaptadores

- Status: Aceito (28/11/2026, no "pode começar" da implementação)
- Data: 28/11/2026
- Origem: proposta técnica para atender à portabilidade aprovada (ADR-0002) e à independência de transporte (ADR-0004)

## Contexto
O núcleo precisa ser testável sem Windows e sem rede, e a tecnologia base ainda não foi escolhida (ADR-0006).

## Decisão proposta
Camadas domínio → aplicação → portas → adaptadores, com dependências só para baixo. Portas: AudioInput, AudioOutput, VideoPlayback, SceneClock, Storage, ProjectRepository, Exporter, Transport, FileTransfer, Discovery, PlatformInfo, Log. Os adaptadores são injetados na inicialização.

## Consequências
- O núcleo roda em CI Linux (RNF-WIN-12).
- A troca de tecnologia de interface ou de áudio afeta só adaptadores.
- Custo: interfaces a manter e disciplina de dependências verificada na revisão.

## Alternativas consideradas
- Código organizado pela estrutura do motor escolhido: mais rápido no início, mas prende o núcleo à tecnologia.
