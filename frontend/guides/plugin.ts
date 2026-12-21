import { readFileSync } from 'node:fs'
import { join } from 'node:path'
import type { Plugin } from 'vite'
import { guidePages, renderGuide, renderRobots, renderSitemap, type GuidesData } from './render.ts'

const here = import.meta.dirname

/** Emite as páginas de busca, o sitemap e o robots.txt no build. */
export function guidesPlugin(env: Record<string, string>): Plugin {
  const siteUrl = (env['VITE_SITE_URL'] || 'https://montae.site').replace(/\/+$/, '')
  const src = env['VITE_ANALYTICS_SRC']
  const websiteId = env['VITE_ANALYTICS_WEBSITE_ID']
  return {
    name: 'montae-guides',
    apply: 'build',
    generateBundle() {
      const data = JSON.parse(readFileSync(join(here, 'guides.json'), 'utf8')) as GuidesData
      const css = ['../src/styles/tokens.css', 'guides.css'].map((file) => readFileSync(join(here, file), 'utf8')).join('\n')
      const cssHref = `/${this.getFileName(this.emitFile({ type: 'asset', name: 'guides.css', source: css }))}`
      const pages = guidePages(data)
      const analytics = src && websiteId ? { src, websiteId } : undefined
      const files: [string, string][] = [
        ...pages.map((page): [string, string] => [`${page.slug}.html`, renderGuide(page, pages, { siteUrl, cssHref, analytics })]),
        ['sitemap.xml', renderSitemap(pages, siteUrl)],
        ['robots.txt', renderRobots(siteUrl)],
      ]
      for (const [fileName, source] of files) this.emitFile({ type: 'asset', fileName, source })
    },
  }
}
