import { readFileSync } from 'node:fs'
import { join } from 'node:path'
import { describe, expect, it } from 'vitest'
import { DEFAULT_SITE_URL, appPages, guidePages, renderAppPage, renderGuide, renderRobots, renderSitemap, resolveSiteUrl, type GuidesData } from '../guides/render.ts'

const root = join(import.meta.dirname, '..')
const read = <T>(path: string): T => JSON.parse(readFileSync(join(root, path), 'utf8')) as T
const data = read<GuidesData>('guides/guides.json')
const catalog = read<{ prices: { id: string; component_id: string; price_cents: number; pix_price_cents?: number | null; store: string; observed_at: string }[] }>('../data/catalog.json')
const siteUrl = 'https://exemplo.test'
const pages = guidePages(data)

describe('páginas de busca', () => {
  it('existem só para valores com montagem própria', () => {
    expect(pages.map((page) => page.slug)).toEqual(['pc-ate-2000-reais', 'pc-ate-2500-reais', 'pc-ate-3000-reais', 'pc-ate-4000-reais', 'pc-ate-6000-reais', 'pc-ate-8000-reais'])
    const builds = data.budgets.map(({ build }) => build.parts.map((part) => part.id).join('|'))
    expect(new Set(builds).size).toBe(builds.length)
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
    expect(page.querySelector('meta[property="og:image"]')?.getAttribute('content')).toBe(`${siteUrl}/og.png`)
    expect(page.querySelectorAll('h1')).toHaveLength(1)
    expect(page.querySelector('time')?.textContent).toMatch(/^\d{2}\/\d{2}\/\d{4}$/)
    expect(page.querySelector('a.cta')?.getAttribute('href')).toMatch(/^\/montar\/orcamento\?orcamento=\d+$/)
    const offers = [...page.querySelectorAll('.parts a.store')]
    expect(offers).toHaveLength(guide.build.parts.length)
    for (const offer of offers) {
      expect(offer.getAttribute('href')).toMatch(/^\/r\//)
      expect(offer.getAttribute('rel')).toBe('sponsored noopener')
    }
    expect(page.querySelector('script')).toBeNull()
  })

  it('com VITE_API_BASE, os botões de loja vão direto à API, inclusive com barra no final', () => {
    const [guide] = pages
    if (!guide) throw new Error('sem guias')
    for (const apiBase of ['https://api.exemplo.test', 'https://api.exemplo.test/']) {
      const page = new DOMParser().parseFromString(renderGuide(guide, pages, { siteUrl, cssHref: '/assets/g.css', apiBase }), 'text/html')
      expect([...page.querySelectorAll('.parts a.store')].map((offer) => offer.getAttribute('href'))).toEqual(guide.build.parts.map((part) => `https://api.exemplo.test/r/${part.priceId}`))
      expect(page.querySelector('a.cta')?.getAttribute('href')).toMatch(/^\/montar\/orcamento/)
    }
  })

  it('sitemap lista as páginas e robots.txt bloqueia /r/', () => {
    const sitemap = renderSitemap(pages, appPages(data), siteUrl)
    for (const page of pages) expect(sitemap).toContain(`<loc>${siteUrl}/${page.slug}</loc>`)
    expect(renderRobots(siteUrl)).toContain('Disallow: /r/')
    expect(renderRobots(siteUrl)).toContain(`Sitemap: ${siteUrl}/sitemap.xml`)
  })
})

describe('páginas do app com título próprio', () => {
  const index = readFileSync(join(root, 'index.html'), 'utf8')
  const apps = appPages(data)

  // Falhou? O catálogo mudou: rode `bash scripts/capture-guides.sh`.
  it('há uma por peça do catálogo, com título e endereço únicos', () => {
    const ids = read<{ components: { id: string }[] }>('../data/catalog.json').components.map(({ id }) => `/catalogo/${id}`)
    expect(apps.map((page) => page.path)).toEqual(expect.arrayContaining(ids))
    expect(new Set(apps.map((page) => page.title)).size).toBe(apps.length)
  })

  it('troca só os metadados e mantém o app', () => {
    const part = apps.find((page) => page.path.endsWith('cpu-amd-ryzen-5-5500'))
    if (!part) throw new Error('peça ausente')
    const page = new DOMParser().parseFromString(renderAppPage(index, part, siteUrl), 'text/html')
    expect(page.title).toBe('Ryzen 5 5500: preço e ficha · Montaê')
    expect(page.querySelector('link[rel="canonical"]')?.getAttribute('href')).toBe(`${siteUrl}/catalogo/cpu-amd-ryzen-5-5500`)
    expect(page.querySelector('meta[name="description"]')?.getAttribute('content')).toContain('Ryzen 5 5500')
    expect(page.querySelector('#root')).toBeTruthy()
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
    expect(html).toContain('content="__SITE_URL__/og.png"')
    expect(html).not.toMatch(/https?:\/\//)
  })
})
