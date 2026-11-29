# ADR-0010 — Efeitos de voz nativos não destrutivos (plugins de terceiros depois do MVP)

- Status: Aceito (28/11/2026, no "pode começar" da implementação)
- Data: 28/11/2026
- Origem: pedido do responsável do produto em 28/11/2026 ("plugins de autotune, reverb e compressor nativos ou adicionados pelo usuário, na hora da criação do clipe e antes da publicação"); às 21:02 do mesmo dia, plugins de terceiros foram adiados para depois do MVP **[Aprovado]**. A forma de implementar é proposta técnica

## Contexto
O produto passa a oferecer efeitos na voz dos jogadores. Isso toca gravação, editor, pontuação, exportação, multiplayer e a escolha da tecnologia. O editor continua sem a complexidade de softwares profissionais (ADR-0001).

## Decisão proposta
1. **Efeitos como configuração.** Cada take e cada faixa guardam uma lista ordenada de efeitos com parâmetros. O arquivo gravado nunca é alterado (RF-FX-03).
2. **Um só motor de efeitos** para retorno no fone, pré-visualização e exportação, para que o exportado soe igual ao ouvido (RNF-FX-11).
3. **Efeitos nativos**: autotune, reverb e compressor obrigatórios (RF-FX-02), com predefinições e até três controles principais (RF-FX-04). EQ e gate de ruído são candidatos a efeitos nativos extras. **[Proposta]**
4. **Plugins de terceiros: depois do MVP** (B1 de `docs/08-backlog-pos-mvp.md`). Quando entrarem: VST3 e CLAP, os dois sob licença MIT **[Verificado]**, num processo separado de hospedagem. A cadeia de efeitos do MVP já trata cada efeito como tipo + parâmetros + estado, para que o tipo "plugin externo" entre sem mudar o formato do projeto.
8. **Efeitos nativos em Rust**, implementados no próprio motor de áudio (ADR-0011), sem bibliotecas de licença copyleft.
5. **Pontuação sobre o take sem efeitos** (RF-FX-12).
6. **Multiplayer**: efeitos viajam como configuração junto do take; o host aplica no projeto consolidado (RF-FX-13).
7. **Gravação sempre sem efeitos**; o retorno com efeitos no fone é opcional (RF-FX-05).

## Consequências
- Capacidade `voice-effects` com 10 requisitos no MVP (RF-FX-06, RNF-FX-07 e RF-FX-08 reservados para o pós-MVP) e ajuste de RF-EDT-09 (efeitos de voz permitidos, efeitos de vídeo continuam fora).
- Critérios eliminatórios C12 e C14 no ADR-0006; C13 (plugins) fica para o pós-MVP.
- Dependências do MVP: algoritmo de autotune (detecção de afinação e correção), reverb e compressor em Rust. Dependências pós-MVP: host de plugins fora do processo e janela gráfica do plugin no Windows.
- Opções conhecidas para o usuário: existem autotunes gratuitos em formato de plugin, como o Graillon 3 Free Edition (proprietário, gratuito) e o x42-autotune (código aberto). **[Verificado]** Não serão distribuídos com o produto; com o suporte a plugins (pós-MVP), o usuário poderá instalá-los.

## Notas da Fase 0 (29/11/2026)
Protótipo em `spikes/v5-effects` (YIN + TD-PSOLA, compressor no domínio logarítmico, reverb Schroeder/Freeverb). Resultados no ambiente Linux do assistente, só como referência: render em blocos idêntico ao offline; autotune corrige ±30 e ±50 cents para menos de ±5 cents em tons sintéticos; latência do autotune de 1.723 amostras (35,9 ms a 48 kHz), que entra no aviso do retorno com efeitos (RF-FX-05). **[Verificado]** no Linux. Medição oficial e avaliação com 10 gravações reais no Windows: **[A verificar]**.

## Alternativas consideradas
- Gravar o take já processado: impediria desfazer e mudaria a nota.
- Plugins no processo principal: um plugin com defeito fecharia o aplicativo e poderia perder takes.
- Plugins de terceiros já no MVP: adiado por decisão de 28/11/2026, para reduzir risco e prazo.

## Fontes
- Steinberg — VST 3 License: https://steinbergmedia.github.io/vst3_dev_portal/pages/VST+3+Licensing/VST3+License
- CLAP — An Open License: https://cleveraudio.org/1-feature-overview/_open_licnese/
- Bedroom Producers Blog — Free Autotune VST Plugins: https://bedroomproducersblog.com/2011/07/25/bpb-freeware-studio-best-free-pitch-correction-auto-tune-vstau-plugins/
- AlternativeTo — x42-Autotune: https://alternativeto.net/software/x42-autotune/about
