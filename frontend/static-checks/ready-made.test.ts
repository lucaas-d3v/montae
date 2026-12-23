import { readFileSync } from 'node:fs'
import { join } from 'node:path'
import { describe, expect, it } from 'vitest'
import { buildingWins, readyMadePages, readyVerdict } from '../guides/ready-made.ts'
import { formatBRL } from '../src/lib/money.ts'
import { renderGuide, searchPages, type GuidesData, type ReadyMade } from '../guides/render.ts'

const read = <T>(path: string): T => JSON.parse(readFileSync(join(import.meta.dirname, '..', path), 'utf8')) as T
const data = read<GuidesData>('guides/guides.json')
const source = read<{ observed_at: string; builds: { url: string; pix_cents: number }[] }>('../data/pc-pronto.json')

function build(pixCents: number, partsCents: number, risk: string | null = null): ReadyMade {
  const base = data.readyMade[0]!
  return { ...base, pix_cents: pixCents, parts: { ...base.parts, pix_cents: partsCents, risk } }
}

describe('PC pronto ou montar', () => {
  // Falhou? data/pc-pronto.json ou o catálogo mudou: rode `bash scripts/capture-guides.sh`.
  it('usa o preço e a data conferidos na página da loja', () => {
    expect(data.readyMade.length).toBeGreaterThan(0)
    for (const ready of data.readyMade) {
      expect(source.builds.find(({ url }) => url === ready.url)?.pix_cents).toBe(ready.pix_cents)
      expect(ready.observed_at).toBe(source.observed_at)
    }
  })

  it('manda comprar o pronto quando montar economiza pouco, custa mais ou leva risco', () => {
    expect(buildingWins(build(200_000, 180_000))).toBe(true)
    expect(readyVerdict(build(200_000, 180_000))).toMatch(/^Montar compensa\. Por peças sai R\$.200,00 a menos no PIX \(10%\)/)
    expect(readyVerdict(build(200_000, 180_100))).toMatch(/^Prefira o pronto\./)
    expect(readyVerdict(build(200_000, 100_000, 'peça usada'))).toMatch(/^Prefira o pronto\..*o kit tem risco: peça usada\.$/)
    expect(readyVerdict(build(200_000, 210_000))).toMatch(/^Compre o pronto: ele custa R\$.100,00 a menos/)
    expect(readyVerdict(build(200_000, 200_000))).toMatch(/^Compre o pronto: ele custa o mesmo/)
  })

  it('a página leva às duas compras, e o risco vem antes do preço por peças', () => {
    const pages = searchPages(data)
    const page = readyMadePages(data)[0]!
    const html = renderGuide(page, pages, { siteUrl: 'https://exemplo.test', cssHref: '/g.css' })
    for (const ready of data.readyMade) {
      expect(html).toContain(ready.url)
      const risk = ready.parts.risk
      if (risk) expect(html.indexOf(risk)).toBeLessThan(html.indexOf(formatBRL(ready.parts.pix_cents).slice(3)))
    }
    expect(readyMadePages({ ...data, readyMade: [] })).toEqual([])
  })
})
