import { render, screen, within } from '@testing-library/react'
import userEvent from '@testing-library/user-event'
import { MemoryRouter } from 'react-router-dom'
import { describe, expect, it, vi } from 'vitest'
import type { BuildConfigOut, ComponentOut, ReviewCandidateOut } from '../../api/dto'
import { parseCatalogResponse, parseRecommendResponse } from '../../api/guards'
import catalogFixture from '../../test/fixtures/catalog.json'
import recommendFixture from '../../test/fixtures/recommend-500000.json'
import reviewFixture from '../../test/fixtures/recommend-100000-review-only.json'
import { formatBRL } from '../../lib/money'
import { CompareView } from './CompareView'
import { ConfigCard } from './ConfigCard'

const catalog = parseCatalogResponse(catalogFixture)
const byId = new Map<string, ComponentOut>(catalog.components.map((component) => [component.id, component]))
const recommended = parseRecommendResponse(recommendFixture).configs[0] as BuildConfigOut
// A montagem recomendada muda com os preços, e nem toda placa exige versão da BIOS: o caso é montado aqui.
const withBios: BuildConfigOut = {
  ...recommended,
  cpu_support: { cpu_id: recommended.cpu.id, status: 'supported', min_bios: 'F10', bios_unlisted: false, source: 'manufacturer', source_url: 'https://fabricante.exemplo/lista-de-cpus', checked_at: '2026-12-22' },
  compatibility_checks: recommended.compatibility_checks.map((check) => (check.rule === 'cpu_motherboard' ? { ...check, code: 'cpu_supported_min_bios' } : check)),
}
// O preço muda a cada coleta do catálogo: o teste compara com a resposta do motor, e não com um número fixo.
const TOTAL = formatBRL(recommended.total_price_cents ?? 0)
const second = parseRecommendResponse(recommendFixture).configs[1] as BuildConfigOut
const candidate = parseRecommendResponse(reviewFixture).review_candidates[0] as ReviewCandidateOut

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
  it('confirma a disponibilidade quando nenhuma oferta tem problema', () => {
    setup(recommended, { expanded: true })
    expect(screen.getByText('Ofertas disponíveis na última observação')).toBeTruthy()
  })

  it('nunca apresenta oferta indisponível como disponível', () => {
    setup({ ...candidate, unavailable_component_ids: [candidate.cpu.id], availability_unknown_component_ids: [] }, { expanded: true })
    expect(screen.queryByText('Ofertas disponíveis na última observação')).toBeNull()
    expect(screen.getByText('Há oferta indisponível na última observação')).toBeTruthy()
    expect(screen.getAllByText('Oferta indisponível').length).toBeGreaterThan(0)
  })

  it('não trata estoque desconhecido como disponível', () => {
    setup({ ...candidate, unavailable_component_ids: [], availability_unknown_component_ids: [candidate.cpu.id] }, { expanded: true })
    expect(screen.queryByText('Ofertas disponíveis na última observação')).toBeNull()
    expect(screen.getByText('Há oferta sem informação de estoque')).toBeTruthy()
    expect(screen.getAllByText('Disponibilidade não informada').length).toBeGreaterThan(0)
  })

  it('mostra o aviso de preço aging sem tirar a recomendação', () => {
    setup({ ...recommended, price_freshness: 'aging', price_notice: 'Preço visto em 20/12, confira na loja', aging_price_component_ids: [recommended.cpu.id] })
    expect(screen.getByText('Recomendada')).toBeTruthy()
    expect(screen.getByText('Preço visto em 20/12, confira na loja')).toBeTruthy()
  })

  it('identifica a opção, o total e a diferença para o orçamento', () => {
    setup(recommended)
    expect(screen.getByRole('article', { name: 'Opção 1' })).toBeTruthy()
    expect(screen.getByText('OPÇÃO 01')).toBeTruthy()
    expect(screen.getByText(TOTAL)).toBeTruthy()
    expect(screen.getByText(`Sobram ${formatBRL(500_000 - (recommended.total_price_cents ?? 0))} do orçamento`)).toBeTruthy()
  })

  it('mostra os oito slots e os três estados independentes', () => {
    setup(recommended)
    const list = screen.getByRole('list', { name: 'Componentes da configuração' })
    expect(within(list).getAllByRole('listitem')).toHaveLength(8)
    expect(within(list).getByRole('link', { name: recommended.cpu.short_name }).getAttribute('href')).toBe(`/catalogo/${recommended.cpu.id}`)
    expect(screen.getByText('Compatibilidade confirmada')).toBeTruthy()
    expect(screen.getByText('Fonte adequada pela estimativa')).toBeTruthy()
    expect(screen.getByText('Dentro do orçamento')).toBeTruthy()
  })

  it('o preço de cada peça vem do catálogo e fica ausente sem ele', () => {
    setup(recommended, { catalogById: new Map() })
    expect(screen.queryByText(/KaBuM!|Amazon Brasil/)).toBeNull()
    expect(screen.getByText(TOTAL)).toBeTruthy()
  })

  it('cada peça diz se estava indisponível ou sem estoque informado', () => {
    const [cpuId, boardId] = [recommended.cpu.id, recommended.motherboard.id]
    const changed = new Map(byId)
    changed.set(cpuId, { ...(byId.get(cpuId) as ComponentOut), price_in_stock: false })
    changed.set(boardId, { ...(byId.get(boardId) as ComponentOut), price_in_stock: null })
    setup(recommended, { catalogById: changed })
    const slots = screen.getByRole('list', { name: 'Componentes da configuração' })
    expect(within(slots).getByText('Indisponível na última verificação')).toBeTruthy()
    expect(within(slots).getByText('Estoque não informado')).toBeTruthy()
  })

  it('estimativa nunca aparece como evidência confirmada', () => {
    setup(recommended)
    expect(screen.queryByText('Fonte confirmada')).toBeNull()
  })

  it('custo indeterminado mostra só o subtotal conhecido', () => {
    setup({ ...recommended, total_price_cents: null, known_subtotal_cents: 120_000, financial_status: 'indeterminate' })
    expect(screen.getAllByText('Custo indeterminado').length).toBeGreaterThan(0)
    expect(screen.getByText('Subtotal conhecido: R$ 1.200,00')).toBeTruthy()
    expect(screen.queryByText(TOTAL)).toBeNull()
  })

  it('sem GPU, explica que o processador tem vídeo integrado', () => {
    setup({ ...recommended, gpu: null })
    expect(screen.getByText(/tem vídeo integrado/)).toBeTruthy()
  })

  it('candidato em revisão traz os motivos do motor e o excesso', () => {
    setup(candidate, { budgetCents: 100_000 })
    expect(screen.getByText('CANDIDATO 01')).toBeTruthy()
    expect(screen.getByText('Ressalvas')).toBeTruthy()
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

  it('peça já tenho aparece sem preço nem loja, e o total vira falta comprar', async () => {
    setup(
      { ...recommended, owned_component_ids: [recommended.storage[0]?.id ?? '', recommended.psu.id] },
      { expanded: true },
    )
    expect(screen.getByText('Falta comprar')).toBeTruthy()
    expect(screen.getAllByText('Você já tem').length).toBeGreaterThan(0)
    await userEvent.click(screen.getByRole('button', { name: 'Onde comprar' }))
    expect(screen.queryByRole('link', { name: new RegExp(`Ver na loja.*${recommended.psu.short_name}`) })).toBeNull()
    expect(screen.getByRole('link', { name: `Ver na loja ${byId.get(recommended.cpu.id)?.price_store}: ${recommended.cpu.short_name}` })).toBeTruthy()
  })

  it('dispara as ações', async () => {
    const handlers = setup(recommended)
    await userEvent.click(screen.getByRole('button', { name: /^Levar para a bancada: Opção 1$/ }))
    expect(handlers.onApply).toHaveBeenCalledOnce()
    await userEvent.click(screen.getByRole('button', { name: 'Comparar: Opção 1' }))
    expect(handlers.onToggleCompare).toHaveBeenCalledOnce()
    await userEvent.click(screen.getByRole('button', { name: 'Por que essas peças?' }))
    expect(handlers.onToggleExpanded).toHaveBeenCalledWith(true)
  })

  it('comparação cheia desabilita só as demais', () => {
    setup(recommended, { compareDisabled: true })
    expect(screen.getByRole('button', { name: 'Comparar: Opção 1' })).toHaveProperty('disabled', true)
  })
})

describe('Por que essas peças?', () => {
  it('expõe verificações, código, motivo e método real da fonte', () => {
    setup(recommended, { expanded: true })
    for (const check of recommended.compatibility_checks) {
      expect(screen.getByText(`${check.code}: ${check.reason}`)).toBeTruthy()
    }
    const assessment = recommended.psu_assessment
    expect(screen.getByText(assessment.method)).toBeTruthy()
    expect(screen.getByText(`${assessment.code}: ${assessment.reason}`)).toBeTruthy()
    expect(screen.getByText(`${assessment.required_watts} W exigidos de ${assessment.psu_watts} W nominais`)).toBeTruthy()
    for (const watts of [assessment.published_watts, assessment.allowance_watts]) expect(screen.getAllByText(`${watts} W`).length).toBeGreaterThan(0)
    expect(screen.getAllByText('estimativa do modelo').length).toBeGreaterThan(0)
    expect(screen.getAllByText('valor publicado').length).toBeGreaterThan(0)
  })

  it('explica cada verificação em português', () => {
    setup(withBios, { expanded: true })
    expect(screen.getByText('O processador está na lista da placa-mãe, a partir de uma versão da BIOS.')).toBeTruthy()
  })

  it('mostra a BIOS mínima e a fonte da conferência do processador', () => {
    setup(withBios, { expanded: true })
    expect(screen.getByText(new RegExp(`BIOS ${withBios.cpu_support?.min_bios} ou mais nova`))).toBeTruthy()
    expect(screen.getByRole('link', { name: /lista do fabricante da placa-mãe/ }).getAttribute('href')).toBe(withBios.cpu_support?.source_url)
  })

  it('sem versão da BIOS publicada, não chama a página do fabricante de lista', () => {
    setup({ ...withBios, cpu_support: { ...withBios.cpu_support!, min_bios: null, bios_unlisted: true } }, { expanded: true })
    expect(screen.getByRole('link', { name: /página do fabricante da placa-mãe/ })).toBeTruthy()
    expect(screen.queryByRole('link', { name: /lista do fabricante da placa-mãe/ })).toBeNull()
  })

  it('diz de onde veio o cooler da caixa e conta o consumo dele', () => {
    setup(recommended, { expanded: true })
    expect(recommended.cooler).toBeNull()
    expect(screen.getByText('AMD Wraith Stealth: vem na caixa do processador.')).toBeTruthy()
    expect(screen.getByRole('link', { name: /anúncio do processador/ }).getAttribute('href')).toBe(recommended.cpu.included_cooler?.source_url)
    expect(screen.getByText(/AMD Wraith Stealth, da caixa do processador/)).toBeTruthy()
  })

  it('código desconhecido cai no texto da API', () => {
    setup({ ...recommended, compatibility_checks: [{ rule: 'ram', status: 'unknown', reason: 'texto novo da api', code: 'codigo_novo' }] }, { expanded: true })
    expect(screen.getByText('texto novo da api')).toBeTruthy()
    expect(screen.getByText('Não confirmada')).toBeTruthy()
  })

  it('oferece as lojas com a URL exata', async () => {
    setup(recommended, { expanded: true })
    await userEvent.click(screen.getByRole('button', { name: 'Onde comprar' }))
    const cpu = byId.get(recommended.cpu.id)
    const link = screen.getByRole('link', { name: `Ver na loja ${cpu?.price_store}: ${recommended.cpu.short_name}` })
    expect(link.getAttribute('href')).toBe(`/r/${cpu?.price_id}`)
    expect(link.getAttribute('rel')).toBe('sponsored noopener')
  })

  it('o botão da loja abre a oferta em destaque, e não a primeira da lista', async () => {
    const cpu = byId.get(recommended.cpu.id) as ComponentOut
    const imported = { ...(cpu.prices[0] as ComponentOut['prices'][number]), id: 'cpu-shopee', store: 'Shopee', price_cents: 6_601, import_tax_cents: 1_320 }
    const changed = new Map(byId)
    changed.set(cpu.id, { ...cpu, price_id: 'cpu-shopee', price_store: 'Shopee', price_cents: 6_601, import_tax_cents: 1_320, prices: [...cpu.prices, imported] })
    setup(recommended, { expanded: true, catalogById: changed })
    await userEvent.click(screen.getByRole('button', { name: 'Onde comprar' }))
    expect(screen.getByRole('link', { name: `Ver na loja Shopee: ${cpu.short_name}` }).getAttribute('href')).toBe('/r/cpu-shopee')
  })

  it('em "Onde comprar", cada oferta mostra a origem e a data da verificação (C-02)', async () => {
    const cpuId = recommended.cpu.id
    const changed = new Map(byId)
    changed.set(cpuId, { ...(byId.get(cpuId) as ComponentOut), price_origin: 'manual', price_updated_at: '2026-11-01T13:45:17Z' })
    setup(recommended, { expanded: true, catalogById: changed })
    const toggle = screen.getByRole('button', { name: 'Onde comprar' })
    await userEvent.click(toggle)
    const offers = document.getElementById(toggle.getAttribute('aria-controls') ?? '') as HTMLElement
    expect(within(offers).getByText(/Amazon Brasil · visto na loja em 01\/11\/2026/)).toBeTruthy()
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
    expect(screen.getByText(TOTAL)).toBeTruthy()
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
