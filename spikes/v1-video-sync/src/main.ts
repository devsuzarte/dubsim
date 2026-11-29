// Interface da V1: toca o vídeo mudo escravizado ao relógio de áudio do Rust e mede.
import { convertFileSrc, invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import * as S from "./sincronia";

interface Relogio extends S.LeituraRelogio {
  latencia_saida_ms: number;
  falhas_buffer: number;
  erros_fluxo: string[];
  gravacao_perdidos: number | null;
}

interface InfoCena {
  pasta: string;
  video: string;
  scene_json: { duration_ms: number; video?: { fps?: number } };
  duracao_audio_ms: number;
  taxa_me: number;
  saida_nome: string;
  saida_taxa: number;
  saida_canais: number;
  saida_formato: string;
  pasta_resultados: string;
}

interface Amostra {
  t_teste_ms: number;
  audio_ms: number;
  media_ms: number;
  dessinc_ms: number;
  taxa: number;
  presented: number;
  correcao: string;
}

const $ = <T extends HTMLElement>(id: string) => document.getElementById(id) as T;
const video = $<HTMLVideoElement>("video");
const saida = $<HTMLPreElement>("saida");
const temRVFC = "requestVideoFrameCallback" in HTMLVideoElement.prototype;

let info: InfoCena | null = null;
let fps = 30;
let Q = 1000 / 30;
let leitura: Relogio | null = null;
let desloc = 0;
let idaVolta = 0;
let controlar = false;
let emSeek = false;
let seeksCorrecao = 0;
let mudancasTaxa = 0;
let atrasoSeekMs = 50;
let registro: Amostra[] | null = null;
let inicioRegistro = 0;
let ultimaDif = NaN;

function log(t: string) {
  saida.textContent = t;
}

function amostraRVFC(_agora: number, m: VideoFrameCallbackMetadata) {
  video.requestVideoFrameCallback(amostraRVFC);
  if (!leitura) return;
  const audio = S.audioEm(leitura, desloc, m.expectedDisplayTime);
  const d = S.dessincronia(audio, m.mediaTime, Q);
  ultimaDif = d;
  $("pVideo").textContent = `${S.quadroDeMediaTime(m.mediaTime, fps)} (${(m.mediaTime * 1000).toFixed(1)} ms)`;
  let corr = "";
  if (controlar && !emSeek && !video.paused && leitura.tocando) corr = corrigir(-d);
  if (registro) {
    registro.push({
      t_teste_ms: performance.now() - inicioRegistro,
      audio_ms: audio,
      media_ms: m.mediaTime * 1000,
      dessinc_ms: d,
      taxa: video.playbackRate,
      presented: m.presentedFrames,
      correcao: corr,
    });
  }
}

/** Aplica a correção para a diferença vídeo − áudio (ms). Devolve o rótulo aplicado. */
function corrigir(difVideoMenosAudio: number): string {
  const modo = $<HTMLSelectElement>("modo").value as S.Modo;
  const c = S.decidir(difVideoMenosAudio, modo, Q, video.playbackRate);
  if (c.tipo === "seek" && leitura) {
    emSeek = true;
    seeksCorrecao++;
    const t0 = performance.now();
    const alvo = S.audioEm(leitura, desloc, performance.now() + atrasoSeekMs) + Q / 2;
    video.playbackRate = 1;
    video.currentTime = alvo / 1000;
    video.addEventListener(
      "seeked",
      () => {
        atrasoSeekMs = 0.7 * atrasoSeekMs + 0.3 * (performance.now() - t0);
        setTimeout(() => (emSeek = false), 100);
      },
      { once: true },
    );
    return "seek";
  }
  if (c.taxa !== video.playbackRate) {
    video.playbackRate = c.taxa;
    mudancasTaxa++;
    return c.tipo === "taxa" ? `taxa ${c.taxa.toFixed(3)}` : "taxa 1";
  }
  return "";
}

/** Sem requestVideoFrameCallback: controle pelo currentTime a cada evento do relógio. */
function controleSemRVFC() {
  if (temRVFC || !leitura || !controlar || emSeek || video.paused) return;
  const audio = S.audioEm(leitura, desloc, performance.now());
  ultimaDif = audio - video.currentTime * 1000;
  corrigir(-ultimaDif);
}

async function sincronizarRelogios() {
  const am: { envio: number; resposta: number; rust: number }[] = [];
  for (let i = 0; i < 20; i++) {
    const envio = performance.now();
    const r = await invoke<Relogio | null>("agora");
    const resposta = performance.now();
    if (r) am.push({ envio, resposta, rust: r.t_ms });
  }
  const s = S.deslocamento(am);
  desloc = s.desloc;
  idaVolta = s.idaVolta;
}

function atualizarPainel() {
  if (!leitura) return;
  $("pAudio").textContent = `${leitura.pos_ms.toFixed(1)} ms ${leitura.tocando ? "(tocando)" : "(parado)"}`;
  $("pDif").textContent = Number.isFinite(ultimaDif) ? `${ultimaDif.toFixed(1)} ms` : "—";
  $("pTaxa").textContent = `${video.playbackRate.toFixed(3)} / seeks ${seeksCorrecao}, mudanças de taxa ${mudancasTaxa}`;
  const q = video.getVideoPlaybackQuality();
  $("pQual").textContent = `${q.droppedVideoFrames} de ${q.totalVideoFrames}`;
  $("pLat").textContent = `${leitura.latencia_saida_ms.toFixed(1)} ms / ${leitura.falhas_buffer}${
    leitura.erros_fluxo.length ? " — erros: " + leitura.erros_fluxo.join("; ") : ""
  }`;
}

function esperar(ms: number) {
  return new Promise((r) => setTimeout(r, ms));
}

function esperarEvento(nome: string, limiteMs: number) {
  return new Promise<boolean>((r) => {
    const t = setTimeout(() => r(false), limiteMs);
    video.addEventListener(nome, () => (clearTimeout(t), r(true)), { once: true });
  });
}

async function pararTudo() {
  controlar = false;
  video.pause();
  video.playbackRate = 1;
  await invoke("pausar");
}

async function iniciarTudo() {
  await invoke("tocar");
  await video.play();
  controlar = true;
}

async function ambiente(): Promise<string> {
  // taxa de atualização da tela, pela mediana dos intervalos de requestAnimationFrame
  const ts: number[] = [];
  await new Promise<void>((r) => {
    const f = (t: number) => (ts.push(t), ts.length < 61 ? requestAnimationFrame(f) : r());
    requestAnimationFrame(f);
  });
  const iv = ts.slice(1).map((t, i) => t - ts[i]);
  const hz = 1000 / S.percentil(iv, 50);
  return [
    `Agente: ${navigator.userAgent}`,
    `requestVideoFrameCallback: ${temRVFC ? "sim" : "NÃO (medição por currentTime)"}`,
    `Tela: ${screen.width}x${screen.height} @ ~${hz.toFixed(0)} Hz, devicePixelRatio ${devicePixelRatio}`,
    `Núcleos lógicos: ${navigator.hardwareConcurrency}`,
    `Saída de áudio: ${info?.saida_nome} — ${info?.saida_taxa} Hz, ${info?.saida_canais} canais, ${info?.saida_formato}`,
    `Latência de saída informada pelo cpal: ${leitura?.latencia_saida_ms.toFixed(1)} ms`,
    `Sincronização de relógios Rust/JS: ida e volta ${idaVolta.toFixed(2)} ms`,
    `Modo de correção: ${$<HTMLSelectElement>("modo").value}; gravação simulada: ${$<HTMLInputElement>("gravar").checked ? "sim" : "não"}`,
  ].join("\n");
}

async function salvar(nome: string, conteudo: string, acrescentar = false) {
  return invoke<string>("salvar_resultado", { nome, conteudo, acrescentar });
}

function prng(semente: number) {
  let s = semente >>> 0;
  return () => {
    s = (s * 1664525 + 1013904223) >>> 0;
    return s / 2 ** 32;
  };
}

/** Espera o primeiro quadro apresentado após um seek. */
function primeiroQuadro(limiteMs: number): Promise<{ mediaTime: number; fonte: string }> {
  return new Promise((resolve) => {
    let feito = false;
    const fim = (mediaTime: number, fonte: string) => {
      if (!feito) {
        feito = true;
        resolve({ mediaTime, fonte });
      }
    };
    if (temRVFC) video.requestVideoFrameCallback((_n, m) => fim(m.mediaTime, "rVFC"));
    video.addEventListener(
      "seeked",
      () => setTimeout(() => fim(video.currentTime, "currentTime"), temRVFC ? limiteMs : 0),
      { once: true },
    );
  });
}

async function testeSeeks() {
  if (!info) return;
  bloquear(true);
  await pararTudo();
  await sincronizarRelogios();
  const semente = Date.now() % 100000;
  const rnd = prng(semente);
  const dur = info.scene_json.duration_ms;
  const linhas: (string | number)[][] = [];
  const erros: number[] = [];
  const tempos: number[] = [];
  const pos: number[] = [];
  let porCurrentTime = 0;
  for (let i = 1; i <= 50; i++) {
    const alvo = Math.round(1000 + rnd() * (dur - 4000));
    log(`Seek ${i}/50 para ${alvo} ms...`);
    await invoke("buscar", { ms: alvo });
    const t0 = performance.now();
    const espera = primeiroQuadro(1500);
    video.currentTime = alvo / 1000;
    const q = await espera;
    const tSeek = performance.now() - t0;
    if (q.fonte !== "rVFC") porCurrentTime++;
    const esperado = S.quadroEsperado(alvo, fps);
    const exibido = S.quadroDeMediaTime(q.mediaTime, fps);
    const erro = exibido - esperado;
    // reprodução de 1,2 s após o seek, medindo a dessincronia entre 0,3 s e 1,2 s
    registro = [];
    inicioRegistro = performance.now();
    await iniciarTudo();
    await esperar(1200);
    const am = registro.filter((a) => a.t_teste_ms >= 300).map((a) => Math.abs(a.dessinc_ms));
    registro = null;
    await pararTudo();
    const dPos = am.length ? S.media(am) : NaN;
    erros.push(erro);
    tempos.push(tSeek);
    if (Number.isFinite(dPos)) pos.push(dPos);
    linhas.push([i, alvo, esperado, exibido, erro, tSeek, q.fonte, dPos]);
    await esperar(150);
  }
  const ts = await invoke<string>("carimbo");
  const arq = await salvar(
    `v1-seeks-${ts}.csv`,
    S.csv(
      ["seek", "alvo_ms", "quadro_esperado", "quadro_exibido", "erro_quadros", "tempo_seek_ms", "fonte", "dessinc_media_pos_seek_ms"],
      linhas,
    ),
  );
  const maxErro = Math.max(...erros.map(Math.abs));
  const dentro = erros.filter((e) => Math.abs(e) <= 1).length;
  const distrib = [...new Set(erros)].sort((a, b) => a - b).map((e) => `${e >= 0 ? "+" : ""}${e}: ${erros.filter((x) => x === e).length}`);
  const aprovado = dentro === 50;
  const txt = [
    `=== V1 — teste de 50 seeks ${ts} (semente ${semente}) ===`,
    await ambiente(),
    `Erro de seek (quadro exibido − esperado): ${distrib.join(", ")}`,
    `Seeks com erro ≤ 1 quadro: ${dentro}/50; maior erro: ${maxErro} quadro(s)`,
    `Medidos por currentTime (sem rVFC após o seek): ${porCurrentTime}`,
    `Tempo até o quadro aparecer: média ${S.media(tempos).toFixed(1)} ms, p95 ${S.percentil(tempos, 95).toFixed(1)} ms, máx ${Math.max(...tempos).toFixed(1)} ms`,
    `Dessincronia média 0,3–1,2 s após o seek: ${S.media(pos).toFixed(1)} ms (pior ${Math.max(...pos).toFixed(1)} ms)`,
    `C2 — seek com erro ≤ 1 quadro: ${aprovado ? "APROVADO" : "REPROVADO"}`,
    `CSV: ${arq}`,
    "",
  ].join("\n");
  const resumo = await salvar("v1-resumo.txt", txt + "\n", true);
  log(`${txt}\nResumo acrescentado em ${resumo}`);
  bloquear(false);
}

async function testeReproducao() {
  if (!info) return;
  bloquear(true);
  await pararTudo();
  await invoke("buscar", { ms: 0 });
  video.currentTime = 0;
  await esperarEvento("seeked", 2000);
  await sincronizarRelogios();
  seeksCorrecao = 0;
  mudancasTaxa = 0;
  const falhas0 = leitura?.falhas_buffer ?? 0;
  const perd0 = leitura?.gravacao_perdidos ?? 0;
  const q0 = video.getVideoPlaybackQuality();
  registro = [];
  inicioRegistro = performance.now();
  await iniciarTudo();
  const durMs = Math.min(info.scene_json.duration_ms, info.duracao_audio_ms);
  let ultimoSync = performance.now();
  while (leitura && leitura.pos_ms < durMs - 400 && !video.ended) {
    await esperar(250);
    log(`Reproduzindo: ${(leitura.pos_ms / 1000).toFixed(1)} s de ${(durMs / 1000).toFixed(0)} s...`);
    if (!leitura.tocando) break;
    if (performance.now() - ultimoSync > 15000) {
      // ressincroniza os relógios sem parar (corrige deriva entre relógios)
      await sincronizarRelogios();
      ultimoSync = performance.now();
    }
  }
  const q1 = video.getVideoPlaybackQuality();
  const reg = registro;
  registro = null;
  await pararTudo();

  const util = reg.filter((a) => a.t_teste_ms >= 2000);
  const d = util.map((a) => a.dessinc_ms);
  const abs = d.map(Math.abs);
  const deriva = S.inclinacao(util.map((a) => a.t_teste_ms), d) * (durMs - 2000);
  const totalQ = q1.totalVideoFrames - q0.totalVideoFrames;
  const descart = q1.droppedVideoFrames - q0.droppedVideoFrames;
  const pctDesc = totalQ > 0 ? (100 * descart) / totalQ : NaN;
  const pulados = S.quadrosPulados(reg.map((a) => a.presented));
  const falhas = (leitura?.falhas_buffer ?? 0) - falhas0;
  const perdidos = (leitura?.gravacao_perdidos ?? 0) - perd0;
  const p99 = S.percentil(abs, 99);
  const okDessinc = p99 <= Q;
  const okDeriva = Math.abs(deriva) <= Q;
  const okDesc = pctDesc <= 1;
  const okAudio = falhas === 0;
  const ts = await invoke<string>("carimbo");
  const arq = await salvar(
    `v1-reproducao-${ts}.csv`,
    S.csv(
      ["t_teste_ms", "audio_ms", "media_ms", "dessinc_ms", "playback_rate", "presented_frames", "correcao"],
      reg.map((a) => [a.t_teste_ms, a.audio_ms, a.media_ms, a.dessinc_ms, a.taxa, a.presented, a.correcao]),
    ),
  );
  const r = (ok: boolean) => (ok ? "ok" : "FALHA");
  const txt = [
    `=== V1 — reprodução completa ${ts} ===`,
    await ambiente(),
    `Duração: ${(durMs / 1000).toFixed(1)} s; amostras por quadro (rVFC): ${reg.length} (avaliadas após 2 s: ${util.length})`,
    `Dessincronia |áudio − centro do quadro|: média ${S.media(abs).toFixed(1)} ms, p95 ${S.percentil(abs, 95).toFixed(1)} ms, p99 ${p99.toFixed(1)} ms, máx ${Math.max(...abs).toFixed(1)} ms`,
    `Deriva (tendência linear ao longo da cena): ${deriva.toFixed(1)} ms`,
    `Correções: ${seeksCorrecao} seeks, ${mudancasTaxa} mudanças de playbackRate`,
    `Quadros descartados (getVideoPlaybackQuality): ${descart} de ${totalQ} (${pctDesc.toFixed(2)}%); saltos de presentedFrames: ${pulados}`,
    `Falhas de buffer de áudio (vigia do Rust): ${falhas}; erros do fluxo: ${leitura?.erros_fluxo.join("; ") || "nenhum"}`,
    `Gravação simulada: ${$<HTMLInputElement>("gravar").checked ? `ligada, blocos perdidos ${perdidos}` : "desligada"}`,
    `[${r(okDessinc)}] p99 da dessincronia ≤ 1 quadro (${Q.toFixed(1)} ms)`,
    `[${r(okDeriva)}] deriva ≤ 1 quadro`,
    `[${r(okDesc)}] quadros descartados ≤ 1%`,
    `[${r(okAudio)}] sem falhas de buffer de áudio (RNF-WIN-13)`,
    `C2 / RNF-WIN-13 — reprodução: ${okDessinc && okDeriva && okDesc && okAudio ? "APROVADO" : "REPROVADO"}`,
    `CSV: ${arq}`,
    "",
  ].join("\n");
  const resumo = await salvar("v1-resumo.txt", txt + "\n", true);
  log(`${txt}\nResumo acrescentado em ${resumo}`);
  bloquear(false);
}

function bloquear(sim: boolean) {
  for (const id of ["tocar", "pausar", "seeks", "tres", "abrir"]) $<HTMLButtonElement>(id).disabled = sim || (!info && id !== "abrir");
  $<HTMLInputElement>("gravar").disabled = sim;
  $<HTMLSelectElement>("modo").disabled = sim;
}

async function abrir() {
  try {
    info = await invoke<InfoCena>("abrir_cena", { pasta: $<HTMLInputElement>("pasta").value });
    fps = info.scene_json.video?.fps ?? 30;
    Q = 1000 / fps;
    video.src = convertFileSrc(info.video);
    video.muted = true;
    await esperarEvento("loadedmetadata", 5000);
    await sincronizarRelogios();
    $("pAmb").textContent = `rVFC: ${temRVFC ? "sim" : "não"}; ${info.saida_nome} (${info.saida_taxa} Hz)`;
    log(
      `Cena aberta: ${info.pasta}\nVídeo: ${video.videoWidth}x${video.videoHeight}, ${(video.duration).toFixed(3)} s; ` +
        `áudio M&E ${info.taxa_me} Hz, ${(info.duracao_audio_ms / 1000).toFixed(3)} s\n` +
        `Resultados em: ${info.pasta_resultados}`,
    );
    bloquear(false);
  } catch (e) {
    log(`Erro ao abrir: ${e}`);
  }
}

async function main() {
  $<HTMLInputElement>("pasta").value = await invoke<string>("pasta_padrao");
  await listen<Relogio>("relogio", (e) => {
    leitura = e.payload;
    controleSemRVFC();
  });
  if (temRVFC) video.requestVideoFrameCallback(amostraRVFC);
  setInterval(atualizarPainel, 200);
  $("abrir").onclick = abrir;
  $("tocar").onclick = () => iniciarTudo();
  $("pausar").onclick = () => pararTudo();
  $("seeks").onclick = () => testeSeeks();
  $("tres").onclick = () => testeReproducao();
  $<HTMLInputElement>("gravar").onchange = async (ev) => {
    const ligar = (ev.target as HTMLInputElement).checked;
    try {
      const nome = await invoke<string>("gravacao", { ligar });
      log(ligar ? `Gravação simulada ligada: ${nome}` : "Gravação simulada desligada.");
    } catch (e) {
      (ev.target as HTMLInputElement).checked = false;
      log(`Erro na gravação: ${e}`);
    }
  };
  bloquear(false);
}

main();
