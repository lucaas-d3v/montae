import { readFileSync } from 'node:fs'
import { join } from 'node:path'
import type { Plugin } from 'vite'
import { searchPages, type GuidesData } from './render.ts'

export function readGuides(): GuidesData {
  return JSON.parse(readFileSync(join(import.meta.dirname, 'guides.json'), 'utf8')) as GuidesData
}

/** `virtual:montae-guias`: só o endereço, o nome e as peças de cada guia, para o app não carregar o guides.json inteiro. */
export function guideLinksPlugin(): Plugin {
  const id = 'virtual:montae-guias'
  return {
    name: 'montae-guide-links',
    resolveId: (source) => (source === id ? `\0${id}` : null),
    load(source) {
      if (source !== `\0${id}`) return null
      const links = searchPages(readGuides()).map(({ slug, label, group, parts }) => ({ path: `/${slug}`, label, group, parts }))
      return `export default ${JSON.stringify(links)}`
    },
  }
}
