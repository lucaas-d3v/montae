import { readFileSync } from 'node:fs'
import { join } from 'node:path'
import { describe, expect, it } from 'vitest'
import { byChip, marketPages, monthOf } from '../guides/market.ts'
import type { GuidesData } from '../guides/render.ts'

const data = JSON.parse(readFileSync(join(import.meta.dirname, '../guides/guides.json'), 'utf8')) as GuidesData
const pages = marketPages(data)

describe('páginas de mercado', () => {
  // Falhou? O catálogo mudou: rode `bash scripts/capture-guides.sh`.
  it('existem, cabem no resultado da busca e o mês do título é o do preço mais novo', () => {
    expect(pages.map(({ slug }) => slug)).toEqual(['pc-gamer-barato', 'pc-para-trabalho-e-estudo', 'melhor-placa-de-video-custo-beneficio', 'processador-com-video-integrado', 'fonte-para-placa-de-video', ...(data.xeon ? ['kit-xeon-vale-a-pena'] : [])])
    for (const page of pages) {
      expect(page.title.length, page.slug).toBeLessThanOrEqual(60)
      expect(page.description.length, page.slug).toBeLessThanOrEqual(165)
      expect(page.body('')).not.toMatch(/undefined|NaN|null|Infinity/)
    }
    const cards = pages.find(({ slug }) => slug.startsWith('melhor-placa'))!
    expect(cards.title).toContain(monthOf(cards.updatedAt))
  })

  it('o mesmo chip aparece uma vez, na oferta mais barata', () => {
    const chips = byChip(data.cards)
    for (const card of data.cards) expect(chips.some((chip) => chip.tier === card.tier && chip.priceCents <= card.priceCents), card.name).toBe(true)
    expect(data.cards.map((card) => card.priceCents)).toEqual([...data.cards.map((card) => card.priceCents)].sort((a, b) => a - b))
  })

  it('a fonte indicada alcança a potência que o fabricante da placa pede', () => {
    const strongest = Math.max(...data.cards.map((card) => Number(card.specs['recommended_psu_watts'])))
    expect(data.psus.some((psu) => psu.watts >= strongest)).toBe(true)
    expect(data.psus.every((psu) => psu.watts >= 300)).toBe(true)
  })

  it('quem tem vídeo integrado não leva placa no PC, e trabalho não leva kit de risco', () => {
    for (const cpu of data.integrated) expect([cpu.specs['integrated_graphics'], cpu.pc.gpu]).toEqual(['yes', null])
    for (const { build } of data.work) expect(build.kit?.risks ?? []).toEqual([])
  })
})
