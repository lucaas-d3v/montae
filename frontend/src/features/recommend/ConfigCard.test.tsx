import { render, screen, within } from '@testing-library/react'
import userEvent from '@testing-library/user-event'
import { MemoryRouter } from 'react-router-dom'
import { describe, expect, it, vi } from 'vitest'
import type { BuildConfigOut, ComponentOut, ReviewCandidateOut } from '../../api/dto'
import { parseCatalogResponse, parseRecommendResponse } from '../../api/guards'
import catalogFixture from '../../test/fixtures/catalog.json'
import recommendFixture from '../../test/fixtures/recommend-500000.json'
import reviewFixture from '../../test/fixtures/recommend-100000-review-only.json'
import { AFFILIATE_DISCLOSURE } from '../catalog/affiliate'
import { formatMoney } from '../catalog/price'
import { CompareView } from './CompareView'
import { ConfigCard } from './ConfigCard'

const catalog = parseCatalogResponse(catalogFixture)
const byId = new Map<string, ComponentOut>(catalog.components.map((component) => [component.id, component]))
const recommended = parseRecommendResponse(recommendFixture).configs[0] as BuildConfigOut
const second = parseRecommendResponse(recommendFixture).configs[1] as BuildConfigOut
const candidate = parseRecommendResponse(reviewFixture).review_candidates[0] as ReviewCandidateOut
const recommendedTotal = formatMoney(recommended.total_price_cents ?? 0, recommended.currency)
const recommendedLeft = formatMoney(500_000 - (recommended.total_price_cents ?? 0), recommended.currency)

function setup(config: BuildConfigOut, overrides: Partial<Parameters<typeof ConfigCard>[0]> = {}) {
  const handlers = { onToggleExpanded: vi.fn(), onToggleCompare: vi.fn(), onApply: vi.fn() }
  render(
    <MemoryRouter>
      <ConfigCard config={config} position={1} budgetCents={500_000} catalogById={byId} bench={{}} expanded={false} compareSelected={false} compareDisabled={false} {...handlers} {...overrides} />
    </MemoryRouter>,
  )
  return handlers
}

describe('ConfigCard', () => {
  it('identifica a opção, o total e a diferença para o orçamento', () => {
    setup(recommended)
    expect(screen.getByRole('article', { name: 'Opção 1' })).toBeTruthy()
    expect(screen.getByText('OPÇÃO 01')).toBeTruthy()
    expect(screen.getByText(recommendedTotal)).toBeTruthy()
    expect(screen.getByText(`Sobram ${recommendedLeft} do orçamento`)).toBeTruthy()
  })

  it('mostra os oito slots e os três estados independentes', () => {
    setup(recommended)
    const list = screen.getByRole('list', { name: 'Componentes da configuração' })
    expect(within(list).getAllByRole('listitem')).toHaveLength(8)
    expect(within(list).getByRole('link', { name: recommended.cpu.name }).getAttribute('href')).toBe(`/catalogo/${recommended.cpu.id}`)
    expect(screen.getByText('Compatibilidade confirmada')).toBeTruthy()
    expect(screen.getByText('Fonte adequada pela estimativa')).toBeTruthy()
    expect(screen.getByText('Dentro do orçamento')).toBeTruthy()
  })

  it('o preço de cada peça vem do catálogo e fica ausente sem ele', () => {
    setup(recommended, { catalogById: new Map() })
    expect(screen.queryByText(/KaBuM!/)).toBeNull()
    expect(screen.getByText(recommendedTotal)).toBeTruthy()
  })

  it('preço aging mostra o aviso da API para conferir na loja', () => {
    setup({ ...recommended, price_freshness: 'aging', price_notice: 'Preço visto em 25/10/2026 — confira na loja.' })
    expect(screen.getByText('Preço visto em 25/10/2026 — confira na loja.')).toBeTruthy()
  })

  it('sem aviso da API, não inventa aviso de preço', () => {
    setup({ ...recommended, price_freshness: 'fresh', price_notice: null })
    expect(screen.queryByText(/confira na loja/)).toBeNull()
  })

  it('estimativa nunca aparece como evidência confirmada', () => {
    setup(recommended)
    expect(screen.queryByText('Fonte confirmada')).toBeNull()
  })

  it('custo indeterminado mostra só o subtotal conhecido', () => {
    setup({ ...recommended, total_price_cents: null, known_subtotal_cents: 120_000, financial_status: 'indeterminate' })
    expect(screen.getAllByText('Custo indeterminado').length).toBeGreaterThan(0)
    expect(screen.getByText('Subtotal conhecido: R$ 1.200,00')).toBeTruthy()
    expect(screen.queryByText(recommendedTotal)).toBeNull()
  })

  it('sem GPU, explica que o processador documenta gráficos integrados', () => {
    setup({ ...recommended, gpu: null })
    expect(screen.getByText(/documenta gráficos integrados/)).toBeTruthy()
  })

  it('candidato em revisão traz os motivos do motor e o excesso', () => {
    setup(candidate, { budgetCents: 100_000 })
    expect(screen.getByText('CANDIDATO 01')).toBeTruthy()
    expect(screen.getByText('Por que está em revisão')).toBeTruthy()
    const firstReason = candidate.review_reasons[0]
    expect(firstReason && screen.getByText(firstReason.message)).toBeTruthy()
    expect(screen.getByText(/Excede o orçamento em/)).toBeTruthy()
    expect(screen.queryByText('Recomendada')).toBeNull()
  })

  it('conta coincidências com a bancada sem dizer que foi construída a partir dela', () => {
    setup(recommended, { bench: { cpu: recommended.cpu.id, gpu: 'outra' } })
    expect(screen.getByText('1 de 2 peças da bancada coincidem')).toBeTruthy()
  })

  it('não mostra coincidências com a bancada vazia', () => {
    setup(recommended)
    expect(screen.queryByText(/coincid/)).toBeNull()
  })

  it('dispara as ações', async () => {
    const handlers = setup(recommended)
    await userEvent.click(screen.getByRole('button', { name: /^Levar para a bancada: Opção 1$/ }))
    expect(handlers.onApply).toHaveBeenCalledOnce()
    await userEvent.click(screen.getByRole('button', { name: 'Comparar: Opção 1' }))
    expect(handlers.onToggleCompare).toHaveBeenCalledOnce()
    await userEvent.click(screen.getByRole('button', { name: 'Por que esta configuração?' }))
    expect(handlers.onToggleExpanded).toHaveBeenCalledWith(true)
  })

  it('comparação cheia desabilita só as demais', () => {
    setup(recommended, { compareDisabled: true })
    expect(screen.getByRole('button', { name: 'Comparar: Opção 1' })).toHaveProperty('disabled', true)
  })
})

describe('Por que esta configuração?', () => {
  it('expõe verificações, código, motivo e método real da fonte', () => {
    setup(recommended, { expanded: true })
    for (const check of recommended.compatibility_checks) {
      expect(screen.getByText(`${check.code}: ${check.reason}`)).toBeTruthy()
    }
    const assessment = recommended.psu_assessment
    expect(screen.getByText(assessment.method)).toBeTruthy()
    expect(screen.getByText(`${assessment.code}: ${assessment.reason}`)).toBeTruthy()
    expect(screen.getByText(`${assessment.required_watts} W exigidos de ${assessment.psu_watts} W nominais`)).toBeTruthy()
    expect(screen.getAllByText(`${assessment.published_watts} W`).length).toBeGreaterThan(0)
    expect(screen.getAllByText(`${assessment.allowance_watts} W`).length).toBeGreaterThan(0)
    expect(screen.getAllByText('estimativa do modelo').length).toBeGreaterThan(0)
    expect(screen.getAllByText('valor publicado').length).toBeGreaterThan(0)
  })

  it('explica cada verificação em português', () => {
    setup(recommended, { expanded: true })
    expect(screen.getByText('O socket do processador e o da placa-mãe são iguais.')).toBeTruthy()
  })

  it('código desconhecido cai no texto da API', () => {
    setup({ ...recommended, compatibility_checks: [{ rule: 'ram', status: 'unknown', reason: 'texto novo da api', code: 'codigo_novo' }] }, { expanded: true })
    expect(screen.getByText('texto novo da api')).toBeTruthy()
    expect(screen.getByText('Não confirmada')).toBeTruthy()
  })

  it('oferece as lojas pelo redirecionamento do backend, com aviso de comissão', async () => {
    setup(recommended, { expanded: true })
    await userEvent.click(screen.getByRole('button', { name: 'Onde comprar' }))
    const offer = byId.get(recommended.cpu.id)?.prices[0]
    if (!offer) throw new Error('fixture sem oferta para a CPU')
    const link = screen.getByRole('link', { name: `Ver na loja ${offer.store}: ${recommended.cpu.name}` })
    expect(link.getAttribute('href')).toBe(`/r/${offer.id}`)
    expect(link.getAttribute('rel')).toBe('sponsored noopener')
    expect(screen.getByText(AFFILIATE_DISCLOSURE)).toBeTruthy()
  })
})

describe('CompareView', () => {
  it('compara preço, peças e estados, indicando o que é igual', () => {
    render(
      <MemoryRouter>
        <CompareView
          entries={[
            { config: recommended, position: 1 },
            { config: second, position: 2 },
          ]}
          budgetCents={500_000}
          onRemove={() => undefined}
          onClear={() => undefined}
        />
      </MemoryRouter>,
    )
    expect(screen.getByText('Duas configurações lado a lado')).toBeTruthy()
    expect(screen.getByText('OPÇÃO 01')).toBeTruthy()
    expect(screen.getByText('OPÇÃO 02')).toBeTruthy()
    expect(screen.getByText(recommendedTotal)).toBeTruthy()
    for (const title of ['Preço total', 'Em relação ao orçamento', 'Compatibilidade', 'Adequação da fonte', 'Estado financeiro', 'Processador', 'Placa-mãe', 'Memória RAM', 'Armazenamento', 'Placa de vídeo', 'Cooler', 'Gabinete', 'Fonte']) {
      expect(screen.getByRole('columnheader', { name: new RegExp(`^${title}`) })).toBeTruthy()
    }
    expect(screen.getAllByText(/igual nas duas/).length).toBeGreaterThan(0)
    expect(screen.getByText(/não fica salva/)).toBeTruthy()
  })

  it('com uma só, pede a segunda', () => {
    render(
      <MemoryRouter>
        <CompareView entries={[{ config: recommended, position: 1 }]} budgetCents={500_000} onRemove={() => undefined} onClear={() => undefined} />
      </MemoryRouter>,
    )
    expect(screen.getByText('Escolha mais uma configuração')).toBeTruthy()
  })
})
