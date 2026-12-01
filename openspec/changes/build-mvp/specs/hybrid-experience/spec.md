## MODIFIED Requirements

### Requirement: RF-EXP-01 Modos integrados da experiência
O sistema SHALL organizar a experiência em modos conectados: Início (biblioteca de cenas e perfil), Editor (preparar a cena), Estúdio (só gravação), Sala (dublar com amigos) e Resultados (pontuação e estreia). A cena a dublar MUST ser escolhida na biblioteca do Início; o Estúdio MUST NOT oferecer troca de cena. O usuário MUST conseguir ir da escolha da cena até o resultado pontuado sem sair do aplicativo e sem ferramenta externa.

#### Scenario: Ciclo completo dentro do aplicativo
- **WHEN** o jogador escolhe uma cena na biblioteca, aciona "Dublar sozinho", grava todas as falas e conclui
- **THEN** o sistema exibe a tela de Resultados com a pontuação e permite assistir à dublagem montada, sem abrir nenhum programa externo

#### Scenario: Duas formas de jogar
- **WHEN** o jogador escolhe uma cena na biblioteca
- **THEN** o Início oferece apenas "Dublar sozinho" e "Dublar com amigos", além de "Editar cena"

### Requirement: RF-EXP-02 Fluxo guiado com próximo passo visível
O sistema SHALL conduzir o usuário pela sequência escolher cena, escolher forma de jogar, gravar falas e ver resultado, mantendo sempre visível a ação do próximo passo. No modo sozinho, o jogador SHALL ficar com todos os personagens e gravar todas as falas com o mesmo microfone, sem tela de escolha de personagem.

#### Scenario: Dublar sozinho sem escolher personagem
- **WHEN** o jogador aciona "Dublar sozinho" numa cena com dois personagens
- **THEN** o Estúdio abre já na primeira fala, com as falas dos dois personagens na ordem do roteiro

#### Scenario: Concluir cena sem abrir o editor
- **WHEN** o jogador grava todas as falas e aciona "Concluir" sem abrir o editor
- **THEN** o sistema monta a dublagem com o take ativo de cada fala na posição gravada e calcula a pontuação

#### Scenario: Próximo passo sempre indicado
- **WHEN** o jogador termina de gravar a última fala pendente
- **THEN** a barra de ações destaca "Concluir"

### Requirement: RF-EXP-03 Editor integrado ao fluxo de dublagem
O editor SHALL ser aberto pela ação "Editar cena" do Início ou ao importar um MP4, e o seu fluxo SHALL terminar em "Salvar edição". O Estúdio MUST NOT oferecer ferramentas de edição, efeitos de voz nem exportação; quem dubla só grava, ouve e navega entre falas. A exportação (pacote .dub, MP4, WAV) SHALL ficar num ícone do editor que abre um popup. A tela de Resultados SHALL oferecer só "Salvar vídeo" (o MP4 final, sem a parte de edição), sem pacote .dub e sem voltar ao editor.

#### Scenario: Estúdio sem edição
- **WHEN** o jogador está no Estúdio
- **THEN** não há timeline de camadas, controles de volume, efeitos de voz nem botões de exportar

#### Scenario: Timeline já montada ao abrir
- **WHEN** o usuário aciona "Editar cena" numa cena com falas gravadas
- **THEN** a timeline já contém o vídeo da cena, as faixas dos personagens e os takes ativos posicionados em suas falas

#### Scenario: Exportar a partir do editor
- **WHEN** o usuário aciona o ícone de exportar no topo do editor
- **THEN** abre um popup com pacote .dub (com a opção de incluir gravações), vídeo MP4 e áudio WAV

### Requirement: RF-EXP-05 Retorno imediato a cada take
Durante a gravação, o sistema SHALL exibir contagem regressiva antes de cada fala, o texto da fala, "Fala N de M" e a porcentagem de falas gravadas. O retorno de cada take SHALL ser só o progresso, em até 1 segundo após o fim do take e sem impedir o avanço. O sistema MUST NOT exibir nota, classificação ou animação de recompensa por fala durante a gravação; a pontuação SHALL aparecer apenas na tela de Resultados.

#### Scenario: Retorno após o take
- **WHEN** o jogador grava a segunda de quatro falas
- **THEN** em até 1 segundo a barra de ações mostra "50% concluído", sem nota de take

#### Scenario: Retorno não bloqueia
- **WHEN** o take acabou de ser salvo e o jogador aciona "Próxima fala"
- **THEN** o sistema avança para a próxima fala imediatamente

#### Scenario: Nota no final
- **WHEN** o jogador aciona "Concluir"
- **THEN** a tela de Resultados mostra a nota da cena e a classificação

## ADDED Requirements

### Requirement: RNF-EXP-07 Animações com movimento reduzido
As animações de interface SHALL durar no máximo 600 ms por transição, MUST NOT impedir cliques ou teclas enquanto acontecem e MUST ser trocadas por transições sem movimento quando o sistema operacional pedir movimento reduzido.

#### Scenario: Movimento reduzido ligado
- **WHEN** o Windows está com as animações desligadas e o jogador troca de tela
- **THEN** a nova tela aparece sem deslocamento nem escala animados

#### Scenario: Clique durante a transição
- **WHEN** o jogador clica num botão enquanto a tela ainda está animando
- **THEN** o clique é atendido sem esperar o fim da animação

### Requirement: RF-EXP-07 Dublar com amigos
"Dublar com amigos" SHALL abrir uma única sala que aceita, ao mesmo tempo, jogadores no mesmo PC (adicionados pelo anfitrião, cada um com seu microfone) e amigos na rede local (entrando pelo código da sala). Os personagens MUST ser escolhidos antes de começar; depois disso cada jogador SHALL dublar só as falas dos seus personagens, todos ao mesmo tempo, e a estreia SHALL começar quando todos concluírem (RF-EXP-08).

#### Scenario: Sala mista
- **WHEN** o anfitrião adiciona "Jogador 2" neste PC e um amigo entra pela rede com o código
- **THEN** a sala lista os três jogadores e cada um pode pegar personagens

#### Scenario: Resultado quando todos terminam
- **WHEN** dois jogadores concluem e o terceiro ainda grava
- **THEN** quem concluiu vê uma espera e a estreia só começa quando o terceiro concluir

### Requirement: RNF-EXP-08 Vídeo fluido no editor e no estúdio
A reprodução do vídeo SHALL acompanhar o relógio do áudio sem saltos visíveis: correções de até 250 ms MUST ser feitas ajustando a velocidade de reprodução (entre 0,96x e 1,04x), e só desvios maiores podem reposicionar o vídeo. O cursor de tempo SHALL ser desenhado a cada quadro de tela a partir do relógio interpolado, sem re-renderizar a tela inteira.

#### Scenario: Pequeno desvio
- **WHEN** o vídeo está 80 ms atrás do áudio durante a reprodução
- **THEN** o vídeo acelera levemente até alcançar o áudio, sem pular quadros

#### Scenario: Cursor sincronizado
- **WHEN** a fala está tocando no Estúdio
- **THEN** o cursor branco da faixa da fala está na mesma posição de tempo que o áudio ouvido, com erro de no máximo um quadro de tela

### Requirement: RF-EXP-08 Estreia antes da nota
Quando todos concluírem (ou o jogador sozinho acionar "Concluir"), o sistema SHALL mostrar a cena dublada em destaque e tocá-la do início para todos ao mesmo tempo, sem o áudio original (A0), com botão para maximizar o vídeo e para rever (rever também toca para todos). O botão "Ver resultado" SHALL ser liberado depois que a cena tocar uma vez; a nota SHALL aparecer quando todos os jogadores clicarem nele. Na tela da nota, o vídeo continua disponível para rever e maximizar.

#### Scenario: Estreia sozinho
- **WHEN** o jogador sozinho aciona "Concluir"
- **THEN** a cena dublada começa a tocar sozinha e a nota ainda não aparece

#### Scenario: Ver resultado com amigos
- **WHEN** a cena terminou de tocar e um de dois jogadores clica em "Ver resultado"
- **THEN** ele vê "Esperando os outros…" e a nota aparece para os dois quando o segundo clicar

### Requirement: RF-EXP-09 Ações da tela da nota
A tela da nota MUST NOT mostrar XP nem nível, e o "Fala por fala" MUST NOT oferecer refazer fala. Sozinho, a nota SHALL oferecer "Dublar de novo" e "Voltar ao início"; no multijogador, "Voltar ao lobby" e "Sair da sala" (RF-LAN-16).

#### Scenario: Nota no multijogador
- **WHEN** a nota aparece numa sala na rede
- **THEN** a tela mostra "Voltar ao lobby" e "Sair da sala", sem "Dublar de novo" e sem XP

### Requirement: RF-EXP-10 Avisos em toast e erros no lugar
Os avisos do app SHALL aparecer como toasts no canto superior direito, com ícone, título e descrição curta, nos tons sucesso (verde), aviso (amarelo), erro (vermelho) e informação (ciano), fechando sozinhos ou pelo X. Erro de um campo de formulário (código da sala, nome) SHALL aparecer embaixo do próprio campo, que fica marcado em vermelho, em vez de num toast. O app MUST NOT mostrar mensagens como cartões vermelhos no meio da tela.

#### Scenario: Ação com erro
- **WHEN** o núcleo recusa uma ação (por exemplo, abrir uma cena que sumiu)
- **THEN** aparece um toast vermelho com o título do problema e a mensagem do núcleo

#### Scenario: Código inválido
- **WHEN** o usuário tenta entrar numa sala com um código curto demais
- **THEN** a mensagem aparece embaixo do campo do código e nenhum toast é mostrado

### Requirement: RF-EXP-11 Tela inicial centralizada
A tela inicial SHALL ficar centralizada e sem cabeçalho: no alto, a marca "DUBSIM" e o título; à direita, o perfil (nome e foto) em cima de "Importar vídeo" e "Criar novo vídeo". "Sua biblioteca" SHALL ter rolagem própria, com a altura do quadro da cena escolhida, barra de rolagem no estilo do tema e três visualizações (grade, lista e compacta, lembradas no PC). Cada cena SHALL mostrar a capa, a duração, o número de personagens e, embaixo, o número de falas.

#### Scenario: Muitas cenas
- **WHEN** a biblioteca tem mais cenas do que cabem no quadro
- **THEN** só a lista rola, e o quadro da cena escolhida continua visível ao lado

#### Scenario: Trocar a visualização
- **WHEN** o usuário escolhe "Lista"
- **THEN** as cenas aparecem uma por linha, com a capa pequena, e a escolha vale na próxima vez que abrir o app

### Requirement: RF-EXP-12 Personalização e idioma
"Perfil e aparência" SHALL ter as abas "Usuário" e "Sistema". As duas editam predefinições de cores (Estúdio, Meia-noite, Neon, Floresta e Areia), as cores uma a uma, uma imagem de fundo (até 10 MB) com opacidade e desfoque, e o idioma (português do Brasil ou inglês dos EUA). "Sistema" vale para todos os perfis do PC; em "Usuário" o perfil pode usar a do sistema ou ter a sua. As cores aparecem como prévia enquanto edita e só ficam ao salvar; o idioma muda ao salvar.

#### Scenario: Tema do sistema
- **WHEN** o usuário escolhe "Neon" na aba Sistema e salva
- **THEN** todas as telas passam a usar as cores Neon nos perfis que seguem o sistema

#### Scenario: Inglês só para um perfil
- **WHEN** o usuário desliga "Usar a aparência do sistema", escolhe "English (US)" e salva
- **THEN** a interface fica em inglês nesse perfil e continua em português nos outros

