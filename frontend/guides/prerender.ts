/** Desenha as páginas do React no build, com o catálogo capturado: o que o Google e quem está sem JavaScript recebem. */
import { mkdtempSync, mkdirSync, rmSync } from 'node:fs'
import { join } from 'node:path'
import { pathToFileURL } from 'node:url'
import react from '@vitejs/plugin-react'
import { build, type Rollup } from 'vite'
import type { CatalogResponse } from '../src/api/dto.ts'
import { guideLinksPlugin } from './links.ts'

type Prerender = (path: string, catalog: CatalogResponse) => Promise<string>

const root = join(import.meta.dirname, '..')

/** Compila `src/prerender.tsx` para o Node, com as mesmas variáveis `VITE_` do build em curso, e devolve a função. */
export async function loadPrerender(mode: string): Promise<Prerender> {
  // Dentro de node_modules, para o Node achar o React; uma pasta por build, porque dois podem rodar juntos.
  const cache = join(root, 'node_modules/.cache')
  mkdirSync(cache, { recursive: true })
  const outDir = mkdtempSync(join(cache, 'montae-html-'))
  try {
    await build({
      configFile: false,
      root,
      mode,
      logLevel: 'warn',
      plugins: [react(), guideLinksPlugin()],
      build: { ssr: 'src/prerender.tsx', outDir, copyPublicDir: false, minify: false, rollupOptions: { output: { entryFileNames: 'prerender.mjs', codeSplitting: false } } },
    })
    const { prerender } = (await import(pathToFileURL(join(outDir, 'prerender.mjs')).href)) as { prerender: Prerender }
    return prerender
  } finally {
    rmSync(outDir, { recursive: true, force: true })
  }
}

/** CSS e módulos que o navegador só pediria depois de abrir o app, na ordem em que o Vite os carrega. */
export function pageAssets(bundle: Rollup.OutputBundle, modules: string[]): { css: string[]; scripts: string[] } {
  const chunks = Object.values(bundle).filter((output) => output.type === 'chunk')
  const css = new Set<string>()
  const scripts = new Set<string>()
  const seen = new Set<string>()
  const visit = (chunk: Rollup.OutputChunk, found: (chunk: Rollup.OutputChunk) => void) => {
    if (seen.has(chunk.fileName)) return
    seen.add(chunk.fileName)
    for (const name of chunk.imports) {
      const next = bundle[name]
      if (next?.type === 'chunk') visit(next, found)
    }
    found(chunk)
  }
  // O que o index.html já carrega fica marcado como visto.
  for (const chunk of chunks) if (chunk.isEntry) visit(chunk, () => {})
  for (const module of modules) {
    const file = join(root, 'src', `${module}.tsx`)
    const chunk = chunks.find((candidate) => candidate.facadeModuleId === file)
    if (!chunk) throw new Error(`o build não tem um arquivo para src/${module}.tsx`)
    visit(chunk, ({ fileName, viteMetadata }) => {
      scripts.add(`/${fileName}`)
      for (const name of viteMetadata?.importedCss ?? []) css.add(`/${name}`)
    })
  }
  return { css: [...css], scripts: [...scripts] }
}
