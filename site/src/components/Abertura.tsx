import { useRef } from 'react';
import { gsap } from 'gsap';
import { useGSAP } from '@gsap/react';
import SplitText from '../reactbits/SplitText/SplitText';
import ShinyText from '../reactbits/ShinyText/ShinyText';
import BotaoBaixar from './BotaoBaixar';

export default function Abertura({ reduzido }: { reduzido: boolean }) {
  const raiz = useRef<HTMLElement>(null);

  useGSAP(
    () => {
      if (reduzido) return;
      gsap.from('.abertura-sub, .abertura .baixar, .abertura-rodape > *', {
        opacity: 0,
        y: 24,
        duration: 1.1,
        ease: 'expo.out',
        stagger: 0.08,
        delay: 0.9
      });
      // ao sair, o título afunda e desfoca (parallax de saída)
      gsap.to('.abertura-titulo', {
        yPercent: 18,
        opacity: 0.15,
        filter: 'blur(6px)',
        ease: 'none',
        scrollTrigger: { trigger: raiz.current, start: 'top top', end: 'bottom top', scrub: true }
      });
    },
    { scope: raiz, dependencies: [reduzido] }
  );

  return (
    <section className="abertura" id="topo" ref={raiz}>
      <p className="abertura-selo mono">
        <ShinyText text="Simulador de dublagem · Windows" color="#a3a7b3" shineColor="#ffc24b" speed={3.2} />
      </p>
      <h1 className="abertura-titulo" data-speed="0.85">
        <SplitText
          text="Dê voz"
          tag="span"
          className="linha"
          splitType="chars"
          effect="rise"
          mask
          delay={45}
          duration={1.2}
          trigger="load"
          hoverEffect="wave"
          textAlign="left"
        />
        <SplitText
          text="à cena."
          tag="span"
          className="linha linha-destaque"
          splitType="chars"
          effect="rise"
          mask
          delay={45}
          duration={1.2}
          trigger="load"
          hoverEffect="wave"
          textAlign="left"
        />
      </h1>
      <p className="abertura-sub">
        Escolha o personagem, espere a contagem e entre no tempo certo. O DUBSIM transforma qualquer cena num estúdio
        de dublagem, com editor, efeitos de voz e nota no final.
      </p>
      <BotaoBaixar id="baixar-topo" />
      <div className="abertura-rodape mono" aria-hidden="true">
        <span>Role para gravar</span>
        <span className="abertura-linha" />
        <span>TAKE 01</span>
      </div>
    </section>
  );
}
