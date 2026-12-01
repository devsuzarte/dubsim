## MODIFIED Requirements

### Requirement: RF-LAN-02 Descobrir salas e entrar
O participante SHALL achar a sala pelo código em até 5 segundos, sem precisar de porta de entrada liberada no firewall: o host anuncia a sala e responde a perguntas pelo código no broadcast de cada interface de rede. Quando a descoberta não funcionar, ele SHALL poder entrar pelo endereço e porta que a sala mostra. O host SHALL responder ao "entrar" com o estado da sala antes de mandar o pacote da cena.

#### Scenario: Entrada por endereço
- **WHEN** o participante digita o endereço e a porta do host numa rede em que o anúncio não chega
- **THEN** ele entra na sala normalmente

#### Scenario: PC com adaptador virtual
- **WHEN** o host tem Wi-Fi e um adaptador virtual (Hyper-V/WSL)
- **THEN** a pergunta pelo código sai também pelo Wi-Fi e a sala mostra o endereço do Wi-Fi primeiro

#### Scenario: Cena grande
- **WHEN** o participante entra numa sala cuja cena tem um vídeo de 300 MB
- **THEN** ele vê a sala e os personagens antes de a cena terminar de chegar

## ADDED Requirements

### Requirement: RF-LAN-13 Liberar o Firewall do Windows
No Windows, a sala do host SHALL avisar quando o app não tem regra de entrada no Firewall e oferecer "Liberar no Firewall", que, com a confirmação do Windows, troca as regras do app (inclusive as de bloqueio criadas quando o aviso do Windows foi fechado) por uma regra de entrada liberada em todas as redes.

#### Scenario: Rede pública
- **WHEN** a rede do host está como "Pública" e o app ainda não tem regra
- **THEN** a sala mostra o aviso e, depois de "Liberar no Firewall" e da confirmação do Windows, os amigos acham a sala pelo código
