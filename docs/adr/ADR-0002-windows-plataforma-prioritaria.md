# ADR-0002 — Windows como plataforma prioritária do MVP

- Status: Aceito
- Data: 28/11/2026
- Origem: decisão de produto aprovada; versão mínima e arquitetura são proposta técnica

## Contexto
É preciso escolher a plataforma do MVP sem fechar a porta para outras.

## Decisão
O MVP é para Windows 10 e 11, com instalador próprio, suporte a microfones e dispositivos de áudio, reprodução e exportação de vídeos e multiplayer local e LAN. A arquitetura fica preparada para Linux e macOS sem comprometer o desenvolvimento inicial.

Proposta técnica incluída (aguarda confirmação na tarefa 1.1): mínimo Windows 10 22H2 e Windows 11, apenas x64; instalação por usuário sem administrador.

## Consequências
- Capacidade `windows-platform` (13 requisitos) e seção 9 de `docs/02-arquitetura.md`.
- O núcleo não pode usar APIs do Windows (RNF-WIN-12); CI roda o núcleo em Linux desde a Fase 0.
- A Microsoft encerrou o suporte ao Windows 10 em 14/10/2025; o suporte da tecnologia base ao Windows 10 é critério do ADR-0006.
- Requisitos mínimos de hardware serão medidos na validação V8 da Fase 0, não estimados (RNF-WIN-03).

## Alternativas consideradas
- Multiplataforma desde o MVP: descartado, aumenta a matriz de testes antes de validar o produto.
- Incluir Windows 10 anteriores ao 22H2 e 32 bits: proposta de excluir, por estarem fora de suporte e reduzirem as tecnologias possíveis.
