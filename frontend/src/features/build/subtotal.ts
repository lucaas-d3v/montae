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
}

export function hasInsufficientData(component: ComponentOut): boolean {
  return component.spec_conflicts.length > 0 || Object.keys(component.specs).length === 0
}

export function resolveSlots(slots: BuildSlots, byId: ReadonlyMap<string, ComponentOut>): ResolvedSlot[] {
  return SLOT_ORDER.map((slot) => {
    const componentId = slots[slot] ?? null
    if (componentId === null) return { slot, componentId, component: null, state: 'empty', priceCents: null }
    const component = byId.get(componentId) ?? null
    if (!component) return { slot, componentId, component, state: 'insufficient', priceCents: null }
    const priceCents = comparablePriceCents(component)
    const state: SlotState = hasInsufficientData(component) ? 'insufficient' : priceCents === null ? 'no_price' : 'selected'
    return { slot, componentId, component, state, priceCents }
  })
}

export interface BuildSubtotal {
  /** Soma dos preços registrados em BRL, em centavos inteiros. */
  knownCents: number
  /** Quantas peças entraram na soma. */
  pricedCount: number
  /** Peças selecionadas sem preço utilizável; com alguma, o subtotal é incompleto. */
  missingCount: number
  filledCount: number
  complete: boolean
  /** Peças com preço cuja oferta estava esgotada na última verificação; entram na soma, com aviso. */
  unavailableCount: number
  /** Peças com preço sem estoque informado; desconhecido não vale como disponível. */
  unknownStockCount: number
}

export function computeSubtotal(resolved: readonly ResolvedSlot[]): BuildSubtotal {
  const filled = resolved.filter((entry) => entry.componentId !== null)
  const priced = filled.flatMap((entry) => (entry.priceCents === null ? [] : [entry.priceCents]))
  const pricedStock = filled.filter((entry) => entry.priceCents !== null).map((entry) => entry.component?.price_in_stock ?? null)
  return {
    knownCents: sumCents(priced),
    pricedCount: priced.length,
    missingCount: filled.length - priced.length,
    filledCount: filled.length,
    complete: filled.length > 0 && priced.length === filled.length,
    unavailableCount: pricedStock.filter((stock) => stock === false).length,
    unknownStockCount: pricedStock.filter((stock) => stock === null).length,
  }
}
