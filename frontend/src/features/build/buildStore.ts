import { buildReducer, initialState, type BuildAction, type BuildSnapshot, type BuildState } from './buildReducer'
import { loadBuild, saveBuild } from './persistence'

export interface BuildStore {
  getState: () => BuildState
  dispatch: (action: BuildAction) => void
  subscribe: (listener: () => void) => () => void
}

/** Estado externo ao React para que cada hook observe só a fatia de que precisa. */
export function createBuildStore(initial: BuildSnapshot = loadBuild()): BuildStore {
  let state = initialState(initial)
  const listeners = new Set<() => void>()
  return {
    getState: () => state,
    dispatch: (action) => {
      const next = buildReducer(state, action)
      if (next === state) return
      state = next
      saveBuild({ budgetCents: next.budgetCents, buying: next.buying, slots: next.slots, owned: next.owned, origin: next.origin })
      for (const listener of listeners) listener()
    },
    subscribe: (listener) => {
      listeners.add(listener)
      return () => listeners.delete(listener)
    },
  }
}
