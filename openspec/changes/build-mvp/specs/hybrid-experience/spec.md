## ADDED Requirements

### Requirement: RNF-EXP-07 Animações com movimento reduzido
As animações de interface SHALL durar no máximo 600 ms por transição, MUST NOT impedir cliques ou teclas enquanto acontecem e MUST ser trocadas por transições sem movimento quando o sistema operacional pedir movimento reduzido.

#### Scenario: Movimento reduzido ligado
- **WHEN** o Windows está com as animações desligadas e o jogador troca de tela
- **THEN** a nova tela aparece sem deslocamento nem escala animados

#### Scenario: Clique durante a transição
- **WHEN** o jogador clica num botão enquanto a tela ainda está animando
- **THEN** o clique é atendido sem esperar o fim da animação
