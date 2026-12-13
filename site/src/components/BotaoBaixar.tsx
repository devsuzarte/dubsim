import Magnet from '../reactbits/Magnet/Magnet';
import StarBorder from '../reactbits/StarBorder/StarBorder';
import { useLatestRelease } from '../hooks/useLatestRelease';
import { IconeSeta, IconeWindows } from './Icones';

type Props = { tamanho?: 'grande' | 'pequeno'; id?: string };

export default function BotaoBaixar({ tamanho = 'grande', id }: Props) {
  const rel = useLatestRelease();

  if (tamanho === 'pequeno') {
    return (
      <a className="baixar-pequeno" href={rel.href} rel="noopener">
        <IconeWindows size={14} />
        <span>Baixar</span>
      </a>
    );
  }

  const detalhes =
    rel.status === 'pronto'
      ? [rel.version, rel.sizeMb ? `${rel.sizeMb} MB` : null, 'Windows 10 e 11 · 64 bits'].filter(Boolean).join(' · ')
      : rel.status === 'carregando'
        ? 'Procurando a versão mais recente…'
        : 'Windows 10 e 11 · 64 bits';

  return (
    <div className="baixar" id={id}>
      <Magnet padding={80} magnetStrength={4} maxOffset={18} tilt={4}>
        <StarBorder
          as="a"
          href={rel.href}
          rel="noopener"
          className="baixar-botao"
          color="#ff6a2b"
          trailColor="#ffc24b"
          duration={5}
          thickness={1.5}
          radius={999}
          glow={0.8}
          hover="brighten"
          backgroundColor="#f2f1ee"
          textColor="#0b0c10"
          borderColor="rgba(242,241,238,0.25)"
        >
          <span className="baixar-conteudo">
            <IconeWindows size={20} />
            <span>Baixar para Windows</span>
            <span className="baixar-seta">
              <IconeSeta size={16} />
            </span>
          </span>
        </StarBorder>
      </Magnet>
      <p className="baixar-detalhes mono" aria-live="polite">
        {detalhes}
      </p>
    </div>
  );
}
