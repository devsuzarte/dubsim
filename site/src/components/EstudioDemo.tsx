import { forwardRef, useMemo } from 'react';

/** Barras de forma de onda determinísticas (mesma figura a cada render). */
function onda(n: number, semente: number, pausas: [number, number][] = []) {
  let s = semente;
  const rnd = () => {
    s = (s * 16807) % 2147483647;
    return s / 2147483647;
  };
  return Array.from({ length: n }, (_, i) => {
    const t = i / n;
    if (pausas.some(([a, b]) => t >= a && t < b)) return 0.04;
    const env = 0.35 + 0.65 * Math.abs(Math.sin(t * Math.PI * 7 + semente));
    return Math.max(0.08, Math.min(1, env * (0.45 + rnd() * 0.6)));
  });
}

const PALAVRAS = ['Você', 'não', 'devia', 'ter', 'voltado', 'pra', 'cá.'];
const PERSONAGENS = [
  { nome: 'Luna', fala: '7 falas', cor: 'var(--laranja)' },
  { nome: 'Theo', fala: '5 falas', cor: 'var(--ciano)' },
  { nome: 'Narrador', fala: '2 falas', cor: 'var(--amarelo)' }
];
const EFEITOS = [
  { nome: 'Autotune', valor: '62%' },
  { nome: 'Reverb', valor: 'Sala' },
  { nome: 'Compressor', valor: '4:1' }
];

type Props = { etapa: number };

/**
 * Janela estilizada do estúdio. O progresso vem por variáveis CSS (--r: gravação de 0 a 1)
 * escritas direto no elemento pelo ScrollTrigger, sem re-render a cada quadro.
 */
const EstudioDemo = forwardRef<HTMLDivElement, Props>(function EstudioDemo({ etapa }, ref) {
  const original = useMemo(() => onda(96, 7, [[0.3, 0.36], [0.7, 0.76]]), []);
  const f1 = useMemo(() => onda(96, 3, [[0, 0.12], [0.46, 0.58], [0.9, 1]]), []);
  const f2 = useMemo(() => onda(96, 11, [[0, 0.5], [0.78, 1]]), []);

  return (
    <div className={`estudio etapa-${etapa}`} ref={ref} aria-hidden="true">
      <div className="estudio-barra">
        <span className="estudio-marca">DUBSIM</span>
        <span className="estudio-titulo mono">Cena · O Farol</span>
        <span className="estudio-rec mono">
          <i /> REC
        </span>
        <span className="estudio-janela">
          <i />
          <i />
          <i />
        </span>
      </div>

      <div className="estudio-corpo">
        <div className="estudio-tela">
          <div className="cena">
            <div className="cena-ceu" />
            <div className="cena-farol">
              <span className="cena-luz" />
            </div>
            <div className="cena-mar" />
          </div>
          <div className="estudio-contagem mono">
            <span>3</span>
            <span>2</span>
            <span>1</span>
          </div>
          <p className="estudio-legenda">
            <b>LUNA</b>
            {PALAVRAS.map((p, i) => (
              <span key={i} style={{ '--i': i / PALAVRAS.length } as React.CSSProperties}>
                {p}
              </span>
            ))}
          </p>
          <div className="estudio-nota">
            <span className="mono">Nota do take</span>
            <strong>92</strong>
            <span className="mono">Sincronia ótima</span>
          </div>
        </div>

        <div className="estudio-lado">
          <div className="lado-painel lado-personagens">
            <p className="mono">Escolha seu personagem</p>
            {PERSONAGENS.map((p, i) => (
              <div key={p.nome} className={`personagem${i === 0 ? ' ativo' : ''}`} style={{ '--cor': p.cor } as React.CSSProperties}>
                <span className="avatar">{p.nome[0]}</span>
                <span>
                  <b>{p.nome}</b>
                  <small>{p.fala}</small>
                </span>
              </div>
            ))}
          </div>
          <div className="lado-painel lado-nivel">
            <p className="mono">Microfone</p>
            <div className="vu">
              {Array.from({ length: 14 }, (_, i) => (
                <span key={i} style={{ '--d': `${(i % 5) * 0.11}s`, '--h': `${30 + ((i * 37) % 70)}%` } as React.CSSProperties} />
              ))}
            </div>
            <p className="mono lado-dica">F1 · Luna · take 2</p>
          </div>
          <div className="lado-painel lado-efeitos">
            <p className="mono">Efeitos de voz</p>
            {EFEITOS.map((e, i) => (
              <div key={e.nome} className="efeito" style={{ '--i': i } as React.CSSProperties}>
                <span className="efeito-chave" />
                <b>{e.nome}</b>
                <small className="mono">{e.valor}</small>
              </div>
            ))}
          </div>
        </div>
      </div>

      <div className="estudio-trilhas">
        <div className="regua mono">
          {['00:00', '00:04', '00:08', '00:12', '00:16'].map(t => (
            <span key={t}>{t}</span>
          ))}
        </div>
        <Trilha nome="A" sub="Original" barras={original} classe="t-original" />
        <Trilha nome="F1" sub="Luna" barras={f1} classe="t-f1" />
        <Trilha nome="F2" sub="Theo" barras={f2} classe="t-f2" />
        <span className="cabeca-leitura" />
      </div>
    </div>
  );
});

function Trilha({ nome, sub, barras, classe }: { nome: string; sub: string; barras: number[]; classe: string }) {
  return (
    <div className={`trilha ${classe}`}>
      <span className="trilha-nome">
        <b className="mono">{nome}</b>
        <small>{sub}</small>
      </span>
      <span className="trilha-onda">
        <span className="onda">
          {barras.map((h, i) => (
            <i key={i} style={{ height: `${h * 100}%` }} />
          ))}
        </span>
      </span>
    </div>
  );
}

export default EstudioDemo;
