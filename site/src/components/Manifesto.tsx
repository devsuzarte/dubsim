import ScrollReveal from '../reactbits/ScrollReveal/ScrollReveal';

export default function Manifesto() {
  return (
    <section className="manifesto" aria-label="Sobre o DUBSIM">
      <p className="rotulo mono">CENA 01 · O que é</p>
      <ScrollReveal
        baseOpacity={0.12}
        enableBlur
        blurStrength={6}
        baseRotation={2}
        splitBy="words"
        effect="rise"
        highlightColor="#ffc24b"
        containerClassName="manifesto-bloco"
        textClassName="manifesto-texto"
      >
        Dublar é o jogo. Você ouve o original, vê a fala chegando e grava no tempo da boca. Depois ajusta os takes num
        editor de verdade, coloca reverb ou autotune e descobre quanto acertou.
      </ScrollReveal>
    </section>
  );
}
