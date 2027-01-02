import { execFileSync } from 'node:child_process'
import { existsSync, mkdirSync, mkdtempSync, readFileSync, rmSync } from 'node:fs'
import { join } from 'node:path'
import { afterAll, beforeAll, describe, expect, it } from 'vitest'
import type { CatalogResponse } from '../src/api/dto.ts'
import { formatDateBR } from '../src/lib/dates.ts'
import { formatBRL } from '../src/lib/money.ts'
import { searchQuery } from '../src/lib/storeSearch.ts'
import { GUIDE_INDEX, HOME, UNLISTED_PAGES, appPages, searchPages, type GuidesData } from '../guides/render.ts'

/** Lê o que o build publica, sem executar nenhum script: é o que o Google e quem está sem JavaScript recebem primeiro. */
const root = join(import.meta.dirname, '..')
const read = <T>(path: string): T => JSON.parse(readFileSync(join(root, path), 'utf8')) as T
const data = read<GuidesData>('guides/guides.json')
const snapshot = read<CatalogResponse>('guides/catalog.json')
const siteUrl = 'https://exemplo.test'

const cache = join(root, 'node_modules/.cache')
let dist = ''

beforeAll(() => {
  mkdirSync(cache, { recursive: true })
  dist = mkdtempSync(join(cache, 'montae-dist-'))
  execFileSync(join(root, 'node_modules/.bin/vite'), ['build', '--logLevel', 'error', '--outDir', dist], {
    cwd: root,
    env: { ...process.env, NODE_ENV: 'production', VITE_SITE_URL: siteUrl, VITE_API_BASE: '', VITE_GOATCOUNTER: '' },
  })
}, 180_000)
afterAll(() => rmSync(dist, { recursive: true, force: true }))

const fileOf = (path: string) => join(dist, path === '/' ? 'index.html' : `${path.slice(1)}.html`)
const open = (path: string) => new DOMParser().parseFromString(readFileSync(fileOf(path), 'utf8'), 'text/html')
const text = (element: Element | null | undefined) => (element?.textContent ?? '').replace(/\s+/g, ' ').trim()
const links = (scope: ParentNode) => [...scope.querySelectorAll('a')].map((link) => link.getAttribute('href') ?? '')

interface LinkedData {
  '@context': string
  '@type'?: string
  '@graph'?: Record<string, unknown>[]
  itemListElement?: { '@type': string; position: number; name: string; item: string }[]
}
const linkedData = (page: Document) => [...page.querySelectorAll('script[type="application/ld+json"]')].map((script) => JSON.parse(script.textContent ?? '') as LinkedData)

const app = [HOME, ...appPages(data)].map(({ path }) => path)
const parts = app.filter((path) => path.startsWith('/catalogo/'))
const guides = [GUIDE_INDEX.path, ...searchPages(data).map(({ slug }) => `/${slug}`)]

describe('HTML do build', () => {
  it.each([...app, ...guides])('%s tem um h1, texto e links para outras páginas que existem', (path) => {
    const page = open(path)
    expect(page.querySelectorAll('h1')).toHaveLength(1)
    const main = page.querySelector('main')
    expect(text(main).length).toBeGreaterThan(200)
    const inside = links(main ?? page).filter((href) => href.startsWith('/') && !href.startsWith('/r/'))
    expect(inside.some((href) => href !== path)).toBe(true)
    for (const href of links(page).filter((link) => link.startsWith('/') && !link.startsWith('/r/'))) {
      expect(existsSync(fileOf(new URL(href, siteUrl).pathname)), href).toBe(true)
    }
  })

  it.each([...app, ...guides])('%s respeita a CSP e só usa CSS que existe', (path) => {
    const page = open(path)
    // `default-src 'self'` recusa script e estilo em linha. JSON-LD é dado: o navegador não o executa nem o bloqueia.
    expect(page.querySelectorAll('script:not([src]):not([type="application/ld+json"]), style, [style], [onclick]')).toHaveLength(0)
    const css = [...page.querySelectorAll('link[rel="stylesheet"]')].map((link) => readFileSync(join(dist, link.getAttribute('href') ?? ''), 'utf8')).join('\n')
    const scoped = new Set([...page.querySelectorAll('#root [class]')].flatMap((element) => [...element.classList]).filter((name) => /^_.+_[\w-]+_\d+$/.test(name)))
    // As classes do HTML e do CSS saem de dois builds: se deixarem de coincidir, a página abre sem estilo.
    expect([...scoped].filter((name) => !css.includes(`.${name}`))).toEqual([])
    if (app.includes(path)) expect(scoped.size).toBeGreaterThan(5)
  })

  it('o conteúdo é o das telas do React', () => {
    expect(text(open('/').querySelector('h1'))).toBe('O melhor PC que cabe no seu bolso')
    expect(text(open('/').querySelector('main'))).toContain('Placas de vídeo (')
    expect(text(open('/como-funciona').querySelector('main'))).toContain('A nota soma placa de vídeo (60%)')
    expect(text(open('/privacidade').querySelector('main'))).toContain('Lei Geral de Proteção de Dados')
    expect(links(open('/montar/orcamento').querySelector('main')!)).toContain('/pc-ate-3000-reais')
    expect(links(open('/catalogo').querySelector('main')!).filter((href) => href.startsWith('/catalogo/')).sort()).toEqual([...parts].sort())
  })

  it('cada peça traz nome, preço com a data, loja, ficha e links para peças e guias', () => {
    for (const component of snapshot.components) {
      const page = open(`/catalogo/${component.id}`)
      const main = page.querySelector('main')!
      expect(text(page.querySelector('h1'))).toBe(component.short_name)
      const offers = [...main.querySelectorAll('li:has(a[href*="/r/"])')]
      const kits = snapshot.kits.filter((kit) => component.kit_ids.includes(kit.id))
      const expected = [component, ...kits].flatMap((owner) => owner.prices)
      expect(offers, component.id).toHaveLength(expected.length)
      expected.forEach((price, index) => {
        expect(text(offers[index])).toContain(formatBRL(price.price_cents).replace(/\s/g, ' '))
        expect(text(offers[index])).toContain(formatDateBR(price.last_updated_iso8601))
      })
      for (const risk of kits.flatMap((kit) => kit.risks)) expect(text(main)).toContain(risk)
      const query = searchQuery(component)
      const outside = links(main).filter((href) => href.startsWith('https://')).map((href) => new URL(href))
      const amazon = outside.filter((url) => url.hostname === 'www.amazon.com.br').map((url) => [url.searchParams.get('k'), url.searchParams.get('tag')])
      const shopee = outside.filter((url) => url.hostname === 's.shopee.com.br').map((url) => [new URL(url.searchParams.get('origin_link') ?? '').searchParams.get('keyword'), url.searchParams.get('affiliate_id')])
      // Com anúncio conferido na Shopee, o botão vai direto nele, pelo `/r/`.
      const paid = component.prices.find((price) => price.store === 'Shopee' && price.in_stock)
      expect({ amazon, shopee }, component.id).toEqual(query ? { amazon: [[query, 'montae04-20']], shopee: paid ? [] : [[query, '18315201435']] } : { amazon: [], shopee: [] })
      if (paid) expect(links(main).filter((href) => href.endsWith(`/r/${paid.id}`)), component.id).toHaveLength(2)
      expect(links(main).filter((href) => href.startsWith('/catalogo/')).length).toBeGreaterThan(0)
    }
    expect(links(open('/catalogo/cpu-amd-ryzen-5-5500').querySelector('main')!)).toContain('/placa-mae-para-ryzen-5-5500')
  })

  it('nenhum preço parece de hoje', () => {
    for (const path of app) {
      const page = open(path)
      expect(text(page.body), path).not.toMatch(/Preço recente|\((hoje|há \d+ dias?)\)|respondendo|verificando/)
      const cards = [...page.querySelectorAll('article:has(h3)')].filter((card) => text(card).includes('R$'))
      for (const card of cards) if (!card.querySelector('h1')) expect(text(card), path).toMatch(/visto em \d{2}\/\d{2}\/\d{4}/)
    }
  })

  // Falhou? O catálogo mudou: rode `bash scripts/capture-guides.sh`.
  it('os preços são os do catálogo deste repositório', () => {
    const { prices, components } = read<{ prices: { id: string; price_cents: number; observed_at: string }[]; components: { id: string }[] }>('../data/catalog.json')
    const shown = new Map([...snapshot.components, ...snapshot.kits].flatMap((owner) => owner.prices).map((price) => [price.id, price]))
    expect(snapshot.components.map(({ id }) => id).sort()).toEqual(components.map(({ id }) => id).sort())
    for (const price of prices) {
      expect(shown.get(price.id)?.price_cents, price.id).toBe(price.price_cents)
      expect(Date.parse(shown.get(price.id)?.last_updated_iso8601 ?? ''), price.id).toBe(Date.parse(price.observed_at))
    }
  })
})

describe('dados estruturados', () => {
  it('peças e guias têm a trilha que a página mostra, com endereços que existem', () => {
    for (const path of [...parts, ...guides]) {
      const page = open(path)
      const [crumbs, ...others] = linkedData(page)
      const types = others.map((data) => (data as { '@type'?: string })['@type'])
      const listed = searchPages(data).some((guide) => `/${guide.slug}` === path && guide.list !== undefined)
      expect(types, path).toEqual(parts.includes(path) || path === '/guias' ? [] : listed ? ['Article', 'ItemList'] : ['Article'])
      expect(crumbs).toMatchObject({ '@context': 'https://schema.org', '@type': 'BreadcrumbList' })
      const items = crumbs?.itemListElement ?? []
      expect(items.length, path).toBeGreaterThanOrEqual(2)
      expect(items.map(({ position }) => position)).toEqual(items.map((_, index) => index + 1))
      const trail = [...page.querySelectorAll('nav[aria-label="Trilha"] a')]
      expect(items.slice(0, -1).map(({ name, item }) => [name, item])).toEqual(trail.map((link) => [text(link), `${siteUrl}${link.getAttribute('href')}`]))
      expect(items.at(-1)?.item).toBe(page.querySelector('link[rel="canonical"]')?.getAttribute('href'))
    }
  })

  it('o início diz o nome do site e de quem o mantém, só com o que existe', () => {
    const [site] = linkedData(open('/'))
    expect(site?.['@graph']?.map((node) => node['@type'])).toEqual(['WebSite', 'Organization'])
    const organization = site?.['@graph']?.[1]
    expect(existsSync(join(dist, new URL(String(organization?.['logo'])).pathname))).toBe(true)
  })

  // O Google exige oferta ou avaliação em Product e mostraria o preço na busca sem a data em que o vimos.
  it('nenhuma página declara Product, oferta nem avaliação', () => {
    for (const path of [...app, ...guides]) expect(readFileSync(fileOf(path), 'utf8'), path).not.toMatch(/"@type":"(Product|Offer|AggregateOffer|AggregateRating|Review)"/)
  })
})

describe('páginas sem conteúdo próprio', () => {
  it.each(['/404', ...UNLISTED_PAGES.map(({ path }) => path)])('%s mantém #root vazio, para nada piscar antes do React', (path) => {
    expect(open(path).querySelector('#root')?.childNodes).toHaveLength(0)
  })

  it('a lista e a 404 seguem fora do Google', () => {
    for (const path of ['/404', '/montar/lista']) expect(open(path).querySelector('meta[name="robots"]')?.getAttribute('content')).toBe('noindex')
    for (const path of [...app, ...guides]) expect(open(path).querySelector('meta[name="robots"]'), path).toBeNull()
  })
})
