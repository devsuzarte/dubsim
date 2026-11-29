# ADR-0001 — Experiência híbrida: estúdio, editor simplificado e jogo

- Status: Aceito
- Data: 28/11/2026
- Origem: decisão de produto aprovada

## Contexto
O produto pode ser posicionado como editor de vídeo com gravação de voz, como jogo de dublagem ou como combinação dos dois. A escolha define telas, vocabulário, escopo do editor e camada de pontuação.

## Decisão
O aplicativo combina interface de estúdio de dublagem, editor de vídeo simplificado, experiência de jogo, gamificação, desafios e pontuação, progressão e histórico. O editor é funcional, com controle real sobre as gravações, mas sem a complexidade de Premiere ou DaVinci Resolve. O usuário deve sentir que participa de uma dublagem, não que opera um editor.

## Consequências
- Capacidades `hybrid-experience`, `timeline-editor` e `scoring-progression`.
- O editor é opcional para concluir uma cena (RF-EXP-02) e tem conjunto fechado de ferramentas (RF-EDT-09).
- Vocabulário de dublagem nas telas principais (RF-EXP-04).
- Toda ferramenta nova no editor exige mudança de especificação.

## Alternativas consideradas
- Editor completo com gravação: descartado, contraria "sem complexidade profissional".
- Jogo sem editor: descartado, contraria "controle real sobre as gravações".
