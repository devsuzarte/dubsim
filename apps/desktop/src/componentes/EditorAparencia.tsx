// Editor de uma aparência: predefinições, cores, imagem de fundo (opacidade e desfoque) e
// idioma. Usado nas abas "Sistema" e "Usuário" de Perfil e aparência.
import { useAcao, useApp } from "../estado/contexto";
import { PREDEFINICOES, useAparencia, type Aparencia } from "../estado/aparencia";
import { IDIOMAS, tr, type Idioma } from "../i18n";
import { Icone } from "./Icone";
import { useEscolherImagem } from "./EscolherImagem";

interface Props {
  valor: Aparencia;
  aoMudar: (a: Aparencia) => void;
  /** prefixo dos ids (dois editores na mesma tela) */
  id: string;
}

const CAMPOS_COR: { chave: keyof Pick<Aparencia, "destaque" | "secundaria" | "fundo" | "superficie" | "texto">; nome: string }[] = [
  { chave: "destaque", nome: "Destaque" },
  { chave: "secundaria", nome: "Secundária" },
  { chave: "fundo", nome: "Fundo" },
  { chave: "superficie", nome: "Painéis" },
  { chave: "texto", nome: "Texto" },
];

export function EditorAparencia({ valor, aoMudar, id }: Props) {
  const { nucleo, simulado } = useApp();
  const { urlDaImagem } = useAparencia();
  const { rodar, ocupado } = useAcao();
  const { escolher, seletor } = useEscolherImagem();
  const mudar = (parcial: Partial<Aparencia>) => aoMudar({ ...valor, ...parcial });

  async function escolherFundo() {
    const img = await escolher();
    if (!img) return;
    const final = simulado || img.startsWith("data:") ? img : await rodar(() => nucleo.imagemDeFundo(img), { titulo: tr("Imagem não usada") });
    if (final) mudar({ imagem: final, opacidade: valor.imagem ? valor.opacidade : 0.35 });
  }

  return (
    <div className="aparencia">
      {seletor}
      <section className="aparencia__bloco" aria-labelledby={`${id}-pre`}>
        <h3 className="rotulo" id={`${id}-pre`}>
          <Icone nome="paleta" tamanho={14} /> {tr("PREDEFINIÇÕES")}
        </h3>
        <div className="predefinicoes" role="radiogroup" aria-labelledby={`${id}-pre`}>
          {PREDEFINICOES.map((p) => (
            <button
              key={p.id}
              type="button"
              role="radio"
              aria-checked={valor.predefinicao === p.id}
              className="predefinicao"
              onClick={() => mudar({ predefinicao: p.id, ...p.cores })}
            >
              <span className="predefinicao__amostra" style={{ background: p.cores.fundo }} aria-hidden="true">
                <span style={{ background: p.cores.superficie }} />
                <span style={{ background: p.cores.destaque }} />
                <span style={{ background: p.cores.secundaria }} />
              </span>
              <span className="predefinicao__nome">{tr(p.nome)}</span>
            </button>
          ))}
        </div>
      </section>

      <section className="aparencia__bloco" aria-labelledby={`${id}-cores`}>
        <h3 className="rotulo" id={`${id}-cores`}>
          {tr("CORES")}
        </h3>
        <div className="cores">
          {CAMPOS_COR.map((c) => (
            <label key={c.chave} className="cor">
              <input
                type="color"
                value={valor[c.chave]}
                onChange={(e) => mudar({ [c.chave]: e.target.value, predefinicao: "personalizada" } as Partial<Aparencia>)}
              />
              <span className="cor__nome">{tr(c.nome)}</span>
              <span className="cor__valor mono">{valor[c.chave].toUpperCase()}</span>
            </label>
          ))}
        </div>
      </section>

      <section className="aparencia__bloco" aria-labelledby={`${id}-fundo`}>
        <h3 className="rotulo" id={`${id}-fundo`}>
          <Icone nome="imagem" tamanho={14} /> {tr("IMAGEM DE FUNDO")}
        </h3>
        <div className="fundo-escolha">
          <div
            className="fundo-escolha__previa"
            style={{
              backgroundColor: valor.fundo,
              backgroundImage: valor.imagem ? `url("${urlDaImagem(valor.imagem)}")` : undefined,
            }}
            aria-hidden="true"
          >
            {!valor.imagem && <Icone nome="imagem" tamanho={20} />}
          </div>
          <div className="fundo-escolha__botoes">
            <button type="button" className="botao botao--contorno botao--pequeno" onClick={() => void escolherFundo()} disabled={ocupado}>
              {valor.imagem ? tr("Trocar imagem") : tr("Escolher imagem")}
            </button>
            {valor.imagem && (
              <button type="button" className="botao botao--fantasma botao--pequeno" onClick={() => mudar({ imagem: null })}>
                {tr("Sem imagem")}
              </button>
            )}
            <span className="texto-suave texto-mini">{tr("PNG, JPG, WEBP ou GIF, até 10 MB.")}</span>
          </div>
        </div>
        <label className="deslizante">
          <span>{tr("Opacidade")}</span>
          <input
            type="range"
            min={0}
            max={100}
            value={Math.round(valor.opacidade * 100)}
            disabled={!valor.imagem}
            onChange={(e) => mudar({ opacidade: Number(e.target.value) / 100 })}
          />
          <span className="mono">{Math.round(valor.opacidade * 100)}%</span>
        </label>
        <label className="deslizante">
          <span>{tr("Desfoque")}</span>
          <input
            type="range"
            min={0}
            max={20}
            value={valor.desfoque}
            disabled={!valor.imagem}
            onChange={(e) => mudar({ desfoque: Number(e.target.value) })}
          />
          <span className="mono">{valor.desfoque}px</span>
        </label>
      </section>

      <section className="aparencia__bloco" aria-labelledby={`${id}-idioma`}>
        <h3 className="rotulo" id={`${id}-idioma`}>
          <Icone nome="idioma" tamanho={14} /> {tr("IDIOMA")}
        </h3>
        <div className="alternancia" role="radiogroup" aria-labelledby={`${id}-idioma`}>
          {IDIOMAS.map((i) => (
            <button
              key={i.id}
              type="button"
              role="radio"
              aria-checked={valor.idioma === i.id}
              className="alternancia__opcao"
              onClick={() => mudar({ idioma: i.id as Idioma })}
            >
              {i.nome}
            </button>
          ))}
        </div>
      </section>
    </div>
  );
}
