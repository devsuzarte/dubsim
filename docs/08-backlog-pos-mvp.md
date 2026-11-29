# 08 — Backlog pós-MVP

Itens decididos para depois do MVP. Não fazem parte das especificações base: cada um entra no OpenSpec por uma change própria quando for priorizado. A arquitetura do MVP já deixa espaço para eles, como descrito em cada item.

## B1. Plugins de terceiros (VST3 e CLAP) — decidido em 28/11/2026

**Decisão [Aprovado]:** fica para depois do MVP. No MVP só existem efeitos nativos (autotune, reverb, compressor), em `voice-effects`.

**Como o MVP prepara o terreno [Proposta]:** a cadeia de efeitos trata cada efeito como "tipo + parâmetros + estado". Um tipo futuro "plugin externo" entra sem mudar o formato do projeto nem a pontuação (que já lê o take sem efeitos). O motor de efeitos já roda separado da interface.

**Requisitos rascunhados** (IDs reservados; entram como ADDED em `voice-effects` na change `add-third-party-plugins`):

| ID reservado | Requisito | Resumo |
|---|---|---|
| RF-FX-06 | Plugins de terceiros VST3 e CLAP | Procurar plugins de efeito nas pastas padrão do Windows e em pastas do usuário, listar com nome e fabricante, adicionar à cadeia e abrir a janela do plugin |
| RNF-FX-07 | Isolamento de plugins | Plugins rodam fora do processo principal; falha de plugin não fecha o app, não perde takes, desativa o plugin e avisa |
| RF-FX-08 | Projeto com plugin ausente | Projeto guarda id, versão e estado do plugin; sem o plugin, avisa, preserva o estado e toca sem ele |
| (ajuste) RF-FX-09 | Revisão final | Avisar plugin ausente ou desativado antes de exportar |
| (ajuste) RF-FX-13 | Multiplayer | Sinalizar plugins que o host não tiver |

**Fatos já levantados [Verificado]** (fontes em `07-comparativo-tecnologias.md`): VST 3 sob licença MIT desde a 3.8 e CLAP sob MIT; em Rust existem `clack-host` (CLAP, baixo nível) e crates de VST3 com proteção contra falhas, ainda jovens.

**Critério de entrada:** C13 do ADR-0006 (host fora do processo, 3 plugins gratuitos, plugin de teste que trava não fecha o app).

## B2. Serviços online e comunidade (Fase 7)

Contas, compartilhamento e publicação online, comunidade. Sem requisitos ainda. **[Aprovado como fase pós-MVP]**

## B3. Builds para Linux e macOS

Arquitetura preparada desde o MVP (RNF-WIN-12). Atenção às diferenças entre WebView2, WKWebView e WebKitGTK (ver `07-comparativo-tecnologias.md`). **[Aprovado como pós-MVP]**

## B4. Outros itens fora do MVP [Proposta]

- Gravação simultânea de dois microfones no mesmo computador.
- Migração de host quando o host cai na LAN.
- Multiplayer pela internet sem VPN ou rede virtual.
- Reconhecimento de fala ou avaliação de interpretação na pontuação.
- Votação entre jogadores no multiplayer.
- Transferência da cena do host para os participantes na LAN.
