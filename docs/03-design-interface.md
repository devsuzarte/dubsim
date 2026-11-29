# 03 — Design da interface

> Experiência híbrida aprovada: estúdio de dublagem + editor simplificado + jogo. Implementação em React + TypeScript dentro do Tauri 2 (ADR-0011). Requisitos em `hybrid-experience`, `timeline-editor`, `local-multiplayer` e `lan-multiplayer`. Os layouts abaixo eram **[Proposta]**. **Telas aprovadas em 29/11/2026** (Início, Editor, Estúdio, Sala, Resultado): <https://claude.ai/artifact/VWU4MwR4hQMuaiiyBM2fm4>. Elas prevalecem sobre os layouts abaixo onde divergirem.

## 0. Identidade e movimento aprovados (29/11/2026)

- Fundo escuro de estúdio (#0B0C10), laranja #FF6A2B para gravar e ações principais, ciano #49D3E6 para ouvir e seleção. Títulos em Space Grotesk, texto em Inter, tempo em JetBrains Mono (fontes empacotadas, sem depender de internet).
- Animações com GSAP e seus plugins (Flip, SplitText, Draggable, Inertia): transições de tela, contagem regressiva, pulso do botão de gravar, ondas e nota animadas. GSAP é gratuito com todos os plugins, inclusive para uso comercial, sob a licença padrão da Webflow. **[Verificado]** Limites de RNF-EXP-07: até 600 ms por transição, nunca bloquear entrada, movimento reduzido respeitado.
- Estúdio: vídeo no centro; à esquerda as faixas e a escolha de qual personagem gravar; embaixo a faixa de gravação sobre a guia; à direita os botões de ação.

## 1. Princípios

1. **O vídeo é o palco.** No Estúdio, o vídeo ocupa a maior área e nada o cobre durante a fala (RF-EXP-06).
2. **Persistente discreto, evento chamativo.** Medidor, progresso e jogador da vez ficam nas bordas. Take excelente, desafio cumprido e nível novo aparecem grandes e por pouco tempo, fora da janela da fala.
3. **Sempre um próximo passo.** Toda tela tem uma ação principal destacada (RF-EXP-02).
4. **Palavras de estúdio.** Cena, fala, take, personagem, estreia (RF-EXP-04).
5. **Editor curto.** Só as ferramentas de RF-EDT-09, sem menus profundos. O que não está na lista não existe na tela.
6. **Jogador sempre identificado.** Cada jogador tem cor e nome fixos na sessão, usados em personagens, faixas, vez e resultados.

## 2. Mapa de telas

```
Início ─► Perfis ─► Hub ─┬─► Seleção de personagens ─► Estúdio ⇄ Editor ─► Resultados/Estreia ─► Hub
                          │        ▲
                          ├─► Multiplayer local (2 jogadores, áudio por jogador) ─┘
                          ├─► LAN: Criar sala / Procurar salas ─► Lobby ─┘
                          ├─► Projetos salvos
                          ├─► Histórico e progressão
                          └─► Configurações (áudio, calibração, vídeo, rede, exportação)
```

## 3. Hub (modo jogo)

```
┌───────────────────────────────────────────────────────────────┐
│ [Perfil: Ana · Nível 4 ▓▓▓▓░░]                 [⚙ Config.]    │
│                                                               │
│  CENAS                                    DESAFIOS DA CENA    │
│  ┌────────┐ ┌────────┐ ┌────────┐         ☐ Nota ≥ 80         │
│  │ Cena A │ │ Cena B │ │ Cena C │         ☐ Sem regravar      │
│  │ ★ 82   │ │ novo   │ │ 🔒 Nv5 │         ☐ Sincronia ≥ 90    │
│  └────────┘ └────────┘ └────────┘                             │
│                                                               │
│  [ Jogar sozinho ]  [ 2 jogadores neste PC ]  [ Rede local ]  │
└───────────────────────────────────────────────────────────────┘
```

## 4. Estúdio (gravação)

```
┌───────────────────────────────────────────────────────────────┐
│ Cena A · Fala 3 de 12 · Personagem: Capitã   ● Vez de: ANA    │
├───────────────────────────────────────────────────────────────┤
│                                                               │
│                         [  VÍDEO  ]                           │
│                                                               │
├───────────────────────────────────────────────────────────────┤
│  "Não temos tempo. Liguem os motores!"          3 · 2 · 1     │
│  ▓▓▓▓▓▓▓▓░░░░░░░░ janela da fala   Próxima: "Sim, senhora."   │
├───────────────────────────────────────────────────────────────┤
│ 🎙 ▮▮▮▮▮▯▯▯  Take 2   [◀ Anterior] [● GRAVAR] [Próxima ▶]     │
│ [🔊 Ouvir original]  [Abrir editor]       Falas: ●●●○○○○○○○○○ │
└───────────────────────────────────────────────────────────────┘
```

- Opção "Ouvir com efeitos" ao lado do medidor, desligada por padrão, com a latência adicional exibida (RF-FX-05).
- Após o take, um selo aparece por até 2 s no canto superior direito: nota parcial e "adiantado / no tempo / atrasado" (RF-EXP-05).
- Barra de falas: cada bolinha é uma fala; cheia = tem take ativo; cor = jogador dono.

## 5. Editor simplificado

```
┌───────────────────────────────────────────────────────────────┐
│ [▶ Espaço] 01:32 / 03:05   [↶ Desfazer] [↷ Refazer]  [Concluir]│
├───────────────────────────────────────────────────────────────┤
│ Vídeo    ▕▔▔▔▔▔▔▔▔▔▔▔▔▔▔▔▔▔▔▔▔▔▔▔▔▔▔▔▔▔▔▔▔▔▔▔▔▔▔▔▔▔▔▔▔▔▔▏   │
│ M&E      ▕~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~▏ 🔊 │
│ Guia     ▕(silenciada)                                     ▏ 🔇 │
│ Capitã ● ▕  [take2]      [take1]          [take3]          ▏ S M│
│ Piloto ● ▕       [take1]       [take1]                     ▏ S M│
├───────────────────────────────────────────────────────────────┤
│ Take selecionado: Capitã · Fala 3 · Take 2                    │
│ [Trocar take ▾] Volume ──●── [Aparar] ←/→ 10 ms [Regravar fala]│
└───────────────────────────────────────────────────────────────┘
```

Ferramentas visíveis são só as de RF-EDT-01 a 08 e o botão **Efeitos de voz**. Não há menu de efeitos de vídeo, "Cor" ou "Adicionar faixa" (RF-EDT-09).

### 5.1 Painel de efeitos de voz (RF-FX-01 a 05)

```
┌──────────────── Efeitos de voz · Vilão (faixa) ───────────────┐
│ Predefinição: [ Robô do vilão ▾ ]   [Salvar como…]            │
│  ① Autotune   [on]  Tom: Dó maior   Correção ●───  Mistura ──●│
│  ② Compressor [on]  Intensidade ──●─   Ganho ─●──              │
│  ③ Reverb     [off] Sala: Caverna   Tamanho ───●   Mistura ●──│
│  [+ Adicionar efeito]   ⇅ arraste para reordenar               │
│  ▸ Avançado (parâmetros completos de cada efeito)              │
│  Aplicar a: (•) este take  ( ) faixa  ( ) todas as falas       │
└───────────────────────────────────────────────────────────────┘
```

- Predefinições com nomes de jogo ("Rádio antigo", "Robô", "Caverna", "Voz de trailer") vêm primeiro; até três controles por efeito (RF-FX-04).
- Plugins de terceiros ficam para depois do MVP; quando entrarem, aparecerão só em **Avançado** (B1 de `08-backlog-pos-mvp.md`).

### 5.2 Revisão final antes de exportar (RF-FX-09)

```
┌───────────────────── Revisão final ───────────────────────────┐
│ [▶ Assistir]   Comparar: [ Com efeitos | Sem efeitos ]        │
│ [Voltar ao editor]                        [Exportar vídeo ▶]  │
└───────────────────────────────────────────────────────────────┘
```

## 6. Resultados e estreia

```
┌───────────────────────────────────────────────────────────────┐
│                    ★★★  OURO  ·  86                           │
│  Sincronia 91   Cobertura 88   Qualidade 76                   │
│  Dica: na fala 7 você entrou 0,4 s atrasada.                  │
│  Desafios: ☑ Nota ≥ 80   ☐ Sem regravar   ☑ Sincronia ≥ 90    │
│  +120 XP  ·  Nível 5! Cena C liberada                         │
│  [▶ Assistir à estreia]  [Exportar vídeo]  [Voltar ao Hub]    │
└───────────────────────────────────────────────────────────────┘
```

No multiplayer, a tela mostra uma coluna por jogador com a nota individual e, no topo, a nota da equipe (RF-SCO-09).

## 7. Multiplayer no mesmo computador

- **Configuração da dupla**: duas colunas lado a lado, uma por jogador, cada uma com perfil ou convidado, microfone, saída, botão "Testar" e calibração (RF-LOC-01 a 03).
- **Seleção de personagens**: cartões de personagem; cada jogador escolhe com sua cor (RF-LOC-02).
- **Vez do jogador**: faixa grande com nome e cor por 1,5 s antes da contagem; depois fica só o selo "Vez de: X" no topo (RF-LOC-04).
- **Modo de controle** (RF-LOC-05):
  - Compartilhado: um conjunto de teclas, com o selo de vez indicando quem age.
  - Dividido: Jogador 1 com `Espaço` para gravar e `A/D` para navegar; Jogador 2 com `Enter` e setas, ou um controle de jogo por jogador. **[Proposta de mapeamento]**
  - Comando fora da vez: o selo do jogador da vez pisca e nada é gravado.

## 8. LAN

- **Criar sala**: nome, cena, limite de participantes (2 a 4) e porta (avançado) (RF-LAN-01).
- **Procurar salas**: lista atualizada automaticamente e campo "Entrar por endereço" (RF-LAN-02).
- **Lobby**: participantes com cor e status (conectado, cena ok, pronto); personagens com dono; no host, botões "Remover" e "Iniciar gravação" (só habilitado com todos os personagens atribuídos; RF-SES-05).
- **Durante a gravação**: cada um no seu Estúdio. Painel lateral recolhível com o progresso de todos ("Ana 7/12 · enviando…") (RF-LAN-04, RF-LAN-06).
- **Avisos**: queda de participante, queda do host, firewall bloqueando, versão de cena diferente. Todos com causa e ação (RF-LAN-03, 08, 09, RF-WIN-08).

## 9. Acessibilidade e legibilidade [Proposta]

- Contraste mínimo 4,5:1 para texto; o texto da fala fica em fonte grande, ajustável.
- Toda ação principal tem atalho de teclado; cor nunca é o único indicador (cor + nome do jogador).
- Opção de reduzir animações de evento.
- Layout validado de 1280x720 a 4K e escala de 100% a 200% (RNF-WIN-09).
