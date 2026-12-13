import { defineConfig } from 'vite';
import react from '@vitejs/plugin-react';

// base relativa: funciona em https://<usuario>.github.io/dubsim/ e em domínio próprio.
export default defineConfig({
  base: './',
  plugins: [react()]
});
