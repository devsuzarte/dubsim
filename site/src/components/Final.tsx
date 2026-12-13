import ScrollFloat from '../reactbits/ScrollFloat/ScrollFloat';
import DecryptedText from '../reactbits/DecryptedText/DecryptedText';
import BotaoBaixar from './BotaoBaixar';
import { MarcaDubsim } from './Icones';
import { RELEASES_URL, REPO } from '../config';

export default function Final() {
  return (
    <section className="final" id="baixar">
      <p className="rotulo mono">CENA 04 · Sua vez</p>
      <ScrollFloat
        containerClassName="final-titulo"
        textClassName="final-titulo-texto"
        animationDuration={1}
        ease="back.inOut(2)"
        scrollStart="center bottom+=50%"
        scrollEnd="bottom bottom-=40%"
        stagger={0.03}
      >
        Luz, câmera, voz.
      </ScrollFloat>
      <BotaoBaixar id="baixar-final" />
      <ul className="requisitos mono">
        <li>
          <DecryptedText text="Windows 10 (22H2) ou 11 · 64 bits" animateOn="view" sequential revealDirection="start" speed={30} />
        </li>
        <li>
          <DecryptedText text="Microfone ou headset" animateOn="view" sequential revealDirection="start" speed={30} />
        </li>
        <li>
          <DecryptedText text="Atualiza sozinho pelo GitHub" animateOn="view" sequential revealDirection="start" speed={30} />
        </li>
      </ul>

      <footer className="rodape">
        <span className="rodape-marca">
          <MarcaDubsim size={20} /> DUBSIM
        </span>
        <a href={RELEASES_URL} rel="noopener">
          Todas as versões
        </a>
        <a href={`https://github.com/${REPO}`} rel="noopener">
          GitHub
        </a>
        <span className="mono rodape-credito">© {new Date().getFullYear()} DUBSIM</span>
      </footer>
    </section>
  );
}
