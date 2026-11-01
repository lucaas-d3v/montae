import { render, screen } from '@testing-library/react'
import { describe, expect, it } from 'vitest'
import { parseCatalogResponse } from '../../api/guards'
import catalogFixture from '../../test/fixtures/catalog.json'
import { CatalogFreshness } from './CatalogFreshness'

const data = parseCatalogResponse(catalogFixture)

describe('CatalogFreshness', () => {
  it('resume o catálogo com os números da API, sem alerta enquanto os preços valem', () => {
    render(<CatalogFreshness data={data} now={new Date('2026-10-31T12:00:00Z')} />)
    expect(screen.getByText(String(data.catalog.component_count))).toBeTruthy()
    expect(screen.getByText(`${data.catalog.max_price_age_days} dias`)).toBeTruthy()
    expect(screen.getByText(/não cotações em tempo real/)).toBeTruthy()
    expect(screen.queryByText(/desatualizados/)).toBeNull()
  })

  it('explica quando todos os preços venceram', () => {
    render(<CatalogFreshness data={data} now={new Date('2027-06-01T00:00:00Z')} />)
    expect(screen.getByText('Todos os preços estão desatualizados')).toBeTruthy()
    expect(screen.getByText(/o motor não recomenda configurações com preço desatualizado/)).toBeTruthy()
  })

  it('distingue vencimento parcial', () => {
    const [first] = data.components.filter((component) => component.price_cents !== null)
    if (!first) throw new Error('fixture sem preço')
    const partial = {
      ...data,
      components: data.components.map((component) => (component.price_cents !== null && component.id !== first.id ? { ...component, price_updated_at: '2027-05-30T00:00:00Z' } : component)),
    }
    render(<CatalogFreshness data={partial} now={new Date('2027-06-01T00:00:00Z')} />)
    expect(screen.getByText('1 preço está desatualizado')).toBeTruthy()
  })
})
