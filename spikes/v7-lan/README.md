# V7 — Envio de takes entre dois computadores na rede local

Protótipo descartável da Fase 0 (tarefa 6.7). Critério do ADR-0006: **C6** (20 takes íntegros entre
2 computadores). Requisitos relacionados: RF-SES-08 (entrega confirmada), RF-LAN-02 (descoberta e
entrada por endereço), RF-LAN-06 (envio ao host), RF-WIN-08 (Firewall do Windows).

## Como funciona

- O **host** escuta em TCP (porta 47800) e anuncia a sala por UDP broadcast (porta 47801) a cada segundo.
- O **participante** descobre a sala (ou recebe `--endereco IP:porta`) e envia 20 takes sintéticos de
  1,44 MB cada (10 s, 48 kHz, 24 bits, mono), cada um com seu SHA-256.
- O host grava cada take em disco e só depois confere o hash: se confere, responde `ack`; se não, `recusa`,
  e o participante reenvia. A opção `--corromper 3,7` estraga de propósito a primeira cópia desses takes.

## Resultado no ambiente Linux do assistente (loopback, referência)

- `cargo test --release`: 4 de 4 testes (20 takes íntegros; 3 cópias corrompidas recusadas e reenviadas;
  anúncio e descoberta; formato do quadro).
- Linha de comando, host e participante em processos separados no mesmo computador, com 1 cópia
  corrompida: 20/20 confirmados, 1 reenvio, 28,8 MB em 2,2 s.

## Como rodar no Windows (você)

Precisa de 2 computadores no mesmo roteador (Wi-Fi ou cabo) e dos pré-requisitos
(`scripts\instalar-prerequisitos.ps1`) nos dois, ou copie o executável compilado
(`target\release\v7-lan.exe` da pasta de build) para o segundo computador.

1. Nos dois PCs, abra o PowerShell em `spikes\v7-lan` e rode `cargo build --release`.
2. **PC 1 (host):** `cargo run --release -- host --sala "Estúdio do Ben"`.
   - Na primeira vez, o Windows pode mostrar um aviso do Firewall pedindo para permitir o acesso à
     rede. **Anote exatamente o que apareceu** (quais redes: privada/pública) e **permita em rede privada**.
3. **PC 2 (participante), com descoberta:** `cargo run --release -- participante --descobrir`.
   - Se aparecer "nenhuma sala em 5 s", rode no PC 1 `ipconfig` para ver o IPv4 e use
     `cargo run --release -- participante --endereco 192.168.X.Y:47800`.
4. Repita o passo 3 com `--corromper 3,7` para conferir a recusa e o reenvio.
5. Repita uma vez com o host negando o aviso do Firewall (ou com a regra removida), para registrar o
   que acontece quando a conexão é bloqueada (subsídio para a mensagem de RF-WIN-08).

## O que colar de volta na conversa

- O conteúdo de `out\v7-resultado.txt` dos dois PCs.
- O texto ou print do aviso do Firewall e o que você escolheu.
- Se a descoberta funcionou (tempo) ou se precisou do endereço manual; tipo de rede (Wi-Fi/cabo).

## Tabela de resultados (preencher)

| Rede | Descoberta (s) | Takes íntegros | Reenvios | Tempo total (s) | Aviso do Firewall | C6 |
|---|---|---|---|---|---|---|
| | | /20 | | | | |

## Fatos sobre o Firewall do Windows

- A Microsoft documenta que, para conexões de entrada de um app, o Windows mostra um aviso para
  permitir o app, e que depois que as regras são criadas elas precisam ser apagadas para o aviso
  aparecer de novo; se o usuário negou, o tráfego continua bloqueado. **[Verificado]**
  Fonte: https://learn.microsoft.com/windows/security/operating-system-security/network-security/windows-firewall/rules
- Por isso o produto deve detectar o bloqueio e orientar (RF-WIN-08) em vez de depender só do aviso.
- Se o perfil da rede estiver como **Pública**, o Windows desliga a descoberta de rede e é mais restritivo.
  **[Verificado]** Fonte: https://learn.microsoft.com/en-us/training/modules/manage-defender-windows-client/5-manage-windows-defender-firewall
- Se o broadcast UDP chega em todas as redes domésticas (alguns roteadores isolam clientes Wi-Fi) fica
  **[A verificar]** neste teste; a entrada por endereço é o caminho alternativo (RF-LAN-02).

## Limitações

Protótipo de bancada: um participante por vez, sem criptografia, sem retomada de envio parcial. O
transporte LAN do produto (Fase 6) implementa o contrato de `crates/dubsim-transport` e passa na mesma
suíte de contrato.
