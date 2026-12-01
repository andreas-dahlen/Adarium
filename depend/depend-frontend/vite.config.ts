import solid from '@solidjs/vite-plugin'
import { defineConfig } from 'vite'
import path from 'node:path'

const projectRoot = path.resolve(import.meta.dirname)

const fromRoot = (relativePath: string) =>
  path.resolve(projectRoot, relativePath)

export default defineConfig({
  base: './',

  devtools: {
    apply: 'serve',
  },

  plugins: [solid()],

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
      '@app': fromRoot('src/app'),
    }
  }
})