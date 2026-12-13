import { useEffect, useRef } from 'react';
import { ScrollTrigger } from 'gsap/ScrollTrigger';
import { MarcaDubsim } from './Icones';
import BotaoBaixar from './BotaoBaixar';

/** Duração "da cena" que a página representa: rolar até o fim = 00:02:30:00. */
const DURACAO_S = 150;
const QUADROS = 24;

function timecode(seg: number) {
  const total = Math.floor(seg * QUADROS);
  const f = total % QUADROS;
  const s = Math.floor(total / QUADROS) % 60;
  const m = Math.floor(total / QUADROS / 60);
  const p = (n: number) => String(n).padStart(2, '0');
  return `00:${p(m)}:${p(s)}:${p(f)}`;
}

export default function Navegacao({ irPara }: { irPara: (alvo: string) => void }) {
  const tc = useRef<HTMLSpanElement>(null);
  const barra = useRef<HTMLSpanElement>(null);

  useEffect(() => {
    const st = ScrollTrigger.create({
      start: 0,
      end: 'max',
      onUpdate: self => {
        if (tc.current) tc.current.textContent = timecode(self.progress * DURACAO_S);
        if (barra.current) barra.current.style.transform = `scaleX(${self.progress})`;
      }
    });
    return () => st.kill();
  }, []);

  const link = (alvo: string) => (e: React.MouseEvent) => {
    e.preventDefault();
    irPara(alvo);
  };

  return (
    <header className="nav">
      <a className="nav-marca" href="#topo" onClick={link('#topo')} aria-label="DUBSIM, voltar ao topo">
        <MarcaDubsim size={26} />
        <span>DUBSIM</span>
      </a>
      <div className="nav-tc mono" aria-hidden="true">
        <span className="nav-rec" />
        <span ref={tc}>00:00:00:00</span>
      </div>
      <nav className="nav-links">
        <a href="#como" onClick={link('#como')}>Como funciona</a>
        <a href="#recursos" onClick={link('#recursos')}>Recursos</a>
        <BotaoBaixar tamanho="pequeno" />
      </nav>
      <span className="nav-progresso" ref={barra} aria-hidden="true" />
    </header>
  );
}
