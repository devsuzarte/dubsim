// Apresentação dos efeitos de voz no editor e no Estúdio.
// Os valores iniciais copiam `impl Default` de crates/dubsim-effects/src/{autotune,compressor,reverb}.rs
// e as faixas dos controles copiam os `clamp` desses arquivos. O núcleo valida e limita de novo;
// aqui é só o ponto de partida dos controles quando o efeito é ligado pela primeira vez.
import type {
  CadeiaEfeitos,
  EfeitoConfig,
  ParametrosAutotune,
  ParametrosCompressor,
  ParametrosReverb,
  Tonica,
} from "../tipos/projeto";

export type TipoEfeito = EfeitoConfig["tipo"];

export const NOME_EFEITO: Record<TipoEfeito, string> = {
  autotune: "Autotune",
  compressor: "Compressor",
  reverb: "Reverb",
};

export const ORDEM_EFEITOS: TipoEfeito[] = ["autotune", "compressor", "reverb"];

export const AUTOTUNE_PADRAO: ParametrosAutotune = {
  tonica: "C",
  escala: "maior",
  velocidade: 0.8,
  intensidade: 1.0,
  freq_min_hz: 70,
  freq_max_hz: 1000,
  limiar_yin: 0.15,
};

export const COMPRESSOR_PADRAO: ParametrosCompressor = {
  limiar_db: -18,
  razao: 3,
  ganho_db: 3,
  ataque_ms: 10,
  liberacao_ms: 120,
  joelho_db: 6,
};

export const REVERB_PADRAO: ParametrosReverb = {
  tamanho: 0.5,
  amortecimento: 0.5,
  mistura: 0.25,
  pre_atraso_ms: 10,
};

export const TONICAS: { valor: Tonica; nome: string }[] = [
  { valor: "C", nome: "Dó" },
  { valor: "C#", nome: "Dó♯" },
  { valor: "D", nome: "Ré" },
  { valor: "D#", nome: "Ré♯" },
  { valor: "E", nome: "Mi" },
  { valor: "F", nome: "Fá" },
  { valor: "F#", nome: "Fá♯" },
  { valor: "G", nome: "Sol" },
  { valor: "G#", nome: "Sol♯" },
  { valor: "A", nome: "Lá" },
  { valor: "A#", nome: "Lá♯" },
  { valor: "B", nome: "Si" },
];

/** Efeito novo com os valores padrão do núcleo. */
export function efeitoPadrao(tipo: TipoEfeito, id: string): EfeitoConfig {
  switch (tipo) {
    case "autotune":
      return { id, bypass: false, tipo, parametros: { ...AUTOTUNE_PADRAO } };
    case "compressor":
      return { id, bypass: false, tipo, parametros: { ...COMPRESSOR_PADRAO } };
    case "reverb":
      return { id, bypass: false, tipo, parametros: { ...REVERB_PADRAO } };
  }
}

/** Efeito do tipo na cadeia, se houver. */
export function efeitoDoTipo(cadeia: CadeiaEfeitos, tipo: TipoEfeito): EfeitoConfig | undefined {
  return cadeia.efeitos.find((e) => e.tipo === tipo);
}

/** Efeito está presente e sem bypass. */
export function efeitoLigado(cadeia: CadeiaEfeitos, tipo: TipoEfeito): boolean {
  const e = efeitoDoTipo(cadeia, tipo);
  return !!e && !e.bypass;
}

/**
 * Cadeia nova com o efeito ligado/desligado. Desligar só marca bypass (os parâmetros
 * continuam salvos, como no `EfeitoConfig` do Rust); ligar um efeito ausente acrescenta
 * o padrão no fim da cadeia.
 */
export function alternarEfeito(cadeia: CadeiaEfeitos, tipo: TipoEfeito, ligar: boolean): CadeiaEfeitos {
  const existente = efeitoDoTipo(cadeia, tipo);
  if (existente) {
    return {
      ...cadeia,
      efeitos: cadeia.efeitos.map((e) => (e.tipo === tipo ? { ...e, bypass: !ligar } : e)),
    };
  }
  if (!ligar) return cadeia;
  return { ...cadeia, efeitos: [...cadeia.efeitos, efeitoPadrao(tipo, `${tipo}-${cadeia.efeitos.length + 1}`)] };
}

/** Cadeia nova com parâmetros trocados no efeito do tipo. */
export function trocarParametros<T extends TipoEfeito>(
  cadeia: CadeiaEfeitos,
  tipo: T,
  parcial: Partial<Extract<EfeitoConfig, { tipo: T }>["parametros"]>,
): CadeiaEfeitos {
  return {
    ...cadeia,
    efeitos: cadeia.efeitos.map((e) =>
      e.tipo === tipo ? ({ ...e, parametros: { ...e.parametros, ...parcial } } as EfeitoConfig) : e,
    ),
  };
}
