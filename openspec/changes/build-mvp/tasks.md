## 1. Contratos e documentação (Integração)

- [x] 1.1 Escrever `docs/dev/contratos-mvp.md`, os tipos `model.rs` e `edit.rs` de `dubsim-project`, os espelhos `tipos/projeto.ts` e `tipos/estudio.ts` e a interface `Nucleo`; verificar com `cargo build` e `openspec validate --all --strict`
- [x] 1.2 Promover a V5 a `crates/dubsim-effects`; verificar com os 15 testes passando no workspace
- [x] 1.3 Atualizar `docs/01-requisitos.md` (RF-DUB-11, RF-EDT-10 a 14, RNF-EXP-07), `docs/03-design-interface.md` (telas aprovadas e animações) e `docs/04-mvp-e-roadmap.md` (change única); verificar com a matriz sem IDs faltando

## 2. Projeto e editor (Frente P)

- [x] 2.1 `Editor` com todas as edições de `Edit`, desfazer e refazer de pelo menos 100 passos; verificar com testes por requisito (RF-EDT-04, 05, 07, 11, 12, 13, 14)
- [x] 2.2 `Project::from_import`, `to_script`, `validate` (RF-DUB-02, RF-DUB-11) e `mix_plan` com as regras de contratos-mvp §3.1; verificar com testes de cada `MixPurpose`
- [x] 2.3 `save`, `load`, `save_autosave`, `recover` com troca atômica e recusa de versão futura (RF-PRJ-01 a 05); verificar com testes em pasta temporária

## 3. Áudio e mídia (Frente A)

- [x] 3.1 `wav`, `render`, `peaks` e `FolderLoader` com transição de 5 ms nas bordas e efeitos por canal; verificar que a renderização em partes é igual à inteira e que camada muda não soa
- [x] 3.2 `AudioEngine` com cpal: relógio pelas amostras tocadas, reprodução, gravação durável por participante, medidor, latência e lista de dispositivos a cada 1 s; verificar compilação Linux, testes da parte sem hardware e (Windows) roteiro manual
- [x] 3.3 `dubsim-media`: localizar FFmpeg, `probe`, `extract_audio`, `export_mp4` com cancelamento; verificar com testes de ponta a ponta usando o FFmpeg do sistema

## 4. Pontuação, perfis e rede (Frente S)

- [x] 4.1 `score_take` determinística (sincronia, cobertura, técnica, dica), `scene_score` e `Rules::v1`; verificar com sinais sintéticos (RF-SCO-01 a 04)
- [x] 4.2 `ProfileStore`, XP, níveis, medalhas, histórico e desafios (RF-SCO-05 a 09); verificar com testes
- [x] 4.3 `LanTransport` TCP e descoberta UDP; verificar com `run_all` e com a suíte `dubsim-contract-tests` usando o transporte LAN em loopback (RF-LAN-*)

## 5. Interface (Frente U)

- [x] 5.1 GSAP, diálogos do Tauri, `nucleoSimulado` e navegação entre as 5 telas; verificar com Vitest
- [x] 5.2 Telas Início, Editor, Estúdio, Sala e Resultado conforme o design aprovado, com movimento reduzido (RNF-EXP-07); verificar com Vitest, `tsc` e `vite build`

## 6. Integração e entrega

- [x] 6.1 Comandos e eventos de contratos-mvp §4 em `src-tauri`, com protocolo de assets para o vídeo; verificar com testes do estado do app e `cargo clippy`
- [x] 6.2 Workspace inteiro com fmt, clippy e testes limpos no Linux; verificar com os comandos do CLAUDE.md
- [ ] 6.3 (Windows) `scripts\verificar.ps1` e roteiro de aceitação: importar MP4, separar camadas, marcar falas, gravar sozinho e em dupla, ver nota, exportar MP4; verificar com o MP4 tocando no app de mídia do Windows
- [ ] 6.4 (Windows, 2 PCs) sessão LAN com envio de takes ao host; verificar com os takes íntegros e o resultado nos dois PCs

## 7. Pacote de cena .dub e biblioteca local (pedido de 30/11/2026)

- [x] 7.1 Módulo `pacote` em `dubsim-project` (ZIP com `dub.json`, `projeto.json` e mídia; sem gravações por padrão; recusa versão futura e caminhos perigosos); verificar com `tests/pacote.rs` (RF-PRJ-09, RF-PRJ-10)
- [x] 7.2 Comandos `biblioteca_listar`, `pacote_importar`, `pacote_exportar`, associação de arquivo `.dub` e a sala LAN enviando a cena como `.dub`; verificar com o teste de ponta a ponta e o teste LAN do `src-tauri`
- [x] 7.3 Interface: "Abrir pacote .dub", "Sua biblioteca", "Exportar pacote .dub" no Editor e no Resultado; verificar com Vitest

## 8. Revisão de uso de 30/11/2026

- [x] 8.1 Versões do Tauri alinhadas (`tauri` 2.12.x no Rust, `@tauri-apps/api` ~2.12.5 e `@tauri-apps/cli` ~2.12.6 no npm); verificar com `npm run tauri dev` sem o erro de versões
- [x] 8.2 Início só com biblioteca, "Dublar sozinho", "Dublar com amigos" e "Editar cena"; sem card de desafio; verificar com Vitest (RF-EXP-01, RF-EXP-02)
- [x] 8.3 Editor com vídeo em destaque, ferramentas em ícones (lucide-react), zoom Alt/Ctrl/Shift, divisória das faixas e popups; verificar com Vitest e screenshots (RF-EDT-15, RF-EDT-16)
- [x] 8.4 Estúdio só de gravação: faixa da fala com onda, ações acima da faixa, progresso em %, voz original ligada por padrão (`MixPurpose::RecordingWithGuide`); verificar com `tests/mixagem.rs` e Vitest (RF-DUB-04, RF-EXP-05)
- [x] 8.5 Relógio interpolado e correção suave do vídeo; verificar a olho no Windows (RNF-EXP-08)
- [x] 8.6 "Dublar com amigos" numa sala só (mesmo PC + rede); verificar com Vitest e o teste LAN do `src-tauri` (RF-EXP-07)
- [ ] 8.7 (Windows) conferir fluidez do vídeo e a voz guia com fones; verificar com `npm run tauri dev`

## 9. Estreia, aparo e rodadas (pedido de 30/11/2026, tarde)

- [x] 9.1 Arrastar a borda do clipe recupera o áudio cortado, limitado à origem e ao vizinho; verificar com `rf_edt_17_borda_recupera_audio_cortado` (RF-EDT-17)
- [x] 9.2 `play_premiere` e `ready_for_results` no núcleo de sessão; verificar com `tests/estados.rs` (RF-SES-13)
- [x] 9.3 Pacote final com as gravações enviado aos participantes da rede antes da estreia; verificar com o teste LAN do `src-tauri` (RF-SES-13)
- [x] 9.4 Tela de estreia (tocar para todos, maximizar, rever, "Ver resultado") e nota só com "Salvar vídeo" e "Dublar de novo"; verificar com Vitest (RF-EXP-08, RF-EXP-03)
- [x] 9.5 Nova rodada descarta os takes anteriores; verificar com `rf_dub_12_nova_rodada_descarta_os_takes` e o teste de ponta a ponta (RF-DUB-12)
- [ ] 9.6 (Windows, 2 PCs) estreia tocando junto nos dois PCs; verificar a olho

## 10. Rede, falas como camadas e biblioteca (pedido de 30/11/2026, noite)

- [x] 10.1 Host responde ao "entrar" antes de mandar o pacote da cena; descoberta por pergunta/resposta em todas as interfaces; endereços reais primeiro; verificar com `tests/contrato_lan.rs` e o teste LAN do `src-tauri` (RF-LAN-02)
- [x] 10.2 "Liberar no Firewall" (Windows, com UAC) na sala do host (RF-LAN-13)
- [ ] 10.3 (Windows, 2 PCs) entrar pelo código com a rede como "Pública" antes e depois de liberar; verificar a olho
- [x] 10.4 Fala = clipe na camada F do personagem, ferramenta Marcar fala (F); verificar com `rf_edt_18_*` (RF-EDT-18, RF-EDT-14)
- [x] 10.5 Faixa de áudio extra (instrumental); verificar com `rf_edt_19_*` (RF-EDT-19)
- [x] 10.6 Personagens: renomear e excluir; editor sem takes; verificar com Vitest (RF-EDT-20, RF-EDT-01)
- [x] 10.7 Biblioteca: botão direito (editar, renomear, remover); "Importar vídeo" e "Criar novo vídeo"; "Hospedar sala" e "Entrar em sala"; verificar com Vitest (RF-PRJ-12, RF-PRJ-13)

## 11. Rodada de 01/12/2026: falas como marcações, cena sob demanda e perfil

- [x] 11.1 Ordem V1 → A0 → F → A1+; F só marcações; guia = só A0; final sem A0; verificar com `tests/mixagem.rs` (RF-EDT-01, RF-EDT-12, RF-DUB-04)
- [x] 11.2 Ferramentas por clique (tesoura divide clipe ou fala, lixeira exclui), sem popup no clique, popups acima dos clipes; verificar com `tesoura_divide_a_fala_em_duas` e Vitest (RF-EDT-16)
- [x] 11.3 Fala por dois cliques, pontos arrastáveis, Enter confirma com qualquer personagem; verificar com Vitest (RF-EDT-14, RF-EDT-18)
- [x] 11.4 Importar áudio registra a fonte no carregador (erro "audio-2 não está no projeto"); mídia com "Nova camada" e "Excluir mídia"; nome do projeto editável; verificar com `midia_nova_camada_e_excluir_fonte` e Vitest (RF-EDT-19, RF-EDT-21, RF-EDT-22)
- [x] 11.5 Cena sob demanda na sala com status por pessoa e código+versão por cena; verificar com `tests/estados.rs`, o teste LAN do `src-tauri` e Vitest (RF-LAN-14, RF-SES-14)
- [x] 11.6 Indicar cena e trocar de cena sem fechar a sala; "Voltar ao lobby" e "Sair da sala"; verificar com `tests/estados.rs` e Vitest (RF-LAN-15, RF-LAN-16, RF-EXP-09)
- [x] 11.7 Perfil com nome genérico, nome e foto/GIF (até 4 MB) editáveis, sem nível/XP; verificar com `perfil_nome_generico_renomear_e_foto` e Vitest (RF-SCO-06)
- [ ] 11.8 (Windows, 2 PCs) baixar a cena, trocar de cena e voltar ao lobby na rede; verificar a olho

## 12. Rodada de 01/12/2026 (tarde): toasts, espectador, biblioteca, perfil e aparência

- [x] 12.1 Toasts (sonner) no canto superior direito com ícone, título e descrição; erros de campo embaixo do campo; verificar com Vitest (RF-EXP-10)
- [x] 12.2 Espectador (`watch`, `spectators`, `spectator_only`) no núcleo e na rede, com a cena dublada na estreia; verificar com `rf_ses_15_*` e o teste LAN do `src-tauri` (RF-SES-15, RF-LAN-17)
- [x] 12.3 Início centralizado sem cabeçalho, marca DUBSIM, perfil acima dos botões, biblioteca com rolagem e três visualizações; verificar com Vitest (RF-EXP-11)
- [x] 12.4 Capa da cena (escolhida ou primeiro quadro do vídeo); verificar com `capa_da_cena_escolhida_ou_primeiro_quadro` (RF-PRJ-14)
- [x] 12.5 Foto do perfil até 10 MB com recorte, zoom e giro (GIF animado via FFmpeg); verificar com `perfil_nome_generico_renomear_e_foto` e Vitest (RF-SCO-10)
- [x] 12.6 Perfil e aparência (Usuário/Sistema): predefinições, cores, imagem de fundo com opacidade e desfoque, idioma pt-BR/en-US; verificar com Vitest (RF-EXP-12)
- [ ] 12.7 (Windows, 2 PCs) espectador numa sala real e foto GIF recortada; verificar a olho

## 13. Rodada de 01/12/2026 (noite): gravação com a cena original, lobby e sala

- [x] 13.1 Gravar e regravar tocam só a cena original (nenhum take); "Ouvir minha voz" toca só o take; verificar com `tests/mixagem.rs` (RF-DUB-04, RF-DUB-13)
- [x] 13.2 Trecho original toca sozinho ao chegar numa fala; verificar com Vitest (RF-DUB-04)
- [x] 13.3 `set_role` no lobby (dublar/assistir), `new_round` solta os personagens; verificar com `rf_ses_16_*` e Vitest (RF-SES-16, RF-SES-14)
- [x] 13.4 "Entrar em sala" em popup no início; sala sem cabeçalho, com capa da cena; capa vai no pacote; verificar com Vitest e `rf_prj_14_a_capa_escolhida_vai_no_pacote` (RF-LAN-17, RF-PRJ-14)
- [x] 13.5 Corrigir o interruptor "Usar a aparência do sistema" (classe em conflito com a do editor)

## 14. Rodada de 13/12/2026: falas, efeitos, escuta, janela e pasta das cenas

- [x] 14.1 Altura de cada faixa ajustável (borda de baixo do nome, duplo clique volta ao padrão); verificar com Vitest (RF-EDT-23)
- [x] 14.2 Editar personagem (inclusive novo) e texto da fala depois de criada; verificar com Vitest (RF-EDT-23)
- [x] 14.3 Efeitos (E) numa fala abre só os efeitos daquela fala; falas curtas clicáveis; verificar com Vitest (RF-EDT-24)
- [x] 14.4 Estúdio: escolher Original ou Instrumental no "Ouvir trecho" e na gravação; verificar com `rf_dub_14_*` e Vitest (RF-DUB-14)
- [x] 14.5 Botão Fechar (X) na barra da janela; sem o botão "Sair" ao lado do perfil; verificar com Vitest
- [x] 14.6 Pasta das cenas configurável (outra pasta ou disco); verificar com `rf_prj_15_*` e Vitest (RF-PRJ-15)
- [ ] 14.7 (Windows) conferir a olho: fechar pelo X, gravar em outro disco, ouvir o instrumental
