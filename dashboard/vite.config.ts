import { sveltekit } from '@sveltejs/kit/vite';
import { defineConfig, loadEnv } from 'vite';

export default defineConfig(({ mode }) => {
  const env = loadEnv(mode, process.cwd(), '');
  return {
    plugins: [sveltekit()],
    server: {
      proxy: { '/api': { target: env.API_PROXY || 'http://localhost:8787', changeOrigin: true } }
    }
  };
});
