import { readFileSync } from 'node:fs'
import { join } from 'node:path'
import type { Plugin } from 'vite'
import { guidePages, renderGuide, renderRobots, renderSitemap, resolveSiteUrl, type GuidesData } from './render.ts'

const here = import.meta.dirname

/** Preenche a URL pública do index.html e, no build, emite as páginas de busca, o sitemap e o robots.txt. */
export function guidesPlugin(env: Record<string, string>): Plugin {
  const siteUrl = resolveSiteUrl(env['VITE_SITE_URL'])
  return {
    name: 'montae-guides',
    transformIndexHtml: { order: 'pre', handler: (html) => html.replaceAll('__SITE_URL__', siteUrl) },
    generateBundle() {
      const data = JSON.parse(readFileSync(join(here, 'guides.json'), 'utf8')) as GuidesData
      const css = ['../src/styles/tokens.css', 'guides.css'].map((file) => readFileSync(join(here, file), 'utf8')).join('\n')
      const cssHref = `/${this.getFileName(this.emitFile({ type: 'asset', name: 'guides.css', source: css }))}`
      const pages = guidePages(data)
      const files: [string, string][] = [
        ...pages.map((page): [string, string] => [`${page.slug}.html`, renderGuide(page, pages, { siteUrl, cssHref })]),
        ['sitemap.xml', renderSitemap(pages, siteUrl)],
        ['robots.txt', renderRobots(siteUrl)],
      ]
      for (const [fileName, source] of files) this.emitFile({ type: 'asset', fileName, source })
    },
  }
}
