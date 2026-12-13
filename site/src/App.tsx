import { useCallback, useEffect, useRef, useState } from 'react';
import { gsap } from 'gsap';
import { ScrollTrigger } from 'gsap/ScrollTrigger';
import { ScrollSmoother } from 'gsap/ScrollSmoother';
import { useGSAP } from '@gsap/react';
import ClickSpark from './reactbits/ClickSpark/ClickSpark';
import GradualBlur from './reactbits/GradualBlur/GradualBlur';
import CanvasFixo from './components/CanvasFixo';
import Navegacao from './components/Navegacao';
import Abertura from './components/Abertura';
import Faixa from './components/Faixa';
import Manifesto from './components/Manifesto';
import ComoFunciona from './components/ComoFunciona';
import Recursos from './components/Recursos';
import Final from './components/Final';

gsap.registerPlugin(ScrollTrigger, ScrollSmoother, useGSAP);

function usaMovimentoReduzido() {
  const consulta = '(prefers-reduced-motion: reduce)';
  const [reduzido, setReduzido] = useState(() => window.matchMedia(consulta).matches);
  useEffect(() => {
    const mq = window.matchMedia(consulta);
    const mudou = () => setReduzido(mq.matches);
    mq.addEventListener('change', mudou);
    return () => mq.removeEventListener('change', mudou);
  }, []);
  return reduzido;
}

export default function App() {
  const reduzido = usaMovimentoReduzido();
  const smoother = useRef<ScrollSmoother | null>(null);

  useGSAP(
    () => {
      if (reduzido) return;
      smoother.current = ScrollSmoother.create({
        wrapper: '#smooth-wrapper',
        content: '#smooth-content',
        smooth: 1.2,
        effects: true,
        smoothTouch: 0.1,
        normalizeScroll: false
      });
      // fontes carregadas mudam alturas: recalcula os gatilhos
      document.fonts?.ready.then(() => ScrollTrigger.refresh());
      return () => {
        smoother.current?.kill();
        smoother.current = null;
      };
    },
    { dependencies: [reduzido] }
  );

  const irPara = useCallback((alvo: string) => {
    if (smoother.current) smoother.current.scrollTo(alvo, true, 'top top');
    else document.querySelector(alvo)?.scrollIntoView({ behavior: 'smooth' });
  }, []);

  return (
    <>
      <CanvasFixo reduzido={reduzido} />
      <Navegacao irPara={irPara} />
      <div id="smooth-wrapper">
        <div id="smooth-content">
          <ClickSpark sparkColor={['#ff6a2b', '#ffc24b', '#f2f1ee']} sparkCount={10} sparkRadius={26} shape="streak" disabled={reduzido}>
            <main>
              <Abertura reduzido={reduzido} />
              <Faixa />
              <Manifesto />
              <ComoFunciona reduzido={reduzido} />
              <Recursos reduzido={reduzido} />
              <Final />
            </main>
          </ClickSpark>
        </div>
      </div>
      <GradualBlur target="page" position="bottom" height="5.5rem" strength={1.2} layers={6} curve="bezier" exponential opacity={1} zIndex={20} />
    </>
  );
}
