import { render, screen } from '@testing-library/react'
import { MemoryRouter } from 'react-router-dom'
import { describe, expect, it } from 'vitest'
import type { ComponentOut, PartOption } from '../../api/dto'
import { makeComponent } from '../../test/factories'
import { ComponentCard } from './ComponentCard'
import { ComponentImage } from './ComponentImage'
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
  pix_price_cents: 59_499,
  price_currency: 'BRL',
  price_store: 'KaBuM!',
  price_updated_at: '2026-10-25T16:47:22Z',
  price_freshness: 'fresh',
  price_in_stock: true,
  price_origin: 'manual',
})

function renderCard(component: ComponentOut) {
  return render(
    <MemoryRouter>
      <ComponentCard component={component} action={<button>Ação</button>} />
    </MemoryRouter>,
  )
}

describe('ComponentCard', () => {
  it('mostra nome, dado técnico, preço e loja, sem selo quando está tudo certo', () => {
    renderCard(priced)
    expect(screen.getByRole('link', { name: 'Processador Xeon' }).getAttribute('href')).toBe('/catalogo/cpu-a')
    expect(screen.getByText('12', { exact: false })).toBeTruthy()
    expect(screen.getByText('R$ 699,99')).toBeTruthy()
    expect(screen.getByText(/KaBuM!/)).toBeTruthy()
    expect(screen.getByRole('button', { name: 'Ação' })).toBeTruthy()
  })

  it('procura a peça nas lojas afiliadas, menos a que não serve na montagem', () => {
    const { unmount } = renderCard(priced)
    const link = screen.getByRole('link', { name: /na Amazon/ })
    expect(new URL(link.getAttribute('href')!).searchParams.get('k')).toContain('Xeon')
    expect(link.getAttribute('rel')).toContain('sponsored')
    unmount()
    render(<MemoryRouter><ComponentCard component={priced} fit={{ id: priced.id, fit: 'incompatible', problems: [] } as unknown as PartOption} /></MemoryRouter>)
    expect(screen.queryByRole('link', { name: /na Amazon/ })).toBeNull()
  })

  it('sem preço, diz exatamente isso e não inventa valor', () => {
    renderCard(makeComponent({ id: 'x', name: 'Sem preço' }))
    expect(screen.getByText('Sem preço registrado.')).toBeTruthy()
    expect(screen.queryByText(/R\$/)).toBeNull()
  })

  it('mostra o valor no PIX junto do preço normal, e nada quando ele é desconhecido', () => {
    const { unmount } = renderCard(priced)
    expect(screen.getByText('R$ 699,99')).toBeTruthy()
    expect(screen.getByText('R$ 594,99 no PIX')).toBeTruthy()
    unmount()
    renderCard({ ...priced, pix_price_cents: null })
    expect(screen.queryByText(/no PIX/)).toBeNull()
  })

  it('marca preço aging com o aviso da data vista em Brasília', () => {
    renderCard({ ...priced, price_freshness: 'aging' })
    expect(screen.getByText('Preço visto em 25/10, confira na loja')).toBeTruthy()
  })

  it('marca preço desatualizado quando a API informa stale', () => {
    renderCard({ ...priced, price_freshness: 'stale' })
    expect(screen.getByText('Preço desatualizado')).toBeTruthy()
  })

  it('marca oferta indisponível só quando isso foi informado', () => {
    renderCard({ ...priced, price_in_stock: false })
    expect(screen.getByText('Oferta indisponível')).toBeTruthy()
  })

  it('exibe aviso de conflito de especificação', () => {
    renderCard({ ...priced, spec_conflicts: ['Título diverge da ficha.'] })
    expect(screen.getByText('A loja publica dados que se contradizem')).toBeTruthy()
  })

  it('não mostra plataforma desconhecida como se fosse dado', () => {
    renderCard({ ...priced, platform: 'unknown', socket: null })
    expect(screen.queryByText(/não informada/)).toBeNull()
  })
})

describe('ComponentImage', () => {
  it('usa o SVG da categoria, com dimensões fixas e lazy loading, ignorando fotos de loja', () => {
    render(<ComponentImage component={{ component_type: 'gpu', specs: {}, pair_of: null }} size={72} />)
    const image = screen.getByRole('img', { name: 'Desenho genérico: placa de vídeo' })
    expect(image.getAttribute('src')).toBe('/img/products/placa-de-video.svg')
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
    pix_price_cents: 59_499,
    import_tax_cents: null,
    currency: 'BRL' as const,
    last_updated_iso8601: '2026-10-25T16:47:22Z',
    freshness: 'fresh' as const,
    source: 'Página do produto',
    url: 'https://www.kabum.com.br/produto/998284/x',
    in_stock: null,
    note: 'Vendedor no marketplace: AM2L.',
    origin: 'manual' as const,
    sold_by: 'partner' as const,
    seller: 'Vendedor',
  }

  it('mostra a origem e a data da verificação (C-02)', () => {
    render(<OfferList offers={[offer]} now={NOW} />)
    expect(screen.getByText(/^Visto na loja · 25\/10\/2026/)).toBeTruthy()
  })

  it('mostra loja, preço, data, nota e a URL exata, avisando da saída', () => {
    render(<OfferList offers={[offer]} now={NOW} />)
    const link = screen.getByRole('link', { name: 'Ver na loja KaBuM!' })
    expect(link.getAttribute('href')).toBe(`/r/${offer.id}`)
    expect(link.getAttribute('rel')).toBe('sponsored noopener')
    expect(screen.getByText('R$ 699,99')).toBeTruthy()
    expect(screen.getByText('R$ 594,99 no PIX')).toBeTruthy()
    expect(screen.getByText(/Visto na loja · 25\/10\/2026 \(há 5 dias\)/)).toBeTruthy()
    expect(screen.getByText(offer.note)).toBeTruthy()
    expect(screen.getByText(/você sai do Montaê/)).toBeTruthy()
  })

  it('diz quando a oferta é importada e quanto do preço é imposto', () => {
    const { rerender } = render(<OfferList offers={[{ ...offer, store: 'Shopee', price_cents: 6_601, pix_price_cents: null, import_tax_cents: 1_320 }]} now={NOW} />)
    expect(screen.getByText(/Importado: inclui cerca de R\$ 13,20 de imposto/)).toBeTruthy()
    rerender(<OfferList offers={[offer]} now={NOW} />)
    expect(screen.queryByText(/Importado/)).toBeNull()
  })

  it('só fala em disponibilidade quando ela é conhecida', () => {
    const { rerender } = render(<OfferList offers={[offer]} now={NOW} />)
    expect(screen.queryByText(/quando observado/)).toBeNull()
    rerender(<OfferList offers={[{ ...offer, in_stock: true }]} now={NOW} />)
    expect(screen.getByText('Disponível quando observado')).toBeTruthy()
    rerender(<OfferList offers={[{ ...offer, in_stock: false }]} now={NOW} />)
    expect(screen.getByText('Indisponível quando observado')).toBeTruthy()
  })

  it('sem URL não há botão, e sem ofertas explica', () => {
    const { rerender } = render(<OfferList offers={[{ ...offer, url: null }]} now={NOW} />)
    expect(screen.queryByRole('link')).toBeNull()
    rerender(<OfferList offers={[]} now={NOW} />)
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
