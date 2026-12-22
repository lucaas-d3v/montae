import type { ComponentOut } from '../../api/dto'
import { SLOT_ORDER, type Slot } from '../../lib/ids'
import { sumCents } from '../../lib/money'
import { comparablePriceCents } from '../catalog/price'
import type { BuildSlots } from './buildReducer'

/**
 * - `empty`: slot vazio.
 * - `selected`: componente com preço registrado em BRL.
 * - `no_price`: componente sem preço registrado em BRL (outra moeda não é convertida).
 * - `insufficient`: faltam dados do componente: id fora do catálogo atual, sem especificações ou
 *   com conflito de especificação registrado.
 */
export type SlotState = 'empty' | 'selected' | 'no_price' | 'insufficient'

export interface ResolvedSlot {
  slot: Slot
  componentId: string | null
  component: ComponentOut | null
  state: SlotState
  priceCents: number | null
  /** A pessoa já tem esta peça: ela não entra no subtotal nem nos avisos de preço/estoque. */
  owned: boolean
}

export function hasInsufficientData(component: ComponentOut): boolean {
  return component.spec_conflicts.length > 0 || Object.keys(component.specs).length === 0
}

export function resolveSlots(slots: BuildSlots, byId: ReadonlyMap<string, ComponentOut>, owned: readonly Slot[] = []): ResolvedSlot[] {
  return SLOT_ORDER.map((slot) => {
    const componentId = slots[slot] ?? null
    const isOwned = componentId !== null && owned.includes(slot)
    if (componentId === null) return { slot, componentId, component: null, state: 'empty', priceCents: null, owned: false }
    const component = byId.get(componentId) ?? null
    if (!component) return { slot, componentId, component, state: 'insufficient', priceCents: null, owned: isOwned }
    const priceCents = comparablePriceCents(component)
    const state: SlotState = hasInsufficientData(component) ? 'insufficient' : priceCents === null ? 'no_price' : 'selected'
    return { slot, componentId, component, state, priceCents, owned: isOwned }
  })
}

/** O que o processador da bancada já resolve num slot vazio: não falta comprar nada ali. */
export interface Covered {
  tag: string
  text: string
}

export function coveredByCpu(resolved: readonly ResolvedSlot[]): Partial<Record<Slot, Covered>> {
  const isEmpty = (slot: Slot) => !resolved.find((entry) => entry.slot === slot)?.componentId
  const cpu = resolved.find((entry) => entry.slot === 'cpu')?.component
  if (!cpu) return {}
  const covered: Partial<Record<Slot, Covered>> = {}
  if (cpu.included_cooler && isEmpty('cooler')) covered.cooler = { tag: 'Vem na caixa', text: `${cpu.included_cooler.name}, que vem com o processador` }
  if (cpu.specs['integrated_graphics'] === 'yes' && isEmpty('gpu')) covered.gpu = { tag: 'Opcional', text: 'O processador tem vídeo integrado' }
  return covered
}

export interface BuildSubtotal {
  /** Soma dos preços registrados em BRL das peças que faltam comprar, em centavos inteiros. */
  knownCents: number
  /** Quantas peças entraram na soma. */
  pricedCount: number
  /** Peças que vão comprar sem preço utilizável; com alguma, o subtotal é incompleto. */
  missingCount: number
  /** Peças marcadas como já tenho: ficam na bancada, fora da soma e dos avisos. */
  ownedCount: number
  filledCount: number
  complete: boolean
  /** Peças que vão comprar com preço cuja oferta estava esgotada; entram na soma, com aviso. */
  unavailableCount: number
  /** Peças que vão comprar com preço sem estoque informado; desconhecido não vale como disponível. */
  unknownStockCount: number
}

export function computeSubtotal(resolved: readonly ResolvedSlot[]): BuildSubtotal {
  const filled = resolved.filter((entry) => entry.componentId !== null)
  const toBuy = filled.filter((entry) => !entry.owned)
  const pricedEntries = toBuy.filter((entry) => entry.priceCents !== null)
  const priced = pricedEntries.flatMap((entry) => (entry.priceCents === null ? [] : [entry.priceCents]))
  const pricedStock = pricedEntries.map((entry) => entry.component?.price_in_stock ?? null)
  return {
    knownCents: sumCents(priced),
    pricedCount: priced.length,
    missingCount: toBuy.length - priced.length,
    ownedCount: filled.length - toBuy.length,
    filledCount: filled.length,
    complete: filled.length > 0 && priced.length === toBuy.length,
    unavailableCount: pricedStock.filter((stock) => stock === false).length,
    unknownStockCount: pricedStock.filter((stock) => stock === null).length,
  }
}
