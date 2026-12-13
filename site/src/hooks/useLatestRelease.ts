import { useEffect, useState } from 'react';
import { API_LATEST, RELEASES_URL } from '../config';

export type Release = {
  /** Link direto para o instalador .exe ou, sem release, para a página de releases. */
  href: string;
  version: string | null;
  sizeMb: number | null;
  date: string | null;
  status: 'carregando' | 'pronto' | 'sem-release';
};

const INICIAL: Release = { href: RELEASES_URL, version: null, sizeMb: null, date: null, status: 'carregando' };

type Asset = { name: string; browser_download_url: string; size: number };

/** Escolhe o instalador do Windows: primeiro o setup NSIS, depois MSI, depois qualquer .exe. */
function escolherInstalador(assets: Asset[]): Asset | undefined {
  const por = (re: RegExp) => assets.find(a => re.test(a.name));
  return por(/x64[-_]setup\.exe$/i) ?? por(/setup\.exe$/i) ?? por(/\.msi$/i) ?? por(/\.exe$/i);
}

let cache: Promise<Release> | null = null;

function buscar(): Promise<Release> {
  cache ??= fetch(API_LATEST, { headers: { Accept: 'application/vnd.github+json' } })
    .then(async r => {
      if (!r.ok) return { ...INICIAL, status: 'sem-release' } as Release;
      const dados = await r.json();
      const asset = escolherInstalador(dados.assets ?? []);
      return {
        href: asset?.browser_download_url ?? dados.html_url ?? RELEASES_URL,
        version: dados.tag_name ?? null,
        sizeMb: asset ? Math.round((asset.size / 1048576) * 10) / 10 : null,
        date: dados.published_at
          ? new Date(dados.published_at).toLocaleDateString('pt-BR', { day: '2-digit', month: 'short', year: 'numeric' })
          : null,
        status: 'pronto'
      } as Release;
    })
    .catch(() => ({ ...INICIAL, status: 'sem-release' }) as Release);
  return cache;
}

export function useLatestRelease(): Release {
  const [rel, setRel] = useState<Release>(INICIAL);
  useEffect(() => {
    let vivo = true;
    buscar().then(r => vivo && setRel(r));
    return () => {
      vivo = false;
    };
  }, []);
  return rel;
}
