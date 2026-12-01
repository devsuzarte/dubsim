// "Perfil e aparência": abas Usuário (foto com recorte, nome e a aparência deste perfil) e
// Sistema (a aparência de todos os perfis deste PC). A prévia aparece enquanto edita; só
// grava em "Salvar". Trocar o idioma vale depois de salvar.
import { useEffect, useState } from "react";
import { useAcao, useApp } from "../estado/contexto";
import { efetivaDe, normalizar, useAparencia, type Aparencia, type ArquivoAparencia } from "../estado/aparencia";
import { tr } from "../i18n";
import { avisar } from "../util/notificar";
import { Avatar } from "./Avatar";
import { EditorAparencia } from "./EditorAparencia";
import { ErroNoCampo } from "./Basicos";
import { FotoRecorte } from "./FotoRecorte";
import { Icone } from "./Icone";
import { Modal } from "./Modal";
import { useEscolherImagem } from "./EscolherImagem";

type Aba = "usuario" | "sistema";

export function PerfilAparencia({ aberto, aoFechar }: { aberto: boolean; aoFechar: () => void }) {
  const { nucleo, perfil, recarregarPerfil, simulado } = useApp();
  const { arquivo, salvar, previa } = useAparencia();
  const { rodar, ocupado } = useAcao();
  const { escolher, seletor } = useEscolherImagem();
  const [aba, setAba] = useState<Aba>("usuario");
  const [nome, setNome] = useState("");
  const [erroNome, setErroNome] = useState<string | null>(null);
  const [rascunho, setRascunho] = useState<ArquivoAparencia>(arquivo);
  const [recortar, setRecortar] = useState<string | null>(null);

  // abre sempre com o que está salvo
  useEffect(() => {
    if (!aberto) return;
    setNome(perfil?.nome ?? "");
    setErroNome(null);
    setRascunho(arquivo);
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [aberto]);

  const id = perfil?.id ?? "";
  const usuario = rascunho.usuarios[id] ?? { usar_sistema: true, aparencia: rascunho.sistema };

  // prévia ao vivo do que está sendo editado
  useEffect(() => {
    if (!aberto) return;
    previa(aba === "sistema" || usuario.usar_sistema ? rascunho.sistema : usuario.aparencia);
  }, [aberto, aba, rascunho, usuario.usar_sistema, usuario.aparencia, previa]);

  function fechar() {
    previa(null);
    aoFechar();
  }

  const mudarSistema = (a: Aparencia) => setRascunho((r) => ({ ...r, sistema: a }));
  const mudarUsuario = (parcial: Partial<{ usar_sistema: boolean; aparencia: Aparencia }>) =>
    setRascunho((r) => ({
      ...r,
      usuarios: { ...r.usuarios, [id]: { ...(r.usuarios[id] ?? { usar_sistema: true, aparencia: normalizar(r.sistema) }), ...parcial } },
    }));

  async function escolherFoto() {
    const img = await escolher();
    if (!img) return;
    const preparada = simulado || img.startsWith("data:") ? img : await rodar(() => nucleo.prepararFoto(img), { titulo: tr("Foto não usada") });
    if (preparada) setRecortar(preparada);
  }

  async function salvarTudo() {
    const n = nome.trim();
    if (!n) {
      setErroNome(tr("Escreva um nome."));
      setAba("usuario");
      return;
    }
    if (perfil && n !== perfil.nome) {
      let falha: string | null = null;
      const ok = await rodar(
        () =>
          nucleo.renomearPerfil(n).catch((e: unknown) => {
            falha = String(e);
            throw e;
          }),
        { inline: true },
      );
      if (!ok) {
        setErroNome(falha);
        setAba("usuario");
        return;
      }
      await recarregarPerfil();
    }
    const idiomaAntes = efetivaDe(arquivo, id).idioma;
    const ok = await rodar(async () => {
      await salvar(rascunho);
      return true;
    }, { titulo: tr("Aparência não salva") });
    if (!ok) return;
    avisar.sucesso(tr("Tudo salvo"), idiomaAntes !== efetivaDe(rascunho, id).idioma ? tr("O idioma novo já está valendo.") : tr("Perfil e aparência atualizados."));
    aoFechar();
  }

  return (
    <>
      <Modal titulo={tr("Perfil e aparência")} aberto={aberto && !recortar} aoFechar={fechar} largura="larga">
        {seletor}
        <div className="abas" role="tablist" aria-label={tr("Perfil e aparência")}>
          <button type="button" role="tab" aria-selected={aba === "usuario"} className="abas__aba" onClick={() => setAba("usuario")}>
            <Icone nome="usuario" tamanho={16} /> {tr("Usuário")}
          </button>
          <button type="button" role="tab" aria-selected={aba === "sistema"} className="abas__aba" onClick={() => setAba("sistema")}>
            <Icone nome="sistema" tamanho={16} /> {tr("Sistema")}
          </button>
        </div>

        {aba === "usuario" && perfil && (
          <div className="perfil-edicao" role="tabpanel">
            <div className="perfil-edicao__topo">
              <Avatar nome={nome || perfil.nome} foto={perfil.avatar} className="perfil__avatar perfil__avatar--grande" />
              <div className="perfil-edicao__botoes">
                <button type="button" className="botao botao--contorno botao--pequeno" onClick={() => void escolherFoto()} disabled={ocupado}>
                  <Icone nome="imagem" tamanho={16} /> {perfil.avatar ? tr("Trocar foto") : tr("Escolher foto")}
                </button>
                {perfil.avatar_original && (
                  <button type="button" className="botao botao--fantasma botao--pequeno" onClick={() => setRecortar(perfil.avatar_original)}>
                    <Icone nome="recortar" tamanho={16} /> {tr("Ajustar recorte")}
                  </button>
                )}
                <span className="texto-suave texto-mini">{tr("Imagem ou GIF, até 10 MB. Dá para mover, dar zoom e girar.")}</span>
              </div>
              <div className="campo perfil-edicao__nome">
                <label className="campo__rotulo" htmlFor="perfil-nome">
                  {tr("Nome")}
                </label>
                <input
                  id="perfil-nome"
                  className={`entrada${erroNome ? " entrada--erro" : ""}`}
                  value={nome}
                  maxLength={40}
                  aria-invalid={!!erroNome}
                  aria-describedby={erroNome ? "erro-nome" : undefined}
                  onChange={(e) => {
                    setNome(e.target.value);
                    setErroNome(null);
                  }}
                  onKeyDown={(e) => e.key === "Enter" && void salvarTudo()}
                />
                <ErroNoCampo texto={erroNome} id="erro-nome" />
                <span className="texto-suave texto-mini">{tr("É o nome que os amigos veem na sala.")}</span>
              </div>
            </div>

            <label className="chave-aparencia">
              <input
                type="checkbox"
                checked={usuario.usar_sistema}
                onChange={(e) => mudarUsuario({ usar_sistema: e.target.checked, aparencia: usuario.aparencia })}
              />
              <span className="chave-aparencia__trilho" aria-hidden="true" />
              <span>
                <span className="negrito">{tr("Usar a aparência do sistema")}</span>
                <span className="texto-suave texto-mini chave-aparencia__ajuda">
                  {tr("Desligue para ter cores, fundo e idioma só seus neste perfil.")}
                </span>
              </span>
            </label>
            {!usuario.usar_sistema && <EditorAparencia id="usuario" valor={usuario.aparencia} aoMudar={(a) => mudarUsuario({ aparencia: a })} />}
          </div>
        )}

        {aba === "sistema" && (
          <div role="tabpanel">
            <p className="texto-suave texto-pequeno">{tr("Vale para todos os perfis deste PC que usam a aparência do sistema.")}</p>
            <EditorAparencia id="sistema" valor={rascunho.sistema} aoMudar={mudarSistema} />
          </div>
        )}

        <div className="linha-botoes linha-botoes--fim modal__rodape">
          <button type="button" className="botao botao--fantasma" onClick={fechar}>
            {tr("Cancelar")}
          </button>
          <button type="button" className="botao botao--laranja" onClick={() => void salvarTudo()} disabled={ocupado}>
            {tr("Salvar")}
          </button>
        </div>
      </Modal>
      <FotoRecorte
        original={recortar}
        aoFechar={() => setRecortar(null)}
        aoSalvar={() => {
          setRecortar(null);
          void recarregarPerfil();
        }}
      />
    </>
  );
}
