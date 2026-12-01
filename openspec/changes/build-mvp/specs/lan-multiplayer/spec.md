## MODIFIED Requirements

### Requirement: RF-LAN-02 Descobrir salas e entrar
O participante SHALL achar a sala pelo código em até 5 segundos, sem precisar de porta de entrada liberada no firewall: o host anuncia a sala e responde a perguntas pelo código no broadcast de cada interface de rede. Quando a descoberta não funcionar, ele SHALL poder entrar pelo endereço e porta que a sala mostra. O host SHALL responder ao "entrar" com o estado da sala e o roteiro da cena, sem mandar o pacote da cena (RF-LAN-14).

#### Scenario: Entrada por endereço
- **WHEN** o participante digita o endereço e a porta do host numa rede em que o anúncio não chega
- **THEN** ele entra na sala normalmente

#### Scenario: PC com adaptador virtual
- **WHEN** o host tem Wi-Fi e um adaptador virtual (Hyper-V/WSL)
- **THEN** a pergunta pelo código sai também pelo Wi-Fi e a sala mostra o endereço do Wi-Fi primeiro

#### Scenario: Cena grande
- **WHEN** o participante entra numa sala cuja cena tem um vídeo de 300 MB
- **THEN** ele vê a sala e os personagens na hora, e a cena só é transferida quando ele pedir

## ADDED Requirements

### Requirement: RF-LAN-14 Baixar a cena da sala
Depois de entrar, o participante que não tiver a cena SHALL ver o botão "Baixar a cena"; a cena baixada MUST ficar na biblioteca dele. Cada cena SHALL ter um código fixo (o mesmo depois de editada) e uma versão tirada do conteúdo; quem já tiver o mesmo código e versão MUST NOT baixar de novo. A sala SHALL mostrar, para cada pessoa, "Pronto", "Baixando N%" ou "Sem a cena", e a gravação MUST NOT começar enquanto alguém não tiver a cena (código `scene_not_ready`).

#### Scenario: Baixar e ficar pronto
- **WHEN** um participante sem a cena entra e clica em "Baixar a cena"
- **THEN** todos veem o status dele passar por "Baixando N%" até "Pronto", e a cena aparece na biblioteca dele

#### Scenario: Já tem a cena
- **WHEN** um participante entra numa sala cuja cena (mesmo código e versão) já está na biblioteca dele
- **THEN** ele aparece como "Pronto" sem baixar nada

#### Scenario: Versão diferente
- **WHEN** o participante tem a cena com outra versão (editada)
- **THEN** ele aparece como "Sem a cena" e precisa baixar a versão da sala

### Requirement: RF-LAN-17 Entrar como espectador
"Entrar em sala" SHALL ser um popup na tela inicial, só com o código da sala (ou endereço) e o erro embaixo do campo; quem entra escolhe na sala, ao lado do próprio nome, entre "Dublar" e "Assistir" (RF-SES-16). O espectador MUST NOT precisar da cena nem de microfone; na sala vê quem dubla quem e o andamento da gravação, e recebe a cena dublada para a estreia (na hora, se chegar atrasado). A nota dele MUST NOT entrar no histórico do perfil. O host vê os espectadores e pode removê-los.

#### Scenario: Assistir pela rede
- **WHEN** um amigo entra pela tela inicial, escolhe "Assistir" na sala e os outros começam a dublar
- **THEN** ele acompanha o andamento e, quando todos terminam, assiste à estreia junto com todos

#### Scenario: Nota com o espectador
- **WHEN** os dubladores pedem a nota
- **THEN** o espectador vê a mesma nota, sem ela entrar no histórico dele

#### Scenario: Sala sem cabeçalho
- **WHEN** alguém abre a sala (hospedando ou entrando)
- **THEN** a seta de voltar e o título ficam acima do quadro do código, tudo centralizado, e a cena da sala aparece com a capa à esquerda do nome, da duração, dos personagens e das falas

#### Scenario: Espectador atrasado
- **WHEN** um espectador entra quando a estreia já começou
- **THEN** ele recebe a cena dublada e pode assistir

### Requirement: RF-LAN-15 Indicar cena
Participantes SHALL poder indicar uma cena da própria biblioteca; o host vê a lista "Cenas indicadas" (nome, duração, personagens, quem indicou) e pode usar uma. Se o host já tiver o mesmo código e versão, MUST usar a dele; senão, a cena vem do PC de quem indicou. Indicação repetida da mesma cena MUST NOT duplicar a lista.

#### Scenario: Usar indicada
- **WHEN** o host clica em "Usar esta" numa cena indicada que ele não tem
- **THEN** a cena chega do PC de quem indicou, entra na biblioteca do host e vira a cena da sala

### Requirement: RF-LAN-16 Trocar de cena e voltar ao lobby
O host SHALL poder trocar a cena na sala (antes da gravação ou depois da nota) sem fechar a sala: a rodada recomeça do zero na escolha de personagens e quem não tiver a cena nova fica "Sem a cena". Na tela da nota, no multijogador, SHALL haver "Voltar ao lobby" (o host abre a próxima rodada e todos voltam para a sala dele) e "Sair da sala".

#### Scenario: Trocar a cena
- **WHEN** o host troca a cena da sala depois da nota
- **THEN** todos voltam para a escolha de personagens da cena nova, com o mesmo código de sala

#### Scenario: Voltar ao lobby
- **WHEN** o host clica em "Voltar ao lobby" na nota
- **THEN** ele e os participantes voltam para a sala, com os personagens livres (para cada um escolher dublar ou assistir) e sem gravações


### Requirement: RF-LAN-13 Liberar o Firewall do Windows
No Windows, a sala do host SHALL avisar quando o app não tem regra de entrada no Firewall e oferecer "Liberar no Firewall", que, com a confirmação do Windows, troca as regras do app (inclusive as de bloqueio criadas quando o aviso do Windows foi fechado) por uma regra de entrada liberada em todas as redes.

#### Scenario: Rede pública
- **WHEN** a rede do host está como "Pública" e o app ainda não tem regra
- **THEN** a sala mostra o aviso e, depois de "Liberar no Firewall" e da confirmação do Windows, os amigos acham a sala pelo código
