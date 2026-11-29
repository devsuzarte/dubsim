# ADR-0004 — Núcleo de sessão independente do transporte, com host autoritativo

- Status: Aceito
- Data: 28/11/2026
- Origem: decisão aprovada ("separar a lógica da sessão da implementação de transporte"); o host autoritativo deriva de "envio das gravações ao host" e "consolidação dos resultados"

## Contexto
Single player, local e LAN precisam das mesmas regras (atribuição de personagens, estados, consolidação). Se cada modo tiver sua lógica, as regras divergem.

## Decisão
- Um núcleo de sessão recebe **comandos**, valida contra o estado e emite **eventos**.
- O **host** mantém o estado oficial; participantes aplicam só eventos confirmados.
- O núcleo depende de um contrato de transporte (mensagens ordenadas e confiáveis + transferência de arquivos com confirmação).
- Implementações: transporte **local** (mesmo processo: single player e multiplayer local), transporte **LAN** e transporte **de teste** (injeta atraso, perda e queda).
- Single player é sessão de um participante que também é host.
- Uma única suíte de testes de contrato roda contra todos os transportes.

## Consequências
- Requisitos RF-SES-01 a 12.
- Single player ganha uma pequena camada extra de indireção desde a Fase 1.
- Protocolo de mensagens versionado desde a primeira versão (RF-SES-07).

## Alternativas consideradas
- Lógica direta no motor e adaptação posterior: descartado (adiaria decisões de multiplayer).
- Estado ponto a ponto sem host: descartado (validação mais complexa e incompatível com a consolidação no host).
