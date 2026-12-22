import { SLOT_ORDER, type Slot } from '../../lib/ids'
import { DEFAULT_BUYING, sameBuying, type Buying } from '../../lib/url'

/** IDs das peças na bancada, na ordem dos slots. */
export function benchIds(slots: BuildSlots): string[] {
  return SLOT_ORDER.flatMap((slot) => {
    const id = slots[slot]
    return id ? [id] : []
  })
}

/** Slots marcados como "já tenho", só onde há peça, na ordem dos slots. */
export function normalizeOwned(slots: BuildSlots, owned: readonly Slot[] | undefined): Slot[] {
  if (!owned) return []
  const wanted = new Set(owned)
  return SLOT_ORDER.filter((slot) => wanted.has(slot) && slots[slot] !== undefined)
}

/** IDs das peças já tenho, na ordem dos slots. */
export function benchOwnedIds(slots: BuildSlots, owned: readonly Slot[]): string[] {
  return SLOT_ORDER.flatMap((slot) => {
    const id = slots[slot]
    return id && owned.includes(slot) ? [id] : []
  })
}

/** IDs das peças que a pessoa vai comprar (as demais da bancada), na ordem dos slots. */
export function benchToBuyIds(slots: BuildSlots, owned: readonly Slot[]): string[] {
  return SLOT_ORDER.flatMap((slot) => {
    const id = slots[slot]
    return id && !owned.includes(slot) ? [id] : []
  })
}

/** Chave estável de um conjunto de peças fixadas. */
export function pinKey(ids: readonly string[] | undefined): string {
  return ids ? [...ids].sort().join(',') : ''
}

/** De onde vieram as peças: montagem manual ou uma configuração do motor ainda sem alterações. */
export type BuildOrigin = { type: 'manual' } | { type: 'config'; configId: string; budgetCents: number; buying?: Buying }

export type BuildSlots = Partial<Record<Slot, string>>

export interface BuildSnapshot {
  budgetCents: number | null
  /** Escolhas da última consulta por orçamento; ausente é o padrão. */
  buying?: Buying
  slots: BuildSlots
  /** Slots cuja peça a pessoa já tem: não entra no total, vai como `owned_component_ids`. */
  owned: Slot[]
  origin: BuildOrigin
}

export interface BuildState extends BuildSnapshot {
  /** Estado anterior a uma ação ampla (aplicar configuração, limpar), para "Desfazer". Não persiste. */
  undo: BuildSnapshot | null
  /** Última mudança, para o anúncio a leitores de tela. Não persiste. */
  announcement: string
}

export type BuildAction =
  | { type: 'setSlot'; slot: Slot; componentId: string; name: string }
  | { type: 'removeSlot'; slot: Slot; name: string }
  | { type: 'toggleOwned'; slot: Slot; name: string }
  | { type: 'setBudget'; budgetCents: number | null }
  | { type: 'setBuying'; buying: Buying }
  | { type: 'applyConfig'; configId: string; budgetCents: number; slots: BuildSlots; label: string; owned?: readonly Slot[] }
  | { type: 'loadParts'; slots: BuildSlots; owned: readonly Slot[]; label: string }
  | { type: 'clear' }
  | { type: 'undo' }

export const INITIAL_SNAPSHOT: BuildSnapshot = {
  budgetCents: null,
  slots: {},
  owned: [],
  origin: { type: 'manual' },
}

export function initialState(snapshot: BuildSnapshot = INITIAL_SNAPSHOT): BuildState {
  return { ...snapshot, owned: normalizeOwned(snapshot.slots, snapshot.owned), undo: null, announcement: '' }
}

function snapshotOf(state: BuildState): BuildSnapshot {
  return { budgetCents: state.budgetCents, buying: state.buying, slots: state.slots, owned: state.owned, origin: state.origin }
}

/** Puro e previsível: ação sem efeito devolve o mesmo objeto, o que evita novas renderizações. */
export function buildReducer(state: BuildState, action: BuildAction): BuildState {
  switch (action.type) {
    case 'setSlot': {
      if (state.slots[action.slot] === action.componentId) return state
      return {
        ...state,
        slots: { ...state.slots, [action.slot]: action.componentId },
        // Peça nova entra como "vou comprar", mesmo que a anterior fosse já tenho.
        owned: state.owned.filter((slot) => slot !== action.slot),
        origin: { type: 'manual' },
        undo: null,
        announcement: `${action.name} colocado na bancada.`,
      }
    }
    case 'removeSlot': {
      if (state.slots[action.slot] === undefined) return state
      const slots = { ...state.slots }
      delete slots[action.slot]
      return { ...state, slots, owned: state.owned.filter((slot) => slot !== action.slot), origin: { type: 'manual' }, undo: null, announcement: `${action.name} removido da bancada.` }
    }
    case 'toggleOwned': {
      if (state.slots[action.slot] === undefined) return state
      const owned = state.owned.includes(action.slot)
        ? state.owned.filter((slot) => slot !== action.slot)
        : normalizeOwned(state.slots, [...state.owned, action.slot])
      return {
        ...state,
        owned,
        origin: { type: 'manual' },
        undo: null,
        announcement: state.owned.includes(action.slot)
          ? `${action.name} marcado como vou comprar.`
          : `${action.name} marcado como já tenho.`,
      }
    }
    case 'setBudget': {
      if (state.budgetCents === action.budgetCents) return state
      return { ...state, budgetCents: action.budgetCents }
    }
    case 'setBuying': {
      if (sameBuying(state.buying ?? DEFAULT_BUYING, action.buying)) return state
      return { ...state, buying: action.buying }
    }
    case 'applyConfig':
      return {
        budgetCents: action.budgetCents,
        buying: state.buying,
        slots: action.slots,
        owned: normalizeOwned(action.slots, action.owned),
        // O id só aparece de novo numa consulta com as mesmas escolhas.
        origin: { type: 'config', configId: action.configId, budgetCents: action.budgetCents, ...(state.buying ? { buying: state.buying } : {}) },
        undo: snapshotOf(state),
        announcement: `${action.label} levada para a bancada.`,
      }
    case 'loadParts':
      return {
        ...state,
        slots: action.slots,
        owned: normalizeOwned(action.slots, action.owned),
        origin: { type: 'manual' },
        undo: snapshotOf(state),
        announcement: `${action.label} levada para a bancada.`,
      }
    case 'clear': {
      if (Object.keys(state.slots).length === 0) return state
      return { ...state, slots: {}, owned: [], origin: { type: 'manual' }, undo: snapshotOf(state), announcement: 'Bancada limpa.' }
    }
    case 'undo': {
      if (!state.undo) return state
      return { ...state.undo, undo: null, announcement: 'Alteração desfeita.' }
    }
  }
}
