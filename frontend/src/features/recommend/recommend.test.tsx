import { renderHook, waitFor } from '@testing-library/react'
import { StrictMode } from 'react'
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest'
import type { RecommendParams } from '../../api/endpoints'
import { parseRecommendResponse } from '../../api/guards'
import { resetStores, jsonResponse } from '../../test/helpers'
import recommendFixture from '../../test/fixtures/recommend-500000.json'
import reviewFixture from '../../test/fixtures/recommend-100000-review-only.json'
import { configEyebrow, configLabel, configSlotRows, configToBuildSlots, countBenchMatches, suggestBudget } from './configHelpers'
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
    expect(Object.keys(slots)).toHaveLength(firstConfig.gpu ? 8 : 7)
  })

  it('conta coincidências só por id', () => {
    expect(countBenchMatches(firstConfig, {})).toBe(0)
    expect(countBenchMatches(firstConfig, { cpu: firstConfig.cpu.id, ram: 'outra' })).toBe(1)
    expect(countBenchMatches(firstConfig, configToBuildSlots(firstConfig))).toBe(firstConfig.gpu ? 8 : 7)
  })

  it('numera recomendadas e candidatos de forma distinta', () => {
    expect(configLabel(firstConfig, 3)).toBe('Opção 3')
    expect(configEyebrow(firstConfig, 3)).toBe('OPÇÃO 03')
    const candidate = reviewOnly.review_candidates[0]
    expect(candidate && configLabel(candidate, 3)).toBe('Candidato 3')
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
