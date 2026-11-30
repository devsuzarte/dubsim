# dubsim-net

Transporte LAN do multiplayer (RF-LAN-*, ADR-0004, ADR-0011 §9): implementa o trait
`dubsim_transport::Transport` sobre TCP, com descoberta de salas por UDP broadcast. Não usa APIs
exclusivas do Windows; só a biblioteca padrão (`std::net`, threads).

## API

| Item | O que faz |
|---|---|
| `room_code() -> String` | Código de sala de 6 caracteres do alfabeto `ABCDEFGHJKMNPQRSTUVWXYZ23456789` (sem `0`, `O`, `1`, `I`, `L`). Não criptográfico. |
| `normalize_room_code(&str) -> Option<String>` | Normaliza o código digitado (maiúsculas, sem espaços nem hífens). |
| `LanTransport::host(local, port)` | Host: escuta em `0.0.0.0:port` (0 = porta livre; padrão `DEFAULT_PORT` = 47800). |
| `LanTransport::bind(local, addr)` | Como `host`, num endereço escolhido (ex.: `127.0.0.1:0` em testes). |
| `LanTransport::join(local, host_addr)` | Participante: conecta e faz o aperto de mão; erro em português se a versão de protocolo diferir. Reconecta sozinho se cair. |
| `LanTransport::connect(&self, addr)` | Conecta a mais um ponto (usado pela rede de teste em malha). |
| `LanTransport::local_addr()` | Endereço de escuta (host) ou da conexão com o host (participante). |
| `impl Transport for LanTransport` | `send`, `send_file`, `acknowledge_file`, `pending_files`, `connected_peers`, `poll`. |
| `discovery::announce(code, tcp_port) -> AnnounceHandle` | Anuncia a sala a cada 1 s para `255.255.255.255:47801`; para no `Drop`. |
| `discovery::find(code, timeout) -> Option<SocketAddr>` | Escuta a porta UDP 47801 e devolve IP de quem anunciou + porta TCP anunciada. |
| `discovery::announce_to` / `discovery::find_on_port` | Mesmas funções com destino/porta escolhidos (porta configurável, testes). |

`local` é o `ParticipantId`; o `PeerId` do transporte usa o mesmo texto.

Semântica igual à do `LocalTransport`: ordem e entrega única por par; envio para par conhecido
mas desconectado fica na fila e segue na reconexão; queda gera `PeerDisconnected`; reconexão (do
mesmo processo ou de um processo novo com o mesmo identificador) gera `PeerConnected`; arquivo
só sai de `pending_files` com `FileAcknowledged`; cópia com SHA-256 diferente gera `FileRejected`
no receptor, `FileResent` no remetente e reenvio automático no fim do fluxo.

Orientado a `poll`: cada conexão tem uma thread leitora e uma escritora que alimentam filas
internas (um `Mutex` por ponto); `poll()` só drena os eventos. O host tem uma thread de escuta;
quem discou tem uma thread de reconexão (tentativa a cada 250 ms) enquanto o enlace estiver
caído. Descartar o `LanTransport` fecha tudo.

## Protocolo de fio (versão 1)

Quadro TCP: `u32` big-endian com o tamanho do cabeçalho (até 64 KiB), cabeçalho JSON, `u32`
big-endian com o tamanho dos dados (até 16 MiB) e os dados binários.

Cabeçalhos (`"tipo"`):

| Tipo | Campos | Uso |
|---|---|---|
| `ola` | `app` = `"dubsim"`, `protocolo`, `par`, `instancia` | 1º quadro de cada lado. `instancia` é aleatória por execução e revela reinício do processo do par. |
| `recusa` | `motivo` | Conexão recusada (app ou versão diferente, mesmo identificador). |
| `retomar` | `recebido_ate` | 2º quadro de cada lado: maior `seq` já processado deste par; o outro reenvia o resto. |
| `dados` | `seq`, `conteudo` | Conteúdo confiável e numerado por enlace. |
| `ack` | `ate` | Confirmação cumulativa: recebido **e processado** até `ate`. |
| `ping` | — | Sinal de vida a cada 1 s em enlace ocioso. |

`conteudo` (`"tipo"`): `mensagem` (bytes nos dados), `mensagem_parte` (pedaço de mensagem maior
que 16 MiB), `arquivo_inicio` (`arquivo`, `tamanho`, `sha256` em hexadecimal, `tentativa`),
`arquivo_bloco` (`arquivo`, `indice`; blocos de 64 KiB nos dados), `arquivo_fim`,
`arquivo_confirmado` e `arquivo_recusado`.

Confiabilidade: cada quadro `dados` fica na fila de saída até o `ack`; reações (recusa de cópia,
reenvio) entram na fila antes do `ack` do quadro que as causou. Na reconexão, o `retomar` diz o
que reenviar e o receptor descarta `seq` repetido; assim nada se perde nem se repete, e um
arquivo interrompido no meio continua do bloco seguinte. Sem receber nada por 5 s
(`IDLE_TIMEOUT`), o enlace é considerado caído.

## Ganchos de teste

A feature `ganchos-teste` (desligada no aplicativo) expõe `LanTransport::probe()` →
`LanProbe` (`block`/`unblock` de um par, `corrupt_next_file`, `link_status`, `activity`) e
`teste::LoopbackNetwork`, que implementa `dubsim_transport::contract::ContractNetwork` com pontos
em `127.0.0.1` e portas livres, ligados em malha. `settle()` espera, em tempo real (limite de
30 s), até os enlaces estarem no estado pedido e sem quadros sem confirmação.

## Como testar

```
cargo test -p dubsim-net
cargo test -p dubsim-contract-tests --test sessao_sobre_lan
```

`tests/contrato_lan.rs` roda `contract::run_all(LoopbackNetwork::new)` (todos os casos, nenhum
pulado) e cenários da LAN: take de 1,44 MB em blocos, reconexão automática do participante,
reentrada de processo novo, queda do host, versão de protocolo diferente, host inalcançável,
mensagem maior que um quadro e anúncio/busca UDP em `127.0.0.1`.

## [A verificar]

- **Firewall do Windows**: o aviso ao abrir a porta TCP de escuta do host (47800) no app
  instalado, em rede privada e pública, e a mensagem de bloqueio (RF-WIN-08). Os testes daqui
  escutam só em `127.0.0.1`.
- **Broadcast UDP no Windows**: se o anúncio para `255.255.255.255:47801` passa pelo Firewall
  sem regra, se sai por todos os adaptadores em PCs com mais de uma interface e se roteadores
  com isolamento de clientes Wi-Fi o entregam. Alternativa: entrada por endereço e porta
  (RF-LAN-02).
- Duas buscas (`find`) abertas no mesmo computador: a segunda falha por porta em uso (o soquete
  não usa `SO_REUSEADDR`); comportamento no Windows a confirmar.
- Tempos (`IDLE_TIMEOUT` 5 s, ping 1 s, reconexão 250 ms) em Wi-Fi doméstico real.
- Limite de memória das filas e par que nunca volta (o conteúdo fica guardado até o
  `LanTransport` ser descartado).
- Reinício do processo do par: o que estava na fila e ainda não confirmado é reenviado à
  instância nova (pode chegar de novo se a instância antiga já o tinha processado sem
  confirmar).
- Sem criptografia nem autenticação: qualquer computador da rede que fale o protocolo pode se
  conectar com qualquer identificador; o núcleo de sessão decide quem participa.
