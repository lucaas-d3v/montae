import { describe, expect, it, vi } from 'vitest'
import type { ComponentOut, KitOut } from '../../api/dto'
import type { Slot } from '../../lib/ids'
import { makeComponent } from '../../test/factories'
import { INITIAL_SNAPSHOT, buildReducer, initialState, type BuildSnapshot } from './buildReducer'
import { createBuildStore } from './buildStore'
import { STORAGE_KEY, STORAGE_VERSION, loadBuild, parseStored, saveBuild } from './persistence'
import { computeSubtotal, resolveSlots } from './subtotal'

const state = initialState()

describe('buildReducer', () => {
  it('coloca, troca e remove sem afetar as demais peças', () => {
    let next = buildReducer(state, { type: 'setSlot', slot: 'cpu', componentId: 'cpu-a', name: 'A' })
    next = buildReducer(next, { type: 'setSlot', slot: 'ram', componentId: 'ram-a', name: 'R' })
    next = buildReducer(next, { type: 'setSlot', slot: 'cpu', componentId: 'cpu-b', name: 'B' })
    expect(next.slots).toEqual({ cpu: 'cpu-b', ram: 'ram-a' })
    next = buildReducer(next, { type: 'removeSlot', slot: 'cpu', name: 'B' })
    expect(next.slots).toEqual({ ram: 'ram-a' })
    expect(next.announcement).toContain('removido')
  })

  it('ação sem efeito devolve o mesmo estado', () => {
    const filled = buildReducer(state, { type: 'setSlot', slot: 'cpu', componentId: 'cpu-a', name: 'A' })
    expect(buildReducer(filled, { type: 'setSlot', slot: 'cpu', componentId: 'cpu-a', name: 'A' })).toBe(filled)
    expect(buildReducer(state, { type: 'removeSlot', slot: 'cpu', name: 'A' })).toBe(state)
    expect(buildReducer(state, { type: 'setBudget', budgetCents: null })).toBe(state)
    expect(buildReducer(state, { type: 'clear' })).toBe(state)
    expect(buildReducer(state, { type: 'undo' })).toBe(state)
  })

  it('aplicar configuração guarda a origem e permite desfazer', () => {
    const manual = buildReducer(state, { type: 'setSlot', slot: 'gpu', componentId: 'gpu-a', name: 'G' })
    const applied = buildReducer(manual, { type: 'applyConfig', configId: 'c1', budgetCents: 300_000, slots: { cpu: 'cpu-x' }, label: 'Opção 1' })
    expect(applied.origin).toEqual({ type: 'config', configId: 'c1', budgetCents: 300_000 })
    expect(applied.slots).toEqual({ cpu: 'cpu-x' })
    const undone = buildReducer(applied, { type: 'undo' })
    expect(undone.slots).toEqual({ gpu: 'gpu-a' })
    expect(undone.origin).toEqual({ type: 'manual' })
    expect(undone.undo).toBeNull()
  })

  it('alterar uma peça desfaz o vínculo com a configuração do motor', () => {
    const applied = buildReducer(state, { type: 'applyConfig', configId: 'c1', budgetCents: 1, slots: { cpu: 'cpu-x', ram: 'ram-x' }, label: 'Opção 1' })
    expect(buildReducer(applied, { type: 'setSlot', slot: 'cpu', componentId: 'cpu-y', name: 'Y' }).origin).toEqual({ type: 'manual' })
    expect(buildReducer(applied, { type: 'removeSlot', slot: 'ram', name: 'R' }).origin).toEqual({ type: 'manual' })
  })

  it('alternar já tenho marca e desmarca a peça do slot', () => {
    const filled = buildReducer(state, { type: 'setSlot', slot: 'storage', componentId: 'st-a', name: 'SSD A' })
    const owned = buildReducer(filled, { type: 'toggleOwned', slot: 'storage', name: 'SSD A' })
    expect(owned.owned).toEqual(['storage'])
    expect(owned.announcement).toContain('já tenho')
    const back = buildReducer(owned, { type: 'toggleOwned', slot: 'storage', name: 'SSD A' })
    expect(back.owned).toEqual([])
    expect(back.announcement).toContain('vou comprar')
    // Slot vazio não tem o que alternar.
    expect(buildReducer(state, { type: 'toggleOwned', slot: 'storage', name: 'SSD A' })).toBe(state)
  })

  it('trocar ou remover a peça limpa a marcação já tenho do slot', () => {
    let next = buildReducer(state, { type: 'setSlot', slot: 'storage', componentId: 'st-a', name: 'SSD A' })
    next = buildReducer(next, { type: 'toggleOwned', slot: 'storage', name: 'SSD A' })
    next = buildReducer(next, { type: 'setSlot', slot: 'storage', componentId: 'st-b', name: 'SSD B' })
    expect(next.owned).toEqual([])
    next = buildReducer(next, { type: 'toggleOwned', slot: 'storage', name: 'SSD B' })
    expect(buildReducer(next, { type: 'removeSlot', slot: 'storage', name: 'SSD B' }).owned).toEqual([])
  })

  it('aplicar configuração guarda as peças já tenho dela', () => {
    const applied = buildReducer(state, { type: 'applyConfig', configId: 'c1', budgetCents: 1, slots: { cpu: 'cpu-x', storage: 'st-x' }, owned: ['storage'], label: 'Opção 1' })
    expect(applied.owned).toEqual(['storage'])
    // Sem o campo, nenhuma peça marcada (chamadas antigas).
    const plain = buildReducer(state, { type: 'applyConfig', configId: 'c1', budgetCents: 1, slots: { storage: 'st-x' }, label: 'Opção 1' })
    expect(plain.owned).toEqual([])
  })

  it('limpar preserva o orçamento e pode ser desfeito', () => {
    const filled = buildReducer({ ...state, budgetCents: 100 }, { type: 'setSlot', slot: 'cpu', componentId: 'cpu-a', name: 'A' })
    const cleared = buildReducer(filled, { type: 'clear' })
    expect(cleared.slots).toEqual({})
    expect(cleared.budgetCents).toBe(100)
    expect(buildReducer(cleared, { type: 'undo' }).slots).toEqual({ cpu: 'cpu-a' })
  })
})

describe('persistência', () => {
  const snapshot: BuildSnapshot = { budgetCents: 300_000, slots: { cpu: 'cpu-a' }, owned: [], origin: { type: 'manual' } }

  it('salva e carrega com versão', () => {
    saveBuild(snapshot)
    const raw = window.sessionStorage.getItem(STORAGE_KEY)
    expect(JSON.parse(String(raw)).version).toBe(STORAGE_VERSION)
    expect(loadBuild()).toEqual(snapshot)
  })

  it('salva e carrega as peças já tenho', () => {
    const withOwned: BuildSnapshot = { budgetCents: 300_000, slots: { cpu: 'cpu-a', storage: 'st-a' }, owned: ['storage'], origin: { type: 'manual' } }
    saveBuild(withOwned)
    expect(JSON.parse(String(window.sessionStorage.getItem(STORAGE_KEY))).owned).toEqual(['storage'])
    expect(loadBuild()).toEqual(withOwned)
  })

  it('guarda as escolhas da consulta, também na origem, e ignora uma forma inválida sem perder a bancada', () => {
    const buying = { pix: true, safe: false, work: true }
    const store = createBuildStore(INITIAL_SNAPSHOT)
    store.dispatch({ type: 'setBuying', buying })
    store.dispatch({ type: 'applyConfig', configId: 'c1', budgetCents: 300_000, slots: { cpu: 'cpu-a' }, label: 'Opção 1' })
    expect(loadBuild().buying).toEqual(buying)
    // Mudar a escolha depois não muda a consulta de onde a montagem veio.
    store.dispatch({ type: 'setBuying', buying: { ...buying, work: false } })
    expect(loadBuild().origin).toEqual({ type: 'config', configId: 'c1', budgetCents: 300_000, buying })

    expect(parseStored(JSON.stringify({ ...snapshot, version: STORAGE_VERSION, buying: 'pix' }))).toEqual(snapshot)
  })

  it('montagem salva no formato antigo, sem owned, abre com tudo para comprar', () => {
    const raw = JSON.stringify({ version: 1, budgetCents: 300_000, slots: { cpu: 'cpu-a' }, origin: { type: 'manual' } })
    expect(parseStored(raw)).toEqual({ budgetCents: 300_000, slots: { cpu: 'cpu-a' }, owned: [], origin: { type: 'manual' } })
  })

  it('não persiste undo nem anúncio', () => {
    const store = createBuildStore(INITIAL_SNAPSHOT)
    store.dispatch({ type: 'setSlot', slot: 'cpu', componentId: 'cpu-a', name: 'A' })
    expect(Object.keys(JSON.parse(String(window.sessionStorage.getItem(STORAGE_KEY)))).sort()).toEqual(['budgetCents', 'origin', 'slots', 'version'])
  })

  it.each([
    ['JSON inválido', '{quebrado'],
    ['versão antiga', JSON.stringify({ ...snapshot, version: 0 })],
    ['versão futura', JSON.stringify({ ...snapshot, version: 99 })],
    ['slots inválidos', JSON.stringify({ ...snapshot, version: STORAGE_VERSION, slots: { cpu: 7 } })],
    ['orçamento fracionário', JSON.stringify({ ...snapshot, version: STORAGE_VERSION, budgetCents: 10.5 })],
    ['orçamento negativo', JSON.stringify({ ...snapshot, version: STORAGE_VERSION, budgetCents: -1 })],
    ['origem desconhecida', JSON.stringify({ ...snapshot, version: STORAGE_VERSION, origin: { type: 'outra' } })],
    ['já tenho inválido', JSON.stringify({ version: STORAGE_VERSION, budgetCents: null, slots: { cpu: 'cpu-a' }, owned: 'cpu', origin: { type: 'manual' } })],
    ['não objeto', '42'],
  ])('descarta %s', (_name, raw) => {
    expect(parseStored(raw)).toBeNull()
    window.sessionStorage.setItem(STORAGE_KEY, raw)
    expect(loadBuild()).toEqual(INITIAL_SNAPSHOT)
    expect(window.sessionStorage.getItem(STORAGE_KEY)).toBeNull()
  })

  it('ignora slots desconhecidos sem perder os demais', () => {
    const raw = JSON.stringify({ ...snapshot, version: STORAGE_VERSION, slots: { cpu: 'cpu-a', monitor: 'x' } })
    expect(parseStored(raw)?.slots).toEqual({ cpu: 'cpu-a' })
  })

  it('segue funcionando quando o armazenamento falha', () => {
    const spy = vi.spyOn(Storage.prototype, 'setItem').mockImplementation(() => {
      throw new DOMException('cheio', 'QuotaExceededError')
    })
    expect(() => saveBuild(snapshot)).not.toThrow()
    spy.mockRestore()
  })
})

describe('store', () => {
  it('notifica só quando o estado muda e persiste', () => {
    const store = createBuildStore(INITIAL_SNAPSHOT)
    const listener = vi.fn()
    const unsubscribe = store.subscribe(listener)
    store.dispatch({ type: 'clear' })
    expect(listener).not.toHaveBeenCalled()
    store.dispatch({ type: 'setBudget', budgetCents: 500 })
    expect(listener).toHaveBeenCalledTimes(1)
    expect(loadBuild().budgetCents).toBe(500)
    unsubscribe()
    store.dispatch({ type: 'setBudget', budgetCents: 600 })
    expect(listener).toHaveBeenCalledTimes(1)
  })
})

describe('slots e subtotal', () => {
  const priced = makeComponent({ id: 'cpu-a', price_cents: 69_999, price_currency: 'BRL' })
  const noPrice = makeComponent({ id: 'ram-a', component_type: 'ram', specs: { ram_type: 'DDR4' } })
  const usd = makeComponent({ id: 'gpu-usd', component_type: 'gpu', price_cents: 10_000, price_currency: 'USD' })
  const conflict = makeComponent({ id: 'mb-a', component_type: 'motherboard', price_cents: 31_200, price_currency: 'BRL', spec_conflicts: ['Título diverge da ficha.'] })
  const byId = new Map<string, ComponentOut>([priced, noPrice, usd, conflict].map((component) => [component.id, component]))

  it('classifica cada estado de slot', () => {
    const resolved = resolveSlots({ cpu: 'cpu-a', ram: 'ram-a', motherboard: 'mb-a', storage: 'sumiu' }, byId)
    const state = Object.fromEntries(resolved.map((entry) => [entry.slot, entry.state]))
    expect(state).toEqual({ cpu: 'selected', motherboard: 'insufficient', ram: 'no_price', storage: 'insufficient', gpu: 'empty', cooler: 'empty', case: 'empty', psu: 'empty' })
    expect(resolved.map((entry) => entry.slot)).toEqual(['cpu', 'motherboard', 'ram', 'storage', 'gpu', 'cooler', 'case', 'psu'])
  })

  it('soma em centavos inteiros e marca como completo', () => {
    const subtotal = computeSubtotal(resolveSlots({ cpu: 'cpu-a', motherboard: 'mb-a' }, byId))
    // As duas peças vêm sem estoque informado: entram na soma, contadas à parte.
    expect(subtotal).toEqual({ knownCents: 101_199, pricedCount: 2, missingCount: 0, ownedCount: 0, filledCount: 2, complete: true, unavailableCount: 0, unknownStockCount: 2 })
  })

  it('conta à parte as peças esgotadas e as sem estoque informado', () => {
    const soldOut = makeComponent({ id: 'gpu-x', component_type: 'gpu', price_cents: 50_000, price_currency: 'BRL', price_in_stock: false })
    const inStock = makeComponent({ id: 'cpu-x', price_cents: 69_999, price_currency: 'BRL', price_in_stock: true })
    const index = new Map<string, ComponentOut>([soldOut, inStock, noPrice].map((component) => [component.id, component]))
    const subtotal = computeSubtotal(resolveSlots({ cpu: 'cpu-x', gpu: 'gpu-x', ram: 'ram-a' }, index))
    // Peça sem preço não conta como estoque desconhecido: ela nem entra na soma.
    expect(subtotal).toMatchObject({ knownCents: 119_999, unavailableCount: 1, unknownStockCount: 0, missingCount: 1 })
  })

  it('peça sem preço torna o subtotal incompleto', () => {
    const subtotal = computeSubtotal(resolveSlots({ cpu: 'cpu-a', ram: 'ram-a' }, byId))
    expect(subtotal).toMatchObject({ knownCents: 69_999, missingCount: 1, complete: false })
  })

  it('outra moeda não entra na soma nem é convertida', () => {
    const subtotal = computeSubtotal(resolveSlots({ cpu: 'cpu-a', gpu: 'gpu-usd' }, byId))
    expect(subtotal).toMatchObject({ knownCents: 69_999, missingCount: 1, complete: false })
  })

  it('peça já tenho fica fora da soma, do incompleto e dos avisos de estoque', () => {
    const soldOutOwned = makeComponent({ id: 'st-x', component_type: 'storage', price_cents: 50_000, price_currency: 'BRL', price_in_stock: false })
    const index = new Map<string, ComponentOut>([...byId.values(), soldOutOwned].map((component) => [component.id, component]))
    const resolved = resolveSlots({ cpu: 'cpu-a', storage: 'st-x', ram: 'ram-a' }, index, ['storage', 'ram'])
    expect(resolved.find((entry) => entry.slot === 'storage')?.owned).toBe(true)
    expect(resolved.find((entry) => entry.slot === 'cpu')?.owned).toBe(false)
    // RAM já tenho também não deixa o subtotal incompleto, mesmo sem preço.
    expect(computeSubtotal(resolved)).toEqual({
      knownCents: 69_999,
      pricedCount: 1,
      missingCount: 0,
      ownedCount: 2,
      filledCount: 3,
      complete: true,
      unavailableCount: 0,
      unknownStockCount: 1,
    })
  })

  it('bancada vazia não é completa', () => {
    expect(computeSubtotal(resolveSlots({}, byId))).toMatchObject({ knownCents: 0, filledCount: 0, complete: false })
  })

  it('soma de valores que quebrariam em ponto flutuante', () => {
    const a = makeComponent({ id: 'a', price_cents: 10, price_currency: 'BRL' })
    const b = makeComponent({ id: 'b', component_type: 'ram', price_cents: 20, price_currency: 'BRL' })
    const subtotal = computeSubtotal(resolveSlots({ cpu: 'a', ram: 'b' }, new Map([[a.id, a], [b.id, b]])))
    expect(subtotal.knownCents).toBe(30)
  })
})

describe('kit na soma da bancada', () => {
  const part = (id: string, component_type: 'cpu' | 'motherboard', price_cents: number | null) =>
    makeComponent({ id, component_type, price_cents, price_currency: price_cents === null ? null : 'BRL', price_in_stock: price_cents === null ? null : true })
  const kit = (cents: number): KitOut => ({
    id: 'kit', name: 'Kit', component_ids: ['cpu-k', 'mb-k'], risks: [], risk_summary: null, price_id: 'kit-loja',
    prices: [{ id: 'kit-loja', component_id: 'kit', store: 'Loja', price_cents: cents, pix_price_cents: null, import_tax_cents: null, currency: 'BRL', last_updated_iso8601: '2026-12-22T00:00:00Z', freshness: 'fresh', source: 'teste', url: null, in_stock: true, note: null, origin: 'manual', sold_by: 'store', seller: null }],
  })
  const sum = (cpuCents: number | null, kitCents: number, owned: Slot[] = []) =>
    computeSubtotal(resolveSlots({ cpu: 'cpu-k', motherboard: 'mb-k' }, new Map([['cpu-k', part('cpu-k', 'cpu', cpuCents)], ['mb-k', part('mb-k', 'motherboard', 400)]]), owned, [kit(kitCents)]))

  it('entra quando sai mais barato ou quando uma peça só existe nele', () => {
    expect(sum(500, 700).knownCents).toBe(700)
    expect(sum(500, 1_000).knownCents).toBe(900)
    expect(sum(null, 5_000)).toMatchObject({ knownCents: 5_000, complete: true, unknownStockCount: 0 })
  })

  it('não recompra a peça que a pessoa já tem', () => {
    expect(sum(500, 100, ['cpu']).knownCents).toBe(400)
  })
})
