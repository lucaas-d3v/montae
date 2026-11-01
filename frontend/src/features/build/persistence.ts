import { SLOT_ORDER, isSlot } from '../../lib/ids'
import { INITIAL_SNAPSHOT, type BuildOrigin, type BuildSlots, type BuildSnapshot } from './buildReducer'

export const STORAGE_KEY = 'montae.build'
export const STORAGE_VERSION = 1

interface StoredBuild extends BuildSnapshot {
  version: number
}

function parseSlots(value: unknown): BuildSlots | null {
  if (typeof value !== 'object' || value === null || Array.isArray(value)) return null
  const slots: BuildSlots = {}
  for (const [key, id] of Object.entries(value)) {
    if (!isSlot(key)) continue
    if (typeof id !== 'string' || id.length === 0) return null
    slots[key] = id
  }
  return slots
}

function parseOrigin(value: unknown): BuildOrigin | null {
  if (typeof value !== 'object' || value === null) return null
  const record = value as Record<string, unknown>
  if (record['type'] === 'manual') return { type: 'manual' }
  if (record['type'] === 'config' && typeof record['configId'] === 'string' && Number.isSafeInteger(record['budgetCents'])) {
    return { type: 'config', configId: record['configId'], budgetCents: record['budgetCents'] as number }
  }
  return null
}

/** Valida o que veio do armazenamento; versão diferente ou forma inválida viram `null`. */
export function parseStored(raw: string | null): BuildSnapshot | null {
  if (!raw) return null
  let value: unknown
  try {
    value = JSON.parse(raw)
  } catch {
    return null
  }
  if (typeof value !== 'object' || value === null) return null
  const record = value as Record<string, unknown>
  if (record['version'] !== STORAGE_VERSION) return null
  const slots = parseSlots(record['slots'])
  const origin = parseOrigin(record['origin'])
  const budget = record['budgetCents']
  const budgetValid = budget === null || (typeof budget === 'number' && Number.isSafeInteger(budget) && budget >= 0)
  if (!slots || !origin || !budgetValid) return null
  return { budgetCents: budget as number | null, slots, origin }
}

function storage(): Storage | null {
  try {
    return window.sessionStorage
  } catch {
    return null
  }
}

export function loadBuild(): BuildSnapshot {
  const store = storage()
  if (!store) return INITIAL_SNAPSHOT
  try {
    const raw = store.getItem(STORAGE_KEY)
    const parsed = parseStored(raw)
    if (raw !== null && parsed === null) store.removeItem(STORAGE_KEY)
    return parsed ?? INITIAL_SNAPSHOT
  } catch {
    return INITIAL_SNAPSHOT
  }
}

export function saveBuild(snapshot: BuildSnapshot): void {
  const store = storage()
  if (!store) return
  const slots: BuildSlots = {}
  for (const slot of SLOT_ORDER) {
    const id = snapshot.slots[slot]
    if (id) slots[slot] = id
  }
  const payload: StoredBuild = { version: STORAGE_VERSION, budgetCents: snapshot.budgetCents, slots, origin: snapshot.origin }
  try {
    store.setItem(STORAGE_KEY, JSON.stringify(payload))
  } catch {
    // Armazenamento cheio ou bloqueado: a bancada segue em memória durante a página.
  }
}
