import { readFileSync } from 'node:fs'
import { join } from 'node:path'
import { describe, expect, it } from 'vitest'
import { comparisonPages, pixGap, searchName, verdict, wholePc } from '../guides/comparison.ts'
import { renderGuide, searchPages, type ComparedPart, type GuidesData } from '../guides/render.ts'

const read = <T>(path: string): T => JSON.parse(readFileSync(join(import.meta.dirname, '..', path), 'utf8')) as T
const data = read<GuidesData>('guides/guides.json')
const catalog = read<{ components: { id: string; performance_tier?: number }[]; prices: { id: string; price_cents: number }[] }>('../data/catalog.json')

function part(overrides: Partial<ComparedPart>): ComparedPart {
  return { id: 'a', type: 'gpu', name: 'RTX A 8 GB', pair: false, priceId: 'p', priceCents: 100_000, pixPriceCents: null, store: 'Loja', sold_by: 'store', seller: null, observedAt: '2026-12-22T00:00:00Z', specs: {}, tier: 5, basis: 'Base', pc: { totalCents: 300_000, cpu: 'CPU', gpu: 'RTX A 8 GB', ram: 'RAM', storage: 'SSD' }, ...overrides }
}

describe('comparações', () => {
  // Falhou? O catálogo mudou: rode `bash scripts/capture-guides.sh`.
  it('usam a classificação e o preço do catálogo, e endereços únicos', () => {
    expect(data.comparisons.length).toBeGreaterThan(5)
    for (const side of data.comparisons.flat()) {
      expect(catalog.components.find(({ id }) => id === side.id)?.performance_tier).toBe(side.tier)
      expect(catalog.prices.find(({ id }) => id === side.priceId)?.price_cents).toBe(side.priceCents)
      expect(side.pc.totalCents).toBeGreaterThan(side.priceCents)
    }
    const slugs = comparisonPages(data).map((page) => page.slug)
    expect(new Set(slugs).size).toBe(slugs.length)
    expect(slugs.every((slug) => /^comparar-[a-z0-9-]+-e-[a-z0-9-]+$/.test(slug))).toBe(true)
  })

  it('usam o nome que a pessoa pesquisa', () => {
    expect(['Vinik RX 580 8 GB', 'RTX 3060 12 GB', 'Ryzen 5 5500'].map(searchName)).toEqual(['RX 580', 'RTX 3060 12 GB', 'Ryzen 5 5500'])
  })

  it('só mandam comprar quando uma peça ganha em nota e preço', () => {
    const cheap = part({ name: 'RX B', priceCents: 80_000, tier: 4 })
    expect(verdict([part({}), cheap])).toBe('A RTX A é mais rápida na nossa classificação, e a RX B custa R$ 200,00 a menos.')
    expect(verdict([part({}), { ...cheap, tier: 6 }])).toMatch(/^Compre a RX B:/)
    expect(verdict([part({}), { ...cheap, tier: 5 }])).toMatch(/^As duas ficam no mesmo nível/)
  })

  it('processador sem vídeo integrado depende de ter placa, mesmo custando menos', () => {
    const needsCard = part({ type: 'cpu', name: 'CPU X', priceCents: 60_000, tier: 6 })
    const integrated = part({ type: 'cpu', name: 'CPU Y', pc: { totalCents: 200_000, cpu: 'CPU Y', gpu: null, ram: 'RAM', storage: 'SSD' } })
    expect(verdict([needsCard, integrated])).toMatch(/^Vai ter placa de vídeo\? O CPU X é mais rápido .* Sem placa, escolha o CPU Y/)
    expect(wholePc([needsCard, integrated])).toContain('O CPU X não tem vídeo integrado, então a conta dele já inclui uma RTX A 8 GB.')
  })

  it('só falam do PIX quando ele muda a diferença', () => {
    expect(pixGap([part({}), part({ priceCents: 90_000 })])).toBeNull()
    expect(pixGap([part({}), part({ name: 'RX B', priceCents: 90_000, pixPriceCents: 70_000 })])).toBe('No PIX, a RX B custa R$ 300,00 a menos.')
  })

  it('a tabela tem cabeçalhos, os dois links de loja e a fonte da classificação', () => {
    const pages = searchPages(data)
    for (const guide of comparisonPages(data)) {
      const page = new DOMParser().parseFromString(renderGuide(guide, pages, { siteUrl: 'https://exemplo.test', cssHref: '/g.css' }), 'text/html')
      expect(page.querySelectorAll('.compare thead th[scope="col"]')).toHaveLength(2)
      expect(page.querySelectorAll('.compare a.store[href^="/r/"][rel="sponsored noopener"]')).toHaveLength(2)
      expect(page.querySelector('table')?.textContent).not.toMatch(/undefined|null|NaN/)
      expect(page.body.textContent).toContain('não um teste')
    }
  })
})
