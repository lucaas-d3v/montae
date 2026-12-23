import { readFileSync } from 'node:fs'
import { join } from 'node:path'
import type { Plugin } from 'vite'
import type { CatalogResponse } from '../src/api/dto.ts'
import { goatcounterUrl } from '../src/lib/goatcounter.ts'
import { readGuides } from './links.ts'
import { loadPrerender, pageAssets } from './prerender.ts'
import { GUIDE_INDEX, HOME, UNLISTED_PAGES, appPages, renderAppPage, renderGuide, renderGuideIndex, renderNotFound, renderRobots, renderSitemap, renderWakeScript, resolveSiteUrl, WAKE_SCRIPT, searchPages, withContent, type AppPage } from './render.ts'

const here = import.meta.dirname
const FONT = join(here, '../node_modules/@fontsource-variable/archivo/files/archivo-latin-wdth-normal.woff2')
/** A resposta do motor para o catálogo do repositório, capturada por `scripts/capture-fixtures.sh`. */
const CATALOG = join(here, '../src/test/fixtures/catalog.json')

/** Preenche a URL pública do index.html e, no build, emite as páginas de busca, uma por rota do app, a 404, o sitemap e o robots.txt. */
export function guidesPlugin(env: Record<string, string>): Plugin {
  const siteUrl = resolveSiteUrl(env['VITE_SITE_URL'])
  const countUrl = goatcounterUrl(env['VITE_GOATCOUNTER'])
  let mode = 'production'
  return {
    name: 'montae-guides',
    // Depois do Vite, para o index.html final já estar no pacote.
    enforce: 'post',
    configResolved: (config) => {
      mode = config.mode
    },
    transformIndexHtml: { order: 'pre', handler: (html) => html.replaceAll('__SITE_URL__', siteUrl) },
    async generateBundle(_, bundle) {
      const data = readGuides()
      const catalog = JSON.parse(readFileSync(CATALOG, 'utf8')) as CatalogResponse
      const font = this.getFileName(this.emitFile({ type: 'asset', name: 'archivo.woff2', source: readFileSync(FONT) }))
      const face = `@font-face{font-family:'Archivo Variable';font-weight:100 900;font-stretch:62% 125%;font-display:swap;src:url(/${font}) format('woff2')}\n`
      const css = face + ['../src/styles/tokens.css', 'guides.css'].map((file) => readFileSync(join(here, file), 'utf8')).join('\n')
      const cssHref = `/${this.getFileName(this.emitFile({ type: 'asset', name: 'guides.css', source: css }))}`
      const pages = searchPages(data)
      const apps = appPages(data, catalog)
      const index = bundle['index.html']
      if (index?.type !== 'asset') throw new Error('index.html não foi gerado')
      const html = String(index.source)

      const prerender = await loadPrerender(mode)
      const filled = async (source: string, page: Pick<AppPage, 'path' | 'trail' | 'modules'>) =>
        withContent(source, page, { html: await prerender(page.path, catalog), ...pageAssets(bundle, page.modules ?? []) }, siteUrl)
      const appFiles: [string, string][] = []
      for (const page of apps) appFiles.push([`${page.path.slice(1)}.html`, await filled(renderAppPage(html, page, siteUrl), page)])

      const options = { siteUrl, cssHref, apiBase: env['VITE_API_BASE'], countUrl }
      const files: [string, string][] = [
        ...pages.map((page): [string, string] => [`${page.slug}.html`, renderGuide(page, pages, options)]),
        [`${GUIDE_INDEX.path.slice(1)}.html`, renderGuideIndex(pages, options)],
        ...appFiles,
        // A lista depende da URL e os endereços antigos só redirecionam: ficam com #root vazio.
        ...UNLISTED_PAGES.map((page): [string, string] => [`${page.path.slice(1)}.html`, renderAppPage(html, page, siteUrl)]),
        ['404.html', renderNotFound(html, pages, { siteUrl, cssHref })],
        ['sitemap.xml', renderSitemap(pages, apps, siteUrl)],
        ['robots.txt', renderRobots(siteUrl)],
        ...(options.apiBase ? [[WAKE_SCRIPT, renderWakeScript(options.apiBase)] as [string, string]] : []),
      ]
      for (const [fileName, source] of files) this.emitFile({ type: 'asset', fileName, source })
      index.source = await filled(html, HOME)
    },
  }
}
