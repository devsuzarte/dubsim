// Atualização automática: ao abrir o app, procura uma versão nova nas releases do
// GitHub (latest.json assinado). Se houver, mostra um toast com o botão "Atualizar";
// o download é verificado pela assinatura e o instalador roda em modo passivo,
// mantendo a pasta escolhida na instalação. Só roda dentro do app (Tauri) e fora do modo dev.
import { toast } from "sonner";
import { tr } from "../i18n";

const ID_TOAST = "atualizacao";

function dentroDoTauri(): boolean {
  return typeof window !== "undefined" && "__TAURI_INTERNALS__" in window;
}

export async function verificarAtualizacao(): Promise<void> {
  if (!dentroDoTauri() || import.meta.env.DEV) return;
  try {
    const { check } = await import("@tauri-apps/plugin-updater");
    const atualizacao = await check();
    if (!atualizacao) return;
    toast.info(tr("Nova versão disponível"), {
      id: ID_TOAST,
      description: `${tr("Versão")} ${atualizacao.version}`,
      duration: Infinity,
      action: {
        label: tr("Atualizar"),
        onClick: () => {
          void instalar(atualizacao);
        },
      },
    });
  } catch (e) {
    // sem internet ou GitHub fora do ar: o app segue normalmente
    console.warn("[atualizacao]", e);
  }
}

type Atualizacao = NonNullable<Awaited<ReturnType<typeof import("@tauri-apps/plugin-updater").check>>>;

async function instalar(atualizacao: Atualizacao): Promise<void> {
  let total = 0;
  let baixado = 0;
  toast.loading(tr("Baixando atualização…"), { id: ID_TOAST, duration: Infinity });
  try {
    await atualizacao.downloadAndInstall((evento) => {
      if (evento.event === "Started") total = evento.data.contentLength ?? 0;
      if (evento.event === "Progress") {
        baixado += evento.data.chunkLength;
        if (total > 0) {
          const pct = Math.round((baixado / total) * 100);
          toast.loading(`${tr("Baixando atualização…")} ${pct}%`, { id: ID_TOAST, duration: Infinity });
        }
      }
    });
    toast.success(tr("Atualização instalada. Reiniciando…"), { id: ID_TOAST });
    const { relaunch } = await import("@tauri-apps/plugin-process");
    await relaunch();
  } catch (e) {
    toast.error(tr("Não foi possível atualizar"), {
      id: ID_TOAST,
      description: String(e),
      duration: 6000,
    });
  }
}
