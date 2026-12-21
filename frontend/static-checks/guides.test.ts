import { readFileSync } from 'node:fs'
import { join } from 'node:path'
import { describe, expect, it } from 'vitest'
import { guidePages, renderGuide, renderRobots, renderSitemap, type GuidesData } from '../guides/render.ts'

const root = join(import.meta.dirname, '..')
const read = <T>(path: string): T => JSON.parse(readFileSync(join(root, path), 'utf8')) as T
const data = read<GuidesData>('guides/guides.json')
const catalog = read<{ prices: { id: string; component_id: string; price_cents: number; store: string; observed_at: string }[] }>('../data/catalog.json')
const siteUrl = 'https://montae.site'
const pages = guidePages(data)
const html = (index: number, analytics?: { src: string; websiteId: string }) => {
  const page = pages[index]
  if (!page) throw new Error('página ausente')
  return new DOMParser().parseFromString(renderGuide(page, pages, { siteUrl, cssHref: '/assets/g.css', analytics }), 'text/html')
}

describe('páginas de busca', () => {
  it('cobre os quatro orçamentos e Xeon', () => {
    expect(pages.map((page) => page.slug)).toEqual(['pc-ate-2000-reais', 'pc-ate-3000-reais', 'pc-ate-4000-reais', 'pc-ate-5000-reais', 'pc-com-xeon'])
  })

  // Falhou? O catálogo mudou: rode `bash scripts/capture-guides.sh`.
  it('os preços são os do catálogo e somam o total', () => {
    const builds = [data.cheapest, data.xeon.build, ...data.budgets.map((guide) => guide.build)].filter((build) => build !== null)
    for (const build of builds) {
      for (const part of build.parts) {
        const price = catalog.prices.find((candidate) => candidate.id === part.priceId)
        expect(price).toMatchObject({ component_id: part.id, price_cents: part.priceCents, store: part.store })
        expect(Date.parse(price?.observed_at ?? '')).toBe(Date.parse(part.observedAt))
      }
      expect(build.parts.reduce((sum, part) => sum + part.priceCents, 0)).toBe(build.totalCents)
    }
  })

  it.each(pages.map((page, index) => [page.slug, index] as const))('%s tem metadados, data, bancada e links patrocinados', (slug, index) => {
    const page = html(index)
    const url = `${siteUrl}/${slug}`
    expect(page.title).toContain('Montaê')
    expect(page.querySelector('meta[name="description"]')?.getAttribute('content')?.length).toBeGreaterThan(50)
    expect(page.querySelector('link[rel="canonical"]')?.getAttribute('href')).toBe(url)
    expect(page.querySelector('meta[property="og:url"]')?.getAttribute('content')).toBe(url)
    expect(page.querySelectorAll('h1')).toHaveLength(1)
    expect(page.querySelector('time')?.textContent).toMatch(/^\d{2}\/\d{2}\/\d{4}$/)
    expect(page.querySelector('a.cta')?.getAttribute('href')).toMatch(/^\/montar\/orcamento\?orcamento=\d+&pecas=/)
    const offers = [...page.querySelectorAll('.parts a')]
    expect(offers.length).toBeGreaterThanOrEqual(7)
    for (const offer of offers) {
      expect(offer.getAttribute('href')).toMatch(/^\/r\//)
      expect(offer.getAttribute('rel')).toBe('sponsored noopener')
    }
    expect(page.querySelector('script')).toBeNull()
  })

  it('orçamento sem recomendação diz isso em vez de sugerir que cabe', () => {
    data.budgets.forEach((guide, index) => {
      if (guide.build === null) expect(html(index).querySelector('main p')?.textContent).toContain('não recomenda nenhuma montagem completa')
    })
  })

  it('o script de analytics só entra quando configurado', () => {
    expect(html(0, { src: '/stats/script.js', websiteId: 'x' }).querySelector('script')?.getAttribute('data-website-id')).toBe('x')
  })

  it('sitemap lista as páginas e robots.txt bloqueia /r/', () => {
    const sitemap = renderSitemap(pages, siteUrl)
    for (const page of pages) expect(sitemap).toContain(`<loc>${siteUrl}/${page.slug}</loc>`)
    expect(renderRobots(siteUrl)).toContain('Disallow: /r/')
  })
})
