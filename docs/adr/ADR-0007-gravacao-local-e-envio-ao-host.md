# ADR-0007 — Gravação local, posição pelo tempo da cena e envio de arquivos ao host

- Status: Aceito (28/11/2026, no "pode começar" da implementação)
- Data: 28/11/2026
- Origem: proposta técnica para "gravação individual" e "envio das gravações ao host" (ADR-0003)

## Contexto
No LAN, cada jogador grava no seu computador e o host consolida. É preciso que a sincronia não dependa da rede e que uma queda não perca gravações.

## Decisão proposta
1. Cada computador reproduz a cena localmente e posiciona o take pelo relógio da cena, compensando a latência calibrada dos dispositivos.
2. O take é salvo em disco como PCM sem perdas antes de aparecer como concluído.
3. O take é enviado ao host como arquivo, com hash; só é considerado entregue após confirmação do host; envios continuam após reconexão.
4. Áudio não é transmitido ao vivo no MVP.

## Consequências
- Requisitos RF-DUB-06, 08, RF-SES-08, RF-LAN-05, 06, 08, 09.
- Os jogadores não se ouvem ao vivo durante a gravação na LAN; ouvem o resultado na estreia (RF-LAN-07).
- Cada participante precisa ter a cena instalada (RF-LAN-03).

## Alternativas consideradas
- Streaming ao vivo para o host gravar: sincronia passaria a depender da rede e uma queda perderia o take.
- Transferir a cena do host para os participantes: aumenta tráfego e envolve direitos de distribuição do conteúdo; fora do MVP.
