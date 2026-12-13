import ScrollVelocity from '../reactbits/ScrollVelocity/ScrollVelocity';

export default function Faixa() {
  return (
    <section className="faixa" aria-label="Grave, edite, pontue, jogue junto">
      <ScrollVelocity
        texts={['Grave · Edite · Pontue ·', 'Sozinho · Em dupla · Na rede local ·']}
        velocity={60}
        numCopies={6}
        className="faixa-texto"
        outlineAlternate
        skewWithVelocity={6}
        fadeEdges
        gap={36}
      />
    </section>
  );
}
