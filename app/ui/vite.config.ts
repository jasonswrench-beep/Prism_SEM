import { defineConfig } from 'vite';
import react from '@vitejs/plugin-react';

// To work on the screens in a browser, build them and run the development server, which serves them beside the engine:
//   npm run build && cargo run --release -p prism-sem-app --example serve
export default defineConfig({
  base: './',
  plugins: [react()],
  build: { outDir: 'dist', sourcemap: false },
  server: { port: 5327 },
});
