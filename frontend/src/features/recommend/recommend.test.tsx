import type { PriceOut } from '../../api/dto'
import { render, renderHook, screen, waitFor } from '@testing-library/react'
import { StrictMode } from 'react'
import { MemoryRouter } from 'react-router-dom'
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest'
import type { RecommendParams } from '../../api/endpoints'
import { parseRecommendResponse } from '../../api/guards'
import { makeComponent } from '../../test/factories'
import { resetStores, jsonResponse } from '../../test/helpers'
import recommendFixture from '../../test/fixtures/recommend-500000.json'
import kitFixture from '../../test/fixtures/recommend-90000-kit.json'
import reviewFixture from '../../test/fixtures/recommend-100000-review-only.json'
import { configEyebrow, configLabel, configSlotRows, configToBuildSlots, configToOwnedSlots, countBenchMatches, suggestBudget } from './configHelpers'
import { catalogFor } from '../catalog/price'
import { PickSheet } from './PickSheet'
import { configNotices, kitCategories, listText, pixTotal, sellersText, sheetRows } from './pickSummary'
import { parseBuildConfig, parseCatalogResponse } from '../../api/guards'
import catalogFixture from '../../test/fixtures/catalog.json'
import { formatBRL } from '../../lib/money'
import { useRecommend } from './useRecommend'

const recommended = parseRecommendResponse(recommendFixture)
const reviewOnly = parseRecommendResponse(reviewFixture)
const firstConfig = recommended.configs[0]
if (!firstConfig) throw new Error('fixture sem configuração')

describe('configHelpers', () => {
  it('apresenta sempre os oito slots, na ordem da bancada', () => {
    const rows = configSlotRows(firstConfig)
    expect(rows.map((row) => row.slot)).toEqual(['cpu', 'motherboard', 'ram', 'storage', 'gpu', 'cooler', 'case', 'psu'])
    expect(configSlotRows({ ...firstConfig, gpu: null }).find((row) => row.slot === 'gpu')?.components).toEqual([])
  })

  it('leva uma peça por slot para a bancada', () => {
    const slots = configToBuildSlots(firstConfig)
    expect(slots.cpu).toBe(firstConfig.cpu.id)
    expect(slots.psu).toBe(firstConfig.psu.id)
    expect(Object.keys(slots)).toHaveLength(8 - Number(firstConfig.gpu === null) - Number(firstConfig.cooler === null))
  })

  it('conta coincidências só por id', () => {
    expect(countBenchMatches(firstConfig, {})).toBe(0)
    expect(countBenchMatches(firstConfig, { cpu: firstConfig.cpu.id, ram: 'outra' })).toBe(1)
    expect(countBenchMatches(firstConfig, configToBuildSlots(firstConfig))).toBe(8 - Number(firstConfig.gpu === null) - Number(firstConfig.cooler === null))
  })

  it('numera recomendadas e candidatos de forma distinta', () => {
    expect(configLabel(firstConfig, 3)).toBe('Opção 3')
    expect(configEyebrow(firstConfig, 3)).toBe('OPÇÃO 03')
    const candidate = reviewOnly.review_candidates[0]
    expect(candidate && configLabel(candidate, 3)).toBe('Candidato 3')
  })
})

describe('peças já tenho no resultado', () => {
  const ownedIds = [firstConfig.storage[0]?.id, firstConfig.psu.id, firstConfig.case.id].filter((id): id is string => id !== undefined)
  const ownedConfig = { ...firstConfig, owned_component_ids: ownedIds }

  it('converte os ids da resposta para slots da bancada', () => {
    expect(configToOwnedSlots(ownedConfig)).toEqual(['storage', 'case', 'psu'])
    expect(configToOwnedSlots(firstConfig)).toEqual([])
  })

  it('a folha marca a peça como já tenho, sem preço nem PIX', () => {
    const catalog = parseCatalogResponse(catalogFixture)
    const byId = new Map(catalog.components.map((component) => [component.id, component]))
    const rows = sheetRows(ownedConfig, byId)
    const ownedRows = rows.filter((row) => row.owned)
    expect(ownedRows.map((row) => row.id).sort()).toEqual([...ownedConfig.owned_component_ids].sort())
    expect(ownedRows.every((row) => row.cents === null)).toBe(true)
    const text = listText('Título', rows, 100_000, 'https://exemplo.test/x')
    expect(text).toContain('você já tem')
    expect(text).toContain('Falta comprar: R$ 1.000,00')
    const pix = pixTotal(rows)
    if (pix) {
      const paidCents = rows.filter((row) => !row.owned).reduce((sum, row) => sum + (row.cents ?? 0), 0)
      expect(pix.cents).toBeLessThanOrEqual(paidCents)
    }
  })

  it('no modo PIX, a folha usa a oferta do PIX e ainda sabe o total no cartão', () => {
    const catalog = parseCatalogResponse(catalogFixture)
    const byId = new Map(catalog.components.map((component) => [component.id, component]))
    const rows = sheetRows(firstConfig, catalogFor(byId, { pix: true, safe: false, work: false }))
    const sum = rows.reduce((total, row) => total + (row.cents ?? 0), 0)
    const pix = pixTotal(rows)
    expect(pix?.cents).toBe(sum)
    expect(pix?.cardCents).toBeGreaterThan(sum)
    // A loja mostrada é a da oferta escolhida para o PIX, que pode não ser a mais barata no cartão.
    for (const row of rows) if (row.entry) expect(row.entry.price_id).toBe(byId.get(row.id)?.pix_price_id)
    expect(listText('Título', rows, sum, 'https://exemplo.test/x', [], true)).toContain('Total no PIX: ')
  })

  it('no modo seguro, só valem ofertas da própria loja ou de loja oficial, e a folha diz quem vende', () => {
    const catalog = parseCatalogResponse(catalogFixture)
    const byId = new Map(catalog.components.map((component) => [component.id, component]))
    const safe = catalogFor(byId, { pix: false, safe: true, work: false })
    for (const component of safe.values()) {
      const offer = component.prices.find((price) => price.id === component.price_id)
      expect(component.price_cents === null || ['store', 'official'].includes(offer?.sold_by ?? ''), component.id).toBe(true)
    }
    const rows = sheetRows(firstConfig, byId)
    const sold = (...sellers: PriceOut['sold_by'][]) =>
      rows.filter((row) => row.entry).slice(0, sellers.length).map((row, index) => ({ ...row, entry: { ...row.entry!, prices: row.entry!.prices.map((price) => ({ ...price, sold_by: sellers[index] ?? null })) } }))
    expect(sellersText(sold('store', 'store'))).toBe('Todas as peças são vendidas pela própria loja.')
    expect(sellersText(sold('store', 'official'))).toMatch(/^Todas as peças são vendidas pela própria loja ou por lojas oficiais dentro da .+\.$/)
    expect(sellersText(sold('official', 'official'))).toMatch(/^Todas as peças são vendidas por lojas oficiais dentro da /)
    expect(sellersText(sold('store', 'partner', null))).toBe('1 de 3 peças é vendida por um parceiro dentro da loja: olhe a avaliação do vendedor antes de pagar. Em 1 de 3, não deu para saber quem vende.')
    expect(sellersText(sold('store', 'partner', 'partner'))).toContain('2 de 3 peças são vendidas por parceiros dentro da loja')
    expect(sellersText([])).toBeNull()
  })

  it('resposta antiga sem owned_component_ids vale lista vazia', () => {
    const parsed = parseBuildConfig({ ...firstConfig })
    expect(parsed.owned_component_ids).toEqual(firstConfig.owned_component_ids)
    const legacy = { ...firstConfig } as Record<string, unknown>
    delete legacy['owned_component_ids']
    expect(parseBuildConfig(legacy).owned_component_ids).toEqual([])
  })
})

describe('kit no resultado', () => {
  const catalog = parseCatalogResponse(catalogFixture)
  const byId = new Map(catalog.components.map((component) => [component.id, component]))
  const config = parseBuildConfig(kitFixture.picks[0]?.config)
  const { kit } = config
  if (!kit) throw new Error('fixture sem kit')

  it('o processador leva o preço e o link do kit; o resto dele vem junto', () => {
    const rows = sheetRows(config, byId)
    expect(rows.reduce((sum, row) => sum + (row.cents ?? 0), 0)).toBe(config.total_price_cents)
    const lead = rows.find((row) => row.kit === 'lead')
    expect(lead?.id).toBe(config.cpu.id)
    expect(lead?.entry?.price_id).toBe(kit.offer.id)
    expect(rows.filter((row) => row.kit === 'part').map((row) => row.id).sort()).toEqual(kit.component_ids.filter((id) => id !== config.cpu.id).sort())
    expect(kitCategories(rows)).toBe('processador, placa-mãe, memória RAM e cooler')
    // Nenhuma dessas peças é vendida avulsa: não há troca possível.
    expect(rows.filter((row) => row.kit).every((row) => row.swapCents === null)).toBe(true)
    expect(listText('Título', rows, config.total_price_cents, 'https://exemplo.test/x')).toContain('vem no kit')
    // O kit conta como uma compra.
    expect(sellersText(rows)).toMatch(/de 4 anúncios/)
  })

  it('a troca desconta as outras peças do kit compradas avulsas', () => {
    const loose = (id: string, cents: number) => [id, makeComponent({ id, price_cents: cents, price_currency: 'BRL' })] as const
    const [first, ...others] = kit.component_ids
    const prices = new Map([...byId, ...others.map((id) => loose(id, 1_000))])
    const row = sheetRows(config, prices).find((candidate) => candidate.id === first)
    expect(row?.swapCents).toBe(kit.offer.price_cents - others.length * 1_000)
  })

  it('os botões procuram o kit inteiro, e o que vem nele não tem botão para não ser comprado duas vezes', () => {
    render(<MemoryRouter><PickSheet title="Lista" config={config} budgetCents={90_000} catalogById={byId} /></MemoryRouter>)
    const searches = screen.getAllByRole('link', { name: /^Buscar na ?Amazon/ }).map((link) => new URL(link.getAttribute('href')!).searchParams.get('k')!)
    expect(searches.filter((query) => query.startsWith('Kit '))).toEqual(['Kit Core i5-3470 Placa H61 DDR3 8 GB DDR3'])
    expect(searches).toHaveLength(sheetRows(config, byId).filter((row) => row.kit !== 'part').length)
  })

  it('diz quanto custa o mesmo PC sem o risco e leva até ele', () => {
    const pick = parseRecommendResponse(kitFixture).picks[0]
    if (!pick?.without_risk || pick.config.total_price_cents === null) throw new Error('fixture sem alternativa')
    render(<MemoryRouter><PickSheet title="Lista" config={pick.config} budgetCents={90_000} catalogById={byId} withoutRisk={pick.without_risk} /></MemoryRouter>)
    expect(screen.getByText(/Sem esse risco/).textContent).toContain(formatBRL(pick.without_risk.total_price_cents - pick.config.total_price_cents))
    expect(screen.getByRole('link', { name: 'Ver esse PC' }).getAttribute('href')).toContain(encodeURIComponent(pick.without_risk.component_ids.join(',')))
  })

  it('a folha escreve todos os riscos e não diz que está tudo confirmado', () => {
    render(<MemoryRouter><PickSheet title="Lista" config={config} budgetCents={90_000} catalogById={byId} /></MemoryRouter>)
    // Uma vez só: a frase curta é o título da caixa com os riscos inteiros.
    expect(screen.getAllByText(/^Tem risco:/)).toHaveLength(1)
    expect(kit.risks.length).toBeGreaterThan(0)
    for (const risk of kit.risks) expect(screen.getByText(risk)).toBeTruthy()
    expect(screen.queryByText(/confirmam que elas funcionam juntas/)).toBeNull()
  })
})

describe('risco sempre antes do total', () => {
  const byId = new Map(parseCatalogResponse(catalogFixture).components.map((component) => [component.id, component]))
  const risky = parseBuildConfig(kitFixture.picks[0]?.config)
  const isBefore = (first: Element, second: Element) => Boolean(first.compareDocumentPosition(second) & Node.DOCUMENT_POSITION_FOLLOWING)

  it('a folha de exemplo escreve o risco do kit e os avisos', () => {
    const config = { ...risky, cpu_support: { ...risky.cpu_support!, min_bios: 'F10', bios_unlisted: false } }
    render(<MemoryRouter><PickSheet sample title="Exemplo" config={config} budgetCents={90_000} catalogById={byId} /></MemoryRouter>)
    const total = screen.getByText(formatBRL(config.total_price_cents ?? 0), { selector: 'strong' })
    const risks = config.kit?.risks ?? []
    expect(risks.length).toBeGreaterThan(0)
    for (const text of [...risks, ...configNotices(config)]) expect(isBefore(screen.getByText(text), total), text).toBe(true)
    expect(configNotices(config).length).toBeGreaterThan(0)
  })

  it('a lista copiada põe os avisos antes do total', () => {
    const lines = listText('Título', sheetRows(risky, byId), risky.total_price_cents, 'https://exemplo.test/x', ['Risco: BIOS beta']).split('\n')
    expect(lines.indexOf('Risco: BIOS beta')).toBeGreaterThan(0)
    expect(lines.indexOf('Risco: BIOS beta')).toBeLessThan(lines.findIndex((line) => line.startsWith('Total: ')))
  })
})

describe('folha nova: risco antes do botão, WhatsApp e antes de pagar', () => {
  const byId = new Map(parseCatalogResponse(catalogFixture).components.map((component) => [component.id, component]))
  const risky = parseBuildConfig(kitFixture.picks[0]?.config)
  const isBefore = (first: Element, second: Element) => Boolean(first.compareDocumentPosition(second) & Node.DOCUMENT_POSITION_FOLLOWING)

  it('a frase do risco e todos os riscos vêm antes do primeiro botão de compra', () => {
    render(<MemoryRouter><PickSheet title="Lista" config={risky} budgetCents={90_000} catalogById={byId} /></MemoryRouter>)
    const firstButton = screen.getAllByRole('link', { name: /^Buscar na / })[0]!
    expect(firstButton.textContent).toMatch(/^Buscar na /)
    const lead = screen.getByRole('heading', { name: /^Tem risco:/ })
    expect(lead.textContent).toContain(risky.kit?.risk_summary ?? '')
    expect(isBefore(lead, firstButton)).toBe(true)
    for (const risk of risky.kit?.risks ?? []) expect(isBefore(screen.getByText(risk), firstButton), risk).toBe(true)
  })

  it('o preço de referência diz de onde veio, à vista', () => {
    render(<MemoryRouter><PickSheet title="Lista" config={risky} budgetCents={90_000} catalogById={byId} /></MemoryRouter>)
    const source = screen.getAllByRole('link', { name: /visto na / })[0]!
    expect(source.textContent).toMatch(/^Preço visto na /)
    expect(source.closest('[data-tela]')?.getAttribute('data-tela')).toBe('folha')
  })

  it('manda no WhatsApp o link fixo da lista, não o da página de orçamento', () => {
    render(<MemoryRouter><PickSheet title="Lista" config={risky} budgetCents={90_000} catalogById={byId} /></MemoryRouter>)
    const href = new URL(screen.getByRole('link', { name: /Mandar no WhatsApp/ }).getAttribute('href')!)
    expect(href.hostname).toBe('wa.me')
    const text = href.searchParams.get('text')!
    expect(text).toContain('/montar/lista?')
    expect(text).toContain('utm_source=whatsapp')
    expect(text).toContain(formatBRL(risky.total_price_cents ?? 0))
  })

  it('"Antes de pagar" fica recolhido e, aberto, traz o checklist do kit e o Windows 11 explicado', async () => {
    const user = (await import('@testing-library/user-event')).default
    render(<MemoryRouter><PickSheet title="Lista" config={risky} budgetCents={90_000} catalogById={byId} /></MemoryRouter>)
    const toggle = screen.getByRole('button', { name: /Antes de pagar/ })
    expect(toggle.getAttribute('aria-expanded')).toBe('false')
    expect(screen.queryByText(/Grave um vídeo abrindo a caixa/)).toBeNull()
    await user.click(toggle)
    expect(screen.getByText(/Grave um vídeo abrindo a caixa/)).toBeTruthy()
    expect(screen.getByText(/7 dias depois de receber/)).toBeTruthy()
    expect(screen.getByText(/O Windows 10 recebe atualização de segurança grátis até 12\/10\/2027/)).toBeTruthy()
    expect(screen.getByRole('heading', { name: 'O que não entra nesta conta' })).toBeTruthy()
  })

  it('a lista copiada leva o que fica fora da conta e a data dos preços', () => {
    const text = listText('Título', sheetRows(risky, byId), risky.total_price_cents, 'https://exemplo.test/x', [], false, ['Frete: à parte.'], '24/12/2026')
    const lines = text.split('\n')
    expect(lines).toContain('Fora da conta:')
    expect(lines).toContain('Frete: à parte.')
    expect(lines.indexOf('Fora da conta:')).toBeGreaterThan(lines.findIndex((line) => line.startsWith('Total: ')))
    expect(text).toContain('Preços vistos em 24/12/2026')
    expect(lines.at(-1)).toBe('https://exemplo.test/x')
  })
})

describe('suggestBudget', () => {
  const [base] = reviewOnly.review_candidates
  if (!base) throw new Error('fixture sem candidato')
  const overReason = { code: 'over_budget', message: 'x', rule: null, component_ids: [] }
  const conflictReason = { code: 'spec_conflict', message: 'y', rule: null, component_ids: [] }

  it('usa o total devolvido pelo backend', () => {
    const suggestion = suggestBudget(reviewOnly.review_candidates)
    const firstOver = reviewOnly.review_candidates.find((candidate) => candidate.financial_status === 'over_budget')
    expect(suggestion?.cents).toBe(firstOver?.total_price_cents)
  })

  it('prefere candidato cujo único motivo é o orçamento', () => {
    const suggestion = suggestBudget([
      { ...base, total_price_cents: 100, financial_status: 'over_budget', review_reasons: [overReason, conflictReason] },
      { ...base, total_price_cents: 200, financial_status: 'over_budget', review_reasons: [overReason] },
    ])
    expect(suggestion).toEqual({ cents: 200, onlyOverBudget: true })
  })

  it('avisa quando há outros motivos', () => {
    const suggestion = suggestBudget([{ ...base, total_price_cents: 100, financial_status: 'over_budget', review_reasons: [overReason, conflictReason] }])
    expect(suggestion).toEqual({ cents: 100, onlyOverBudget: false })
  })

  it('não sugere sem total conhecido acima do orçamento', () => {
    expect(suggestBudget([])).toBeNull()
    expect(suggestBudget([{ ...base, total_price_cents: null, financial_status: 'indeterminate' }])).toBeNull()
    expect(suggestBudget([{ ...base, total_price_cents: 100, financial_status: 'within_budget' }])).toBeNull()
  })
})

describe('useRecommend', () => {
  beforeEach(() => resetStores())
  afterEach(() => vi.unstubAllGlobals())

  function pendingFetch() {
    const resolvers: Array<(response: Response) => void> = []
    const signals: AbortSignal[] = []
    const fetchMock = vi.fn(
      (_input: RequestInfo | URL, init?: RequestInit) =>
        new Promise<Response>((resolve, reject) => {
          resolvers.push(resolve)
          if (init?.signal) {
            signals.push(init.signal)
            init.signal.addEventListener('abort', () => reject(new DOMException('abortado', 'AbortError')))
          }
        }),
    )
    vi.stubGlobal('fetch', fetchMock)
    return { fetchMock, resolvers, signals }
  }

  const params = (budgetCents: number, configPage = 1): RecommendParams => ({ budgetCents, configPage })

  it('fica ocioso sem consulta', () => {
    const { result } = renderHook(() => useRecommend(null))
    expect(result.current.status).toBe('idle')
  })

  it('StrictMode não duplica a requisição', async () => {
    const { fetchMock, resolvers } = pendingFetch()
    const query = params(300_000)
    const { result } = renderHook(() => useRecommend(query), { wrapper: StrictMode })
    expect(result.current.status).toBe('loading')
    await waitFor(() => expect(fetchMock).toHaveBeenCalled())
    await Promise.resolve()
    expect(fetchMock).toHaveBeenCalledTimes(1)
    resolvers[0]?.(jsonResponse(recommendFixture))
    await waitFor(() => expect(result.current.status).toBe('success'))
    expect(result.current.data?.configs).toHaveLength(recommended.configs.length)
  })

  it('consultas idênticas compartilham a requisição', async () => {
    const { fetchMock, resolvers } = pendingFetch()
    const query = params(300_000)
    const first = renderHook(() => useRecommend(query))
    const second = renderHook(() => useRecommend({ ...query }))
    await waitFor(() => expect(fetchMock).toHaveBeenCalled())
    expect(fetchMock).toHaveBeenCalledTimes(1)
    resolvers[0]?.(jsonResponse(recommendFixture))
    await waitFor(() => expect(first.result.current.status).toBe('success'))
    await waitFor(() => expect(second.result.current.status).toBe('success'))
  })

  it('trocar de consulta cancela a anterior e ignora sua resposta', async () => {
    const { fetchMock, resolvers, signals } = pendingFetch()
    const first = params(100_000)
    const second = params(300_000)
    const { result, rerender } = renderHook(({ query }) => useRecommend(query), { initialProps: { query: first } })
    await waitFor(() => expect(fetchMock).toHaveBeenCalledTimes(1))
    rerender({ query: second })
    await waitFor(() => expect(fetchMock).toHaveBeenCalledTimes(2))
    await waitFor(() => expect(signals[0]?.aborted).toBe(true))
    expect(result.current.status).toBe('loading')
    expect(result.current.data).toBeNull()
    resolvers[1]?.(jsonResponse(recommendFixture))
    await waitFor(() => expect(result.current.status).toBe('success'))
  })

  it('mantém os dados anteriores ao trocar de página do mesmo orçamento', async () => {
    const { fetchMock, resolvers } = pendingFetch()
    const pageOne = params(300_000, 1)
    const pageTwo = params(300_000, 2)
    const { result, rerender } = renderHook(({ query }) => useRecommend(query), { initialProps: { query: pageOne } })
    await waitFor(() => expect(fetchMock).toHaveBeenCalledTimes(1))
    resolvers[0]?.(jsonResponse(recommendFixture))
    await waitFor(() => expect(result.current.status).toBe('success'))
    rerender({ query: pageTwo })
    expect(result.current.status).toBe('loading')
    expect(result.current.isFetching).toBe(true)
    expect(result.current.data).not.toBeNull()
  })

  it('reutiliza o cache sem nova requisição', async () => {
    const { fetchMock, resolvers } = pendingFetch()
    const query = params(300_000)
    const first = renderHook(() => useRecommend(query))
    await waitFor(() => expect(fetchMock).toHaveBeenCalledTimes(1))
    resolvers[0]?.(jsonResponse(recommendFixture))
    await waitFor(() => expect(first.result.current.status).toBe('success'))
    first.unmount()
    const again = renderHook(() => useRecommend({ ...query }))
    expect(again.result.current.status).toBe('success')
    await Promise.resolve()
    expect(fetchMock).toHaveBeenCalledTimes(1)
  })

  it('erro não entra no cache e retry refaz a chamada', async () => {
    const fetchMock = vi.fn(async () => jsonResponse({ error_code: 'HTTP_500', message: 'x', details: null }, 500))
    vi.stubGlobal('fetch', fetchMock)
    const query = params(300_000)
    const { result } = renderHook(() => useRecommend(query))
    await waitFor(() => expect(result.current.status).toBe('error'))
    expect(result.current.failure?.kind).toBe('http')
    fetchMock.mockImplementation(async () => jsonResponse(recommendFixture))
    result.current.retry()
    await waitFor(() => expect(result.current.status).toBe('success'))
    expect(fetchMock).toHaveBeenCalledTimes(2)
  })
})
