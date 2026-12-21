import { render, screen } from '@testing-library/react'
import { MemoryRouter } from 'react-router-dom'
import { describe, expect, it } from 'vitest'
import type { ComponentOut } from '../../api/dto'
import { makeComponent } from '../../test/factories'
import { ComponentCard } from './ComponentCard'
import { ComponentImage } from './ComponentImage'
import { AFFILIATE_DISCLOSURE } from './affiliate'
import { OfferList } from './OfferList'
import { groupSpecs } from './specGroups'

const NOW = new Date('2026-10-31T12:00:00Z')
const priced = makeComponent({
  id: 'cpu-a',
  name: 'Processador Xeon',
  brand: 'Intel',
  socket: 'LGA2011-3',
  platform: 'intel_xeon_lga2011_3',
  specs: { cores: '12', threads: '24', tdp_watts: '105' },
  price_cents: 69_999,
  price_currency: 'BRL',
  price_store: 'KaBuM!',
  price_updated_at: '2026-10-25T16:47:22Z',
  price_in_stock: true,
  price_freshness: 'fresh',
})

function renderCard(component: ComponentOut) {
  return render(
    <MemoryRouter>
      <ComponentCard component={component} action={<button>Ação</button>} />
    </MemoryRouter>,
  )
}

describe('ComponentCard', () => {
  it('mostra nome, marca, categoria, dado técnico, preço, loja e data', () => {
    renderCard(priced)
    expect(screen.getByRole('link', { name: 'Processador Xeon' }).getAttribute('href')).toBe('/catalogo/cpu-a')
    expect(screen.getByText(/Intel · Processador · LGA2011-3/)).toBeTruthy()
    expect(screen.getByText('105 W', { exact: false })).toBeTruthy()
    expect(screen.getByText('R$ 699,99')).toBeTruthy()
    expect(screen.getByText(/KaBuM!/)).toBeTruthy()
    expect(screen.getByText(/observado em 25\/10\/2026/)).toBeTruthy()
    expect(screen.getByText('Preço recente')).toBeTruthy()
    expect(screen.getByRole('button', { name: 'Ação' })).toBeTruthy()
  })

  it('sem preço, diz exatamente isso e não inventa valor', () => {
    renderCard(makeComponent({ id: 'x', name: 'Sem preço' }))
    expect(screen.getByText('Sem preço registrado.')).toBeTruthy()
    expect(screen.queryByText(/R\$/)).toBeNull()
  })

  it('usa o frescor informado pela API, sem recalcular a janela', () => {
    const { rerender } = renderCard({ ...priced, price_freshness: 'stale' })
    expect(screen.getByText('Preço desatualizado')).toBeTruthy()
    rerender(
      <MemoryRouter>
        <ComponentCard component={{ ...priced, price_freshness: 'aging' }} />
      </MemoryRouter>,
    )
    expect(screen.getByText('Preço visto em 25/10/2026 — confira na loja')).toBeTruthy()
    expect(screen.queryByText(/observado em/)).toBeNull()
    rerender(
      <MemoryRouter>
        <ComponentCard component={{ ...priced, price_freshness: null }} />
      </MemoryRouter>,
    )
    expect(screen.getByText('Preço registrado')).toBeTruthy()
  })

  it('marca oferta indisponível só quando isso foi informado', () => {
    renderCard({ ...priced, price_in_stock: false })
    expect(screen.getByText('Oferta indisponível')).toBeTruthy()
  })

  it('exibe aviso de conflito de especificação', () => {
    renderCard({ ...priced, spec_conflicts: ['Título diverge da ficha.'] })
    expect(screen.getByText('Conflito de especificação registrado')).toBeTruthy()
  })

  it('não mostra plataforma desconhecida como se fosse dado', () => {
    renderCard({ ...priced, platform: 'unknown', socket: null })
    expect(screen.queryByText(/não informada/)).toBeNull()
  })
})

describe('ComponentImage', () => {
  it('usa o SVG da categoria, com dimensões fixas e lazy loading, ignorando fotos de loja', () => {
    render(<ComponentImage type="gpu" size={72} />)
    const image = screen.getByRole('img', { name: 'Ilustração da categoria Placa de vídeo' })
    expect(image.getAttribute('src')).toBe('/img/products/fallback-gpu.svg')
    expect(image.getAttribute('width')).toBe('72')
    expect(image.getAttribute('height')).toBe('72')
    expect(image.getAttribute('loading')).toBe('lazy')
  })
})

describe('OfferList', () => {
  const offer = {
    id: 'cpu-a-kabum',
    component_id: 'cpu-a',
    store: 'KaBuM!',
    price_cents: 69_999,
    currency: 'BRL' as const,
    last_updated_iso8601: '2026-10-25T16:47:22Z',
    source: 'Página do produto',
    url: 'https://www.kabum.com.br/produto/998284/x',
    in_stock: null,
    note: 'Vendedor no marketplace: AM2L.',
    freshness: 'fresh' as const,
  }

  it('mostra loja, preço, data e nota; o link passa pelo redirecionamento e avisa da saída e da comissão', () => {
    render(<OfferList category="cpu" offers={[offer]} now={NOW} />)
    const link = screen.getByRole('link', { name: 'Ver na loja KaBuM!' })
    expect(link.getAttribute('href')).toBe('/r/cpu-a-kabum')
    expect(link.getAttribute('rel')).toBe('sponsored noopener')
    expect(link.getAttribute('target')).toBe('_blank')
    expect(screen.getByText(AFFILIATE_DISCLOSURE)).toBeTruthy()
    expect(screen.getByText('R$ 699,99')).toBeTruthy()
    expect(screen.getByText(/Observado em 25\/10\/2026 \(há 5 dias\)/)).toBeTruthy()
    expect(screen.getByText(offer.note)).toBeTruthy()
    expect(screen.getByText(/você sai do Montaê/)).toBeTruthy()
  })

  it('só fala em disponibilidade quando ela é conhecida', () => {
    const { rerender } = render(<OfferList category="cpu" offers={[offer]} now={NOW} />)
    expect(screen.queryByText(/quando observado/)).toBeNull()
    rerender(<OfferList category="cpu" offers={[{ ...offer, in_stock: true }]} now={NOW} />)
    expect(screen.getByText('Disponível quando observado')).toBeTruthy()
    rerender(<OfferList category="cpu" offers={[{ ...offer, in_stock: false }]} now={NOW} />)
    expect(screen.getByText('Indisponível quando observado')).toBeTruthy()
  })

  it('sem URL não há botão, e sem ofertas explica', () => {
    const { rerender } = render(<OfferList category="cpu" offers={[{ ...offer, url: null }]} now={NOW} />)
    expect(screen.queryByRole('link')).toBeNull()
    rerender(<OfferList category="cpu" offers={[]} now={NOW} />)
    expect(screen.getByText(/Sem preço registrado/)).toBeTruthy()
  })
})

describe('groupSpecs', () => {
  it('agrupa e preserva chaves desconhecidas em Outros', () => {
    const groups = groupSpecs({ cores: '12', tdp_watts: '105', chave_nova: 'x' })
    expect(groups.map((group) => group.title)).toEqual(['Desempenho', 'Energia', 'Outros'])
    expect(groups[2]?.items[0]).toMatchObject({ term: 'Chave nova', value: 'x' })
  })
})
