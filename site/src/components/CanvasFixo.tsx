import { useEffect, useState } from 'react';
import { gsap } from 'gsap';
import { ScrollTrigger } from 'gsap/ScrollTrigger';
import Threads from '../reactbits/Threads/Threads';

gsap.registerPlugin(ScrollTrigger);

/**
 * Canvas fixo atrás de toda a página: fios de onda sonora (React Bits · Threads).
 * A rolagem muda a amplitude e o ângulo, como se a página fosse a trilha da cena.
 */
export default function CanvasFixo({ reduzido }: { reduzido: boolean }) {
  const [onda, setOnda] = useState({ amplitude: 1.4, angulo: 18, parting: 0 });

  useEffect(() => {
    if (reduzido) return;
    const estado = { amplitude: 1.4, angulo: 18, parting: 0 };
    const st = ScrollTrigger.create({
      start: 0,
      end: 'max',
      onUpdate: self => {
        const p = self.progress;
        const v = Math.min(Math.abs(self.getVelocity()) / 2500, 1);
        gsap.to(estado, {
          amplitude: 1.4 + v * 1.6 + Math.sin(p * Math.PI) * 0.6,
          angulo: 18 - p * 36,
          parting: Math.sin(p * Math.PI * 2) * 0.25 + 0.25,
          duration: 0.6,
          ease: 'power3.out',
          overwrite: true,
          onUpdate: () => setOnda({ ...estado })
        });
      }
    });
    return () => st.kill();
  }, [reduzido]);

  return (
    <div className="canvas-fixo" aria-hidden="true">
      <Threads
        color="#f2f1ee"
        accentColor="#ff6a2b"
        amplitude={onda.amplitude}
        angle={onda.angulo}
        parting={onda.parting}
        lineCount={70}
        thickness={0.55}
        distance={0.35}
        speed={reduzido ? 0 : 0.35}
        brightness={1.1}
        fade={0.35}
        opacity={0.55}
        enableMouseInteraction={!reduzido}
        paused={reduzido}
      />
      <div className="canvas-vinheta" />
      <div className="canvas-grao" />
    </div>
  );
}
