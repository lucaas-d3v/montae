import { render, screen } from '@testing-library/react'
import { describe, expect, it } from 'vitest'
import { parseCatalogResponse } from '../../api/guards'
import catalogFixture from '../../test/fixtures/catalog.json'
import { CatalogFreshness } from './CatalogFreshness'

const data = parseCatalogResponse(catalogFixture)

function withFreshness(freshness: 'fresh' | 'aging' | 'stale', keepFirst?: 'fresh' | 'aging' | 'stale') {
  const [first] = data.components.filter((component) => component.price_cents !== null)
  if (!first) throw new Error('fixture sem preço')
  return {
    ...data,
    components: data.components.map((component) =>
      component.price_cents === null ? component : { ...component, price_freshness: keepFirst && component.id === first.id ? keepFirst : freshness },
    ),
  }
}

describe('CatalogFreshness', () => {
  it('resume o catálogo com os números da API, sem alerta enquanto os preços são recentes', () => {
    render(<CatalogFreshness data={withFreshness('fresh')} />)
    const total = screen.getByText('Componentes').nextElementSibling
    expect(total?.textContent).toBe(String(data.catalog.component_count))
    expect(screen.getByText(`${data.catalog.max_price_age_days} dias`)).toBeTruthy()
    expect(screen.getByText(`até ${data.catalog.fresh_price_days} dias`)).toBeTruthy()
    expect(screen.getByText(/não cotações em tempo real/)).toBeTruthy()
    expect(screen.queryByText(/desatualizad/)).toBeNull()
    expect(screen.queryByText(/confira o valor na loja/i)).toBeNull()
  })

  it('avisa sem bloquear quando os preços estão entre as duas janelas', () => {
    const aging = withFreshness('aging')
    render(<CatalogFreshness data={aging} />)
    const count = aging.components.filter((component) => component.price_cents !== null).length
    expect(screen.getByText(`${count} preços têm mais de ${data.catalog.fresh_price_days} dias`)).toBeTruthy()
    expect(screen.getByText(/ainda entram nas recomendações/)).toBeTruthy()
    expect(screen.queryByText(/desatualizad/)).toBeNull()
  })

  it('explica quando todos os preços venceram', () => {
    render(<CatalogFreshness data={withFreshness('stale')} />)
    expect(screen.getByText('Todos os preços estão desatualizados')).toBeTruthy()
    expect(screen.getByText(/o motor não recomenda configurações com preço desatualizado/)).toBeTruthy()
  })

  it('distingue vencimento parcial', () => {
    render(<CatalogFreshness data={withFreshness('fresh', 'stale')} />)
    expect(screen.getByText('1 preço está desatualizado')).toBeTruthy()
  })
})
