# V8 — Hardware mínimo

## Objetivo

Repetir as validações sensíveis a desempenho numa **máquina modesta** e transformar o resultado nos requisitos mínimos publicados (RNF-WIN-03). Tarefa 6.8. Não há código novo: este roteiro reaproveita V1, V2 e a V5 (efeitos, Frente E, em `spikes\v5-effects`).

## Critério (RNF-WIN-03; C2, C3, C12 do ADR-0006)

A configuração registrada vira o mínimo publicado somente se, nela:

- V1 aprova (seek ≤ 1 quadro; dessincronia e deriva ≤ 1 quadro; ≤ 1% de quadros descartados; sem falhas de buffer) **com a gravação simulada ligada** (RNF-WIN-13);
- V2 aprova (todo resíduo ≤ 20 ms após calibração) em pelo menos 1 par;
- V5 aprova (4 faixas × 3 efeitos sem falha de buffer; C12), pelo critério do README da V5.

Ao final, nenhum campo da tabela pode ficar "a definir" (verificação da tarefa 6.8).

## Escolha da máquina

Use o computador mais fraco disponível que ainda rode Windows 10 22H2 ou 11 x64 (por exemplo notebook antigo com 4 threads, 8 GB de RAM e vídeo integrado). Se ela reprovar, repita numa um pouco melhor: o mínimo publicado é a **mais fraca que aprovou**.

## Preparação (igual em todas as máquinas)

1. Notebook ligado na tomada, plano de energia "Equilibrado", Windows Update sem instalar nada no momento.
2. Feche navegadores e programas em segundo plano.
3. Copie o repositório (ou só `spikes\`) e a cena de teste já gerada (`spikes\assets\out\cena-teste`).
4. Se a máquina não tiver Rust/Node, compile V1 e V2 no seu PC e copie: `spikes\v1-video-sync\src-tauri\target\release\v1-video-sync.exe` e `spikes\v2-latency\target\release\v2-latency.exe` (a V5 também: `spikes\v5-effects\target\release\carga.exe`). A V1 grava os resultados em `spikes\v1-video-sync\out` no caminho em que foi compilada; se esse caminho não puder ser criado na outra máquina, grava em `out\` ao lado do `.exe` (o caminho usado aparece na tela). A pasta da cena pode ser digitada na tela da V1. O `v2-latency.exe` grava em `out\` na pasta de onde for executado.

## Passos

1. Colete a configuração (PowerShell) e cole na tabela:
   ```powershell
   Get-CimInstance Win32_Processor | Select-Object Name, NumberOfCores, NumberOfLogicalProcessors, MaxClockSpeed
   [math]::Round((Get-CimInstance Win32_ComputerSystem).TotalPhysicalMemory / 1GB, 1)
   Get-CimInstance Win32_VideoController | Select-Object Name, DriverVersion, CurrentRefreshRate, CurrentHorizontalResolution, CurrentVerticalResolution
   Get-PhysicalDisk | Select-Object FriendlyName, MediaType, BusType
   Get-ComputerInfo -Property OsName, OsVersion, OsBuildNumber
   Get-AppxPackage Microsoft.WebView2Runtime -ErrorAction SilentlyContinue; (Get-Item "C:\Program Files (x86)\Microsoft\EdgeWebView\Application").GetDirectories().Name
   ```
   A versão do WebView2 também aparece no resumo da V1 (agente `Edg/...`).
2. **V1**: siga os passos 6 a 10 do `spikes\v1-video-sync\README.md` (50 seeks; reprodução de 3 min sem e com gravação simulada). Durante a reprodução com gravação, abra o Gerenciador de Tarefas e anote a memória somada de `v1-video-sync.exe` + processos `msedgewebview2.exe` e o pico de CPU.
3. **V2**: siga o `spikes\v2-latency\README.md` com 1 par (o fone/headset que o jogador usaria nessa máquina).
4. **V5**: em `spikes\v5-effects`, rode `cargo run --release --bin carga` (seção "Como rodar no Windows" do README de lá) e guarde `out\v5-carga.txt`.
5. Preencha a tabela abaixo e cole na conversa junto com os resumos (`v1-resumo.txt`, `v2-resumo.txt`, `v5-carga.txt`).

## Tabela para preencher

| Item | Máquina modesta | (opcional) 2ª máquina | Seu PC de desenvolvimento |
|---|---|---|---|
| CPU (modelo, núcleos/threads, GHz) | | | |
| RAM (GB) | | | |
| GPU (modelo, driver) | | | |
| Tela (resolução, Hz) | | | |
| Disco (SSD/HDD, barramento) | | | |
| Windows (edição, versão, build) | | | |
| WebView2 (versão) | | | |
| Áudio (saída e entrada usadas) | | | |
| V1 — seeks ≤ 1 quadro (x/50) | | | |
| V1 — dessincronia p99 / máx (ms) | | | |
| V1 — deriva (ms) | | | |
| V1 — quadros descartados (%) com gravação | | | |
| V1 — falhas de buffer de áudio | | | |
| V1 — memória (MB) e CPU pico (%) | | | |
| V2 — resíduo máx após calibração (ms) | | | |
| V5 — falhas de buffer (4×3) | | | |
| Resultado geral | | | |

## Como vira requisito publicado (RNF-WIN-03)

1. **Mínimo** = configuração da máquina mais fraca que aprovou tudo acima: CPU (modelo de referência e número de threads), RAM, GPU (vídeo integrado com decodificação H.264 por hardware ou equivalente — a decodificação por hardware no WebView2 **[A verificar]** pela própria medição), espaço em disco (tamanho do instalador medido na V6 + cenas + margem), Windows 10 22H2 ou 11 x64, e "fone de ouvido e microfone; dispositivos USB ou integrados" para o áudio.
2. **Recomendado** = configuração do PC de desenvolvimento, se ela também aprovou com folga.
3. Os valores vão para `docs/02-arquitetura.md` e para o ADR-0006 (C10 com memória) — essa edição é da frente de Integração (tarefa 6.9/8.1), a partir do que você colar.
4. A cada versão candidata, RNF-WIN-03 exige o ciclo completo de uma cena nessa mesma configuração mínima; guarde a máquina (ou uma VM com recursos equivalentes **[Avaliação]**: VM não testa GPU nem áudio reais, então prefira hardware físico).

## O que colar de volta na conversa

A tabela preenchida, os resumos `v1-resumo.txt`, `v2-resumo.txt` e `v5-carga.txt` da máquina modesta e a sua avaliação subjetiva: o vídeo pareceu fluido? houve estalos no áudio?
