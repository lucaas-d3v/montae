import { render, screen } from '@testing-library/react'
import { describe, expect, it } from 'vitest'
import { parseCatalogResponse } from '../../api/guards'
import catalogFixture from '../../test/fixtures/catalog.json'
import { CatalogFreshness } from './CatalogFreshness'

const data = parseCatalogResponse(catalogFixture)

describe('CatalogFreshness', () => {
  it('diz quando os preços foram vistos, sem alerta enquanto os preços valem', () => {
    render(<CatalogFreshness data={data} now={new Date('2026-12-22T12:00:00Z')} />)
    expect(screen.getByText(/Preços vistos nas lojas entre 20\/12\/2026 e 22\/12\/2026/)).toBeTruthy()
    expect(screen.queryByText(/desatualizados/)).toBeNull()
  })

  it('com datas diferentes, mostra o intervalo (C-02)', () => {
    const priced = data.components.filter((component) => component.price_cents !== null)
    const manual = {
      ...data,
      components: data.components.map((component, index) =>
        component.price_cents !== null ? { ...component, price_origin: 'manual' as const, price_updated_at: index === data.components.indexOf(priced[0] as typeof component) ? '2026-10-25T17:52:00Z' : '2026-11-01T13:45:17Z' } : component,
      ),
    }
    render(<CatalogFreshness data={manual} now={new Date('2026-11-02T12:00:00Z')} />)
    expect(screen.getByText(/entre 25\/10\/2026 e 01\/11\/2026/)).toBeTruthy()
  })

  it('explica quando há preços aging dentro da janela de 30 dias', () => {
    const aging = {
      ...data,
      components: data.components.map((component) => (component.price_cents !== null ? { ...component, price_freshness: 'aging' as const } : component)),
    }
    render(<CatalogFreshness data={aging} now={new Date('2027-01-01T00:00:00Z')} />)
    expect(screen.getByText(/com aviso para conferir na loja/)).toBeTruthy()
    expect(screen.queryByText(/desatualizados/)).toBeNull()
  })

  it('explica quando todos os preços venceram', () => {
    const stale = {
      ...data,
      components: data.components.map((component) => (component.price_cents !== null ? { ...component, price_freshness: 'stale' as const } : component)),
    }
    render(<CatalogFreshness data={stale} now={new Date('2027-06-01T00:00:00Z')} />)
    expect(screen.getByText('Todos os preços estão desatualizados')).toBeTruthy()
    expect(screen.getByText(/não entram nas recomendações/)).toBeTruthy()
  })

  it('distingue vencimento parcial', () => {
    const [first] = data.components.filter((component) => component.price_cents !== null)
    if (!first) throw new Error('fixture sem preço')
    const partial = {
      ...data,
      components: data.components.map((component) =>
        component.price_cents !== null ? { ...component, price_freshness: component.id === first.id ? ('stale' as const) : ('fresh' as const) } : component,
      ),
    }
    render(<CatalogFreshness data={partial} now={new Date('2027-06-01T00:00:00Z')} />)
    expect(screen.getByText('1 preço está desatualizado')).toBeTruthy()
  })
})
