import { createContext, useCallback, useContext, useSyncExternalStore } from 'react'
import type { Slot } from '../../lib/ids'
import { DEFAULT_BUYING, type Buying } from '../../lib/url'
import type { BuildAction, BuildOrigin, BuildSlots, BuildState } from './buildReducer'
import type { BuildStore } from './buildStore'

export const BuildContext = createContext<BuildStore | null>(null)

function useBuildStore(): BuildStore {
  const store = useContext(BuildContext)
  if (!store) throw new Error('useBuild* precisa estar dentro de <BuildProvider>')
  return store
}

/** Assina só a fatia devolvida por `selector`, que deve retornar valor estável. */
export function useBuildSelector<T>(selector: (state: BuildState) => T): T {
  const store = useBuildStore()
  const read = () => selector(store.getState())
  return useSyncExternalStore(store.subscribe, read, read)
}

export function useBuildDispatch(): (action: BuildAction) => void {
  return useBuildStore().dispatch
}

export function useBuildSlots(): BuildSlots {
  return useBuildSelector((state) => state.slots)
}

export function useBuildOwned(): Slot[] {
  return useBuildSelector((state) => state.owned)
}

export function useBuildBudget(): number | null {
  return useBuildSelector((state) => state.budgetCents)
}

/** Como a pessoa escolheu comprar e usar o PC na última consulta. */
export function useBuildBuying(): Buying {
  return useBuildSelector((state) => state.buying ?? DEFAULT_BUYING)
}

export function useBuildOrigin(): BuildOrigin {
  return useBuildSelector((state) => state.origin)
}

export function useSlotComponentId(slot: Slot): string | undefined {
  return useBuildSelector(useCallback((state: BuildState) => state.slots[slot], [slot]))
}

export function useFilledSlotCount(): number {
  return useBuildSelector((state) => Object.keys(state.slots).length)
}

export function useCanUndo(): boolean {
  return useBuildSelector((state) => state.undo !== null)
}

export function useBuildAnnouncement(): string {
  return useBuildSelector((state) => state.announcement)
}
