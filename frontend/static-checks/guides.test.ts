import { readFileSync } from 'node:fs'
import { join } from 'node:path'
import { describe, expect, it } from 'vitest'
import { DEFAULT_SITE_URL, guidePages, renderGuide, renderRobots, renderSitemap, resolveSiteUrl, type GuidesData } from '../guides/render.ts'

const root = join(import.meta.dirname, '..')
const read = <T>(path: string): T => JSON.parse(readFileSync(join(root, path), 'utf8')) as T
const data = read<GuidesData>('guides/guides.json')
const catalog = read<{ prices: { id: string; component_id: string; price_cents: number; pix_price_cents?: number | null; store: string; observed_at: string }[] }>('../data/catalog.json')
const siteUrl = 'https://exemplo.test'
const pages = guidePages(data)

describe('páginas de busca', () => {
  it('existem só para R$ 4.000 e R$ 5.000', () => {
    expect(pages.map((page) => page.slug)).toEqual(['pc-ate-4000-reais', 'pc-ate-5000-reais'])
  })

  // Falhou? O catálogo mudou: rode `bash scripts/capture-guides.sh`.
  it('os preços são os do catálogo, somam o total e cabem no orçamento', () => {
    for (const { build, budgetCents } of data.budgets) {
      for (const part of build.parts) {
        const price = catalog.prices.find((candidate) => candidate.id === part.priceId)
        expect(price).toMatchObject({ component_id: part.id, price_cents: part.priceCents, store: part.store })
        expect(price?.pix_price_cents ?? null).toBe(part.pixPriceCents)
        expect(Date.parse(price?.observed_at ?? '')).toBe(Date.parse(part.observedAt))
      }
      expect(build.parts.reduce((sum, part) => sum + part.priceCents, 0)).toBe(build.totalCents)
      expect(build.totalCents).toBeLessThanOrEqual(budgetCents)
    }
  })

  it.each(pages)('$slug tem metadados na URL configurada, data e links patrocinados', (guide) => {
    const page = new DOMParser().parseFromString(renderGuide(guide, pages, { siteUrl, cssHref: '/assets/g.css' }), 'text/html')
    const url = `${siteUrl}/${guide.slug}`
    expect(page.title).toContain('Montaê')
    expect(page.querySelector('meta[name="description"]')?.getAttribute('content')?.length).toBeGreaterThan(50)
    expect(page.querySelector('link[rel="canonical"]')?.getAttribute('href')).toBe(url)
    expect(page.querySelector('meta[property="og:url"]')?.getAttribute('content')).toBe(url)
    expect(page.querySelector('meta[property="og:image"]')?.getAttribute('content')).toBe(`${siteUrl}/apple-touch-icon.png`)
    expect(page.querySelectorAll('h1')).toHaveLength(1)
    expect(page.querySelector('time')?.textContent).toMatch(/^\d{2}\/\d{2}\/\d{4}$/)
    expect(page.querySelector('a.cta')?.getAttribute('href')).toMatch(/^\/montar\/orcamento\?orcamento=\d+&pecas=/)
    const offers = [...page.querySelectorAll('.parts a')]
    expect(offers).toHaveLength(guide.build.parts.length)
    for (const offer of offers) {
      expect(offer.getAttribute('href')).toMatch(/^\/r\//)
      expect(offer.getAttribute('rel')).toBe('sponsored noopener')
    }
    expect(page.querySelector('script')).toBeNull()
  })

  it('sitemap lista as páginas e robots.txt bloqueia /r/', () => {
    const sitemap = renderSitemap(pages, siteUrl)
    for (const page of pages) expect(sitemap).toContain(`<loc>${siteUrl}/${page.slug}</loc>`)
    expect(renderRobots(siteUrl)).toContain('Disallow: /r/')
    expect(renderRobots(siteUrl)).toContain(`Sitemap: ${siteUrl}/sitemap.xml`)
  })
})

describe('URL pública', () => {
  it('usa o Render por padrão e remove a barra final', () => {
    expect(DEFAULT_SITE_URL).toBe('https://montae.onrender.com')
    expect(resolveSiteUrl(undefined)).toBe(DEFAULT_SITE_URL)
    expect(resolveSiteUrl('')).toBe(DEFAULT_SITE_URL)
    expect(resolveSiteUrl('https://exemplo.test/')).toBe(siteUrl)
  })

  it.each(['exemplo.test', 'ftp://exemplo.test', 'https://exemplo.test/caminho', 'https://exemplo.test/?a=1'])('recusa %s', (value) => {
    expect(() => resolveSiteUrl(value)).toThrow(/VITE_SITE_URL/)
  })

  it('o index.html não fixa domínio', () => {
    const html = readFileSync(join(root, 'index.html'), 'utf8')
    expect(html).toContain('content="__SITE_URL__/apple-touch-icon.png"')
    expect(html).not.toMatch(/https?:\/\//)
  })
})
