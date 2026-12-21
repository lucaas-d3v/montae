import { SLOT_ORDER, type Slot } from '../../lib/ids'

/** De onde vieram as peças: montagem manual ou uma configuração do motor ainda sem alterações. */
export type BuildOrigin = { type: 'manual' } | { type: 'config'; configId: string; budgetCents: number }

export type BuildSlots = Partial<Record<Slot, string>>

export interface BuildSnapshot {
  budgetCents: number | null
  slots: BuildSlots
  origin: BuildOrigin
}

export interface BuildState extends BuildSnapshot {
  /** Estado anterior a uma ação ampla (aplicar configuração, limpar), para "Desfazer". Não persiste. */
  undo: BuildSnapshot | null
  /** Orçamento da consulta em que o motor avaliou exatamente estas peças. Não persiste. */
  evaluatedBudget: number | null
  /** Última mudança, para o anúncio a leitores de tela. Não persiste. */
  announcement: string
}

export type BuildAction =
  | { type: 'setSlot'; slot: Slot; componentId: string; name: string }
  | { type: 'removeSlot'; slot: Slot; name: string }
  | { type: 'setBudget'; budgetCents: number | null }
  | { type: 'applyConfig'; configId: string; budgetCents: number; slots: BuildSlots; label: string }
  | { type: 'markEvaluated'; componentIds: string[]; budgetCents: number }
  | { type: 'clear' }
  | { type: 'undo' }

export const INITIAL_SNAPSHOT: BuildSnapshot = {
  budgetCents: null,
  slots: {},
  origin: { type: 'manual' },
}

/** Ids das peças da bancada, na ordem canônica dos slots. */
export function benchIds(slots: BuildSlots): string[] {
  return SLOT_ORDER.flatMap((slot) => slots[slot] ?? [])
}

/** Identidade de um conjunto de peças, sem depender da ordem. */
export function pinKey(ids: string[]): string {
  return [...ids].sort().join(',')
}

export function initialState(snapshot: BuildSnapshot = INITIAL_SNAPSHOT): BuildState {
  return { ...snapshot, undo: null, evaluatedBudget: null, announcement: '' }
}

function snapshotOf(state: BuildState): BuildSnapshot {
  return { budgetCents: state.budgetCents, slots: state.slots, origin: state.origin }
}

/** Puro e previsível: ação sem efeito devolve o mesmo objeto, o que evita novas renderizações. */
export function buildReducer(state: BuildState, action: BuildAction): BuildState {
  switch (action.type) {
    case 'setSlot': {
      if (state.slots[action.slot] === action.componentId) return state
      return {
        ...state,
        slots: { ...state.slots, [action.slot]: action.componentId },
        origin: { type: 'manual' },
        undo: null,
        evaluatedBudget: null,
        announcement: `${action.name} colocado na bancada.`,
      }
    }
    case 'removeSlot': {
      if (state.slots[action.slot] === undefined) return state
      const slots = { ...state.slots }
      delete slots[action.slot]
      return { ...state, slots, origin: { type: 'manual' }, undo: null, evaluatedBudget: null, announcement: `${action.name} removido da bancada.` }
    }
    case 'setBudget': {
      if (state.budgetCents === action.budgetCents) return state
      return { ...state, budgetCents: action.budgetCents }
    }
    case 'applyConfig':
      return {
        budgetCents: action.budgetCents,
        slots: action.slots,
        origin: { type: 'config', configId: action.configId, budgetCents: action.budgetCents },
        undo: snapshotOf(state),
        evaluatedBudget: null,
        announcement: `${action.label} levada para a bancada.`,
      }
    case 'markEvaluated': {
      if (pinKey(action.componentIds) !== pinKey(benchIds(state.slots)) || state.evaluatedBudget === action.budgetCents) return state
      return { ...state, evaluatedBudget: action.budgetCents }
    }
    case 'clear': {
      if (Object.keys(state.slots).length === 0) return state
      return { ...state, slots: {}, origin: { type: 'manual' }, undo: snapshotOf(state), evaluatedBudget: null, announcement: 'Bancada limpa.' }
    }
    case 'undo': {
      if (!state.undo) return state
      return { ...state.undo, undo: null, evaluatedBudget: null, announcement: 'Alteração desfeita.' }
    }
  }
}
