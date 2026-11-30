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