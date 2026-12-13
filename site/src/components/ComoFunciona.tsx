import { useRef, useState } from 'react';
import { gsap } from 'gsap';
import { useGSAP } from '@gsap/react';
import EstudioDemo from './EstudioDemo';

const ETAPAS = [
  {
    n: '01',
    titulo: 'Escolha a cena',
    texto: 'Abra uma cena, veja quem fala o quê e pegue o seu personagem. Em dupla, cada um fica com o seu.'
  },
  {
    n: '02',
    titulo: 'Grave fala a fala',
    texto: 'Contagem regressiva, legenda no ritmo e o original tocando junto. Errou? Grave outro take, nada se perde.'
  },
  {
    n: '03',
    titulo: 'Ajuste e receba a nota',
    texto: 'Mova e apare os takes na linha do tempo, aplique autotune, reverb ou compressor e veja sua sincronia.'
  }
];

export default function ComoFunciona({ reduzido }: { reduzido: boolean }) {
  const raiz = useRef<HTMLElement>(null);
  const estudio = useRef<HTMLDivElement>(null);
  const [etapa, setEtapa] = useState(0);

  useGSAP(
    () => {
      const el = estudio.current;
      if (!el) return;
      if (reduzido) {
        el.style.setProperty('--r', '1');
        setEtapa(2);
        return;
      }
      gsap.from(el, {
        rotateX: 18,
        y: 80,
        scale: 0.92,
        opacity: 0,
        ease: 'power3.out',
        scrollTrigger: { trigger: raiz.current, start: 'top 85%', end: 'top 20%', scrub: 1 }
      });
      gsap.timeline({
        scrollTrigger: {
          trigger: raiz.current,
          start: 'top top',
          end: '+=260%',
          pin: true,
          scrub: 0.6,
          anticipatePin: 1,
          onUpdate: self => {
            const p = self.progress;
            const nova = p < 0.3 ? 0 : p < 0.68 ? 1 : 2;
            setEtapa(e => (e === nova ? e : nova));
            const r = Math.min(Math.max((p - 0.34) / 0.32, 0), 1);
            el.style.setProperty('--r', r.toFixed(4));
          }
        }
      });
    },
    { scope: raiz, dependencies: [reduzido] }
  );

  return (
    <section className="como" id="como" ref={raiz}>
      <div className="como-grade">
        <div className="como-texto">
          <p className="rotulo mono">CENA 02 · Como funciona</p>
          <ol className="etapas">
            {ETAPAS.map((e, i) => (
              <li key={e.n} className={i === etapa ? 'ativa' : i < etapa ? 'feita' : ''}>
                <span className="etapa-n mono">{e.n}</span>
                <div>
                  <h3>{e.titulo}</h3>
                  <p>{e.texto}</p>
                </div>
              </li>
            ))}
          </ol>
        </div>
        <div className="como-demo">
          <EstudioDemo etapa={etapa} ref={estudio} />
        </div>
      </div>
    </section>
  );
}
