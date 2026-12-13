import { useRef } from 'react';
import { gsap } from 'gsap';
import { useGSAP } from '@gsap/react';
import ScrollFloat from '../reactbits/ScrollFloat/ScrollFloat';
import SpotlightCard from '../reactbits/SpotlightCard/SpotlightCard';

const RECURSOS = [
  {
    tag: 'Voz',
    titulo: 'Efeitos nativos',
    texto: 'Autotune, reverb e compressor com predefinições. Ligue numa fala só ou no personagem todo, e desligue quando quiser: o take original fica intacto.',
    cor: 'rgba(255, 106, 43, 0.28)',
    grande: true
  },
  {
    tag: 'Jogo',
    titulo: 'Nota por take',
    texto: 'Cada fala recebe uma nota de sincronia. A cena fecha com a média, desafios e experiência para o seu perfil.',
    cor: 'rgba(255, 194, 75, 0.24)'
  },
  {
    tag: 'Junto',
    titulo: 'Dupla ou rede local',
    texto: 'Dividam os personagens no mesmo computador ou cada um no seu PC, na mesma rede. As regras são as mesmas do modo solo.',
    cor: 'rgba(73, 211, 230, 0.24)'
  },
  {
    tag: 'Editor',
    titulo: 'Controle sem complicação',
    texto: 'Escolha o melhor take, mova, apare e ajuste o volume das faixas. Um conjunto fechado de ferramentas, longe de um editor profissional.',
    cor: 'rgba(242, 241, 238, 0.16)'
  },
  {
    tag: 'Segurança',
    titulo: 'Nenhum take se perde',
    texto: 'Cada gravação é salva no disco antes de ser marcada como concluída. Se o app fechar, ela continua lá.',
    cor: 'rgba(95, 212, 154, 0.22)'
  }
];

export default function Recursos({ reduzido }: { reduzido: boolean }) {
  const raiz = useRef<HTMLElement>(null);

  useGSAP(
    () => {
      if (reduzido) return;
      gsap.utils.toArray<HTMLElement>('.recurso').forEach((card, i) => {
        gsap.from(card, {
          y: 90,
          opacity: 0,
          rotate: i % 2 ? 2 : -2,
          duration: 1.1,
          ease: 'expo.out',
          scrollTrigger: { trigger: card, start: 'top 92%' }
        });
      });
    },
    { scope: raiz, dependencies: [reduzido] }
  );

  return (
    <section className="recursos" id="recursos" ref={raiz}>
      <p className="rotulo mono">CENA 03 · Recursos</p>
      <ScrollFloat
        containerClassName="secao-titulo"
        textClassName="secao-titulo-texto"
        animationDuration={1}
        ease="back.inOut(2)"
        scrollStart="center bottom+=50%"
        scrollEnd="bottom bottom-=40%"
        stagger={0.03}
      >
        Um estúdio inteiro.
      </ScrollFloat>
      <div className="recursos-grade">
        {RECURSOS.map(r => (
          <SpotlightCard
            key={r.titulo}
            className={`recurso${r.grande ? ' recurso-grande' : ''}`}
            spotlightColor={r.cor}
            spotlightSize={420}
            borderGlow={0.6}
            grain={0.04}
          >
            <span className="recurso-tag mono">{r.tag}</span>
            <h3>{r.titulo}</h3>
            <p>{r.texto}</p>
          </SpotlightCard>
        ))}
      </div>
    </section>
  );
}
