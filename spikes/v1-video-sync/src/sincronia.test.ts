import { describe, expect, it } from "vitest";
import {
  audioEm,
  decidir,
  deslocamento,
  dessincronia,
  inclinacao,
  percentil,
  quadroDeMediaTime,
  quadroEsperado,
  quadrosPulados,
} from "./sincronia";

const Q = 1000 / 30;

describe("C2 / RNF-WIN-13 — correção do vídeo escravizado", () => {
  it("não corrige abaixo de meio quadro", () => {
    expect(decidir(10, "hibrido", Q)).toEqual({ tipo: "nada", taxa: 1 });
    expect(decidir(-16, "seek", Q).tipo).toBe("nada");
  });
  it("ajusta a taxa acima de meio quadro no modo híbrido", () => {
    const c = decidir(30, "hibrido", Q);
    expect(c.tipo).toBe("taxa");
    expect(c.taxa).toBeCloseTo(0.97);
    expect(decidir(-30, "taxa", Q).taxa).toBeCloseTo(1.03);
  });
  it("limita a taxa a ±5% e faz seek em diferença grande", () => {
    expect(decidir(100, "taxa", Q).taxa).toBeCloseTo(0.95);
    expect(decidir(200, "hibrido", Q).tipo).toBe("seek");
    expect(decidir(20, "seek", Q).tipo).toBe("seek");
  });
  it("histerese mantém a taxa até cair abaixo de 1/4 de quadro", () => {
    expect(decidir(12, "hibrido", Q, 0.98)).toEqual({ tipo: "nada", taxa: 0.98 });
    expect(decidir(5, "hibrido", Q, 0.98)).toEqual({ tipo: "nada", taxa: 1 });
  });
});

describe("relógios", () => {
  it("escolhe a amostra de menor ida e volta", () => {
    const r = deslocamento([
      { envio: 0, resposta: 10, rust: 1005 },
      { envio: 20, resposta: 22, rust: 1021.5 },
    ]);
    expect(r.idaVolta).toBe(2);
    expect(r.desloc).toBeCloseTo(1000.5);
  });
  it("extrapola a posição do áudio no instante JS", () => {
    const l = { pos_ms: 5000, t_ms: 1000, tocando: true };
    expect(audioEm(l, 900, 120)).toBe(5020);
    expect(audioEm({ ...l, tocando: false }, 900, 120)).toBe(5000);
  });
});

describe("C2 — medidas de seek e deriva", () => {
  it("quadro esperado e exibido", () => {
    expect(quadroEsperado(5000, 30)).toBe(150);
    expect(quadroEsperado(5033, 30)).toBe(150);
    expect(quadroEsperado(5034, 30)).toBe(151);
    expect(quadroDeMediaTime(5.0, 30)).toBe(150);
    expect(quadroDeMediaTime(5.0333, 30)).toBe(151);
  });
  it("dessincronia zero no centro do quadro", () => {
    expect(dessincronia(5000 + Q / 2, 5.0, Q)).toBeCloseTo(0);
  });
  it("estatística", () => {
    expect(percentil([1, 2, 3, 4, 5, 6, 7, 8, 9, 10], 90)).toBe(9);
    expect(inclinacao([0, 1, 2, 3], [1, 3, 5, 7])).toBeCloseTo(2);
    expect(quadrosPulados([1, 2, 4, 5, 9])).toBe(4);
  });
});
