import { readFileSync } from 'node:fs'
import { join } from 'node:path'
import type { Plugin } from 'vite'
import { goatcounterUrl } from '../src/lib/goatcounter.ts'
import { UNLISTED_PAGES, appPages, renderAppPage, renderGuide, renderNotFound, renderRobots, renderSitemap, resolveSiteUrl, searchPages, type GuidesData } from './render.ts'

const here = import.meta.dirname
const FONT = join(here, '../node_modules/@fontsource-variable/archivo/files/archivo-latin-wdth-normal.woff2')

/** Preenche a URL pública do index.html e, no build, emite as páginas de busca, uma por rota do app, a 404, o sitemap e o robots.txt. */
export function guidesPlugin(env: Record<string, string>): Plugin {
  const siteUrl = resolveSiteUrl(env['VITE_SITE_URL'])
  const countUrl = goatcounterUrl(env['VITE_GOATCOUNTER'])
  return {
    name: 'montae-guides',
    // Depois do Vite, para o index.html final já estar no pacote.
    enforce: 'post',
    transformIndexHtml: { order: 'pre', handler: (html) => html.replaceAll('__SITE_URL__', siteUrl) },
    generateBundle(_, bundle) {
      const data = JSON.parse(readFileSync(join(here, 'guides.json'), 'utf8')) as GuidesData
      const font = this.getFileName(this.emitFile({ type: 'asset', name: 'archivo.woff2', source: readFileSync(FONT) }))
      const face = `@font-face{font-family:'Archivo Variable';font-weight:100 900;font-stretch:62% 125%;font-display:swap;src:url(/${font}) format('woff2')}\n`
      const css = face + ['../src/styles/tokens.css', 'guides.css'].map((file) => readFileSync(join(here, file), 'utf8')).join('\n')
      const cssHref = `/${this.getFileName(this.emitFile({ type: 'asset', name: 'guides.css', source: css }))}`
      const pages = searchPages(data)
      const apps = appPages(data)
      const index = bundle['index.html']
      if (index?.type !== 'asset') throw new Error('index.html não foi gerado')
      const html = String(index.source)
      const files: [string, string][] = [
        ...pages.map((page): [string, string] => [`${page.slug}.html`, renderGuide(page, pages, { siteUrl, cssHref, apiBase: env['VITE_API_BASE'], countUrl })]),
        ...[...apps, ...UNLISTED_PAGES].map((page): [string, string] => [`${page.path.slice(1)}.html`, renderAppPage(html, page, siteUrl)]),
        ['404.html', renderNotFound(html, pages, { siteUrl, cssHref })],
        ['sitemap.xml', renderSitemap(pages, apps, siteUrl)],
        ['robots.txt', renderRobots(siteUrl)],
      ]
      for (const [fileName, source] of files) this.emitFile({ type: 'asset', fileName, source })
    },
  }
}
