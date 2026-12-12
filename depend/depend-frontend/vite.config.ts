import solid from '@solidjs/vite-plugin'
import { defineConfig } from 'vite'
import path from 'node:path'

const projectRoot = path.resolve(import.meta.dirname)

const fromRoot = (relativePath: string) =>
  path.resolve(projectRoot, relativePath)

// Set by `just dev-frontend` to the port `just dev-api` serves on. Unset: no
// proxy, so `/api` isn't reachable from the dev server.
const apiPort = process.env.DEPEND_API_PORT

export default defineConfig({
  base: './',

  devtools: {
    apply: 'serve',
  },

  plugins: [solid()],

  server: {
    proxy: apiPort
      ? {
          '/api': {
            // config-server binds 127.0.0.1 only; `localhost` may resolve to ::1.
            target: `http://127.0.0.1:${apiPort}`,
            // Forward the server's own Host, not the dev server's.
            changeOrigin: true,
          },
        }
      : undefined,
  },

  build: {
    outDir: '../staging',
    // outDir is outside the Vite root, so Vite won't empty it unless told to.
    // Without this, stale hashed assets accumulate and get packaged.
    emptyOutDir: true,
    target: 'es2022',
    minify: true,
  },
  resolve: {
    alias: {
      '@api': fromRoot('src/api'),
      '@generated': fromRoot('src/types/api/generated'),
      '@stores': fromRoot('src/stores'),
      '@workspace': fromRoot('src/workspace'),
      '@test': fromRoot('src/test'),
    }
  }
})