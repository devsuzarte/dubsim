# Site do DUBSIM

Landing page publicada no GitHub Pages pelo workflow `.github/workflows/site.yml`.

- `npm install` e `npm run dev` para rodar local; `npm run build` gera `dist/`.
- O botão "Baixar para Windows" busca o último release de `devsuzarte/dubsim` na API do GitHub e aponta direto para o instalador (`*-setup.exe`, depois `.msi`). Sem release publicado, ele leva para a página de releases.
- Stack: React + Vite, GSAP (ScrollTrigger, ScrollSmoother, SplitText) e componentes do [React Bits](https://reactbits.dev) em `src/reactbits/` (licença em `src/reactbits/LICENSE.md`).
- Respeita `prefers-reduced-motion`: sem rolagem suave nem animações pesadas.
