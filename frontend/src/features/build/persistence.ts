import { SLOT_ORDER, isSlot, type Slot } from '../../lib/ids'
import { DEFAULT_BUYING, sameBuying, type Buying } from '../../lib/url'
import { INITIAL_SNAPSHOT, normalizeOwned, type BuildOrigin, type BuildSlots, type BuildSnapshot } from './buildReducer'

export const STORAGE_KEY = 'montae.build'
/** Versão 1 sem `owned` continua válida: montagem salva no formato antigo abre com tudo "vou comprar". */
export const STORAGE_VERSION = 1

interface StoredBuild extends Omit<BuildSnapshot, 'owned'> {
  version: number
  /** Omitido quando nenhuma peça está marcada, para o formato salvo continuar o de antes. */
  owned?: Slot[]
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

/** Ausente, com forma inválida ou igual ao padrão: `undefined`. A bancada não se perde por causa disso. */
function parseBuying(value: unknown): Buying | undefined {
  if (typeof value !== 'object' || value === null) return undefined
  const { pix, safe, work } = value as Record<string, unknown>
  const buying = { pix: pix === true, safe: safe === true, work: work === true }
  return sameBuying(buying, DEFAULT_BUYING) ? undefined : buying
}

function parseOrigin(value: unknown): BuildOrigin | null {
  if (typeof value !== 'object' || value === null) return null
  const record = value as Record<string, unknown>
  if (record['type'] === 'manual') return { type: 'manual' }
  if (record['type'] === 'config' && typeof record['configId'] === 'string' && Number.isSafeInteger(record['budgetCents'])) {
    const buying = parseBuying(record['buying'])
    return { type: 'config', configId: record['configId'], budgetCents: record['budgetCents'] as number, ...(buying ? { buying } : {}) }
  }
  return null
}

/** Slots "já tenho" do formato salvo. Ausente (formato antigo) vale lista vazia. */
function parseOwned(value: unknown, slots: BuildSlots): Slot[] | null {
  if (value === undefined) return []
  if (!Array.isArray(value) || value.some((entry) => typeof entry !== 'string' || !isSlot(entry))) return null
  return normalizeOwned(slots, value as Slot[])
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
  const owned = parseOwned(record['owned'], slots)
  if (!owned) return null
  const buying = parseBuying(record['buying'])
  return { budgetCents: budget as number | null, ...(buying ? { buying } : {}), slots, owned, origin }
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
  const owned = normalizeOwned(snapshot.slots, snapshot.owned)
  const payload: StoredBuild = {
    version: STORAGE_VERSION,
    budgetCents: snapshot.budgetCents,
    ...(snapshot.buying && !sameBuying(snapshot.buying, DEFAULT_BUYING) ? { buying: snapshot.buying } : {}),
    slots,
    ...(owned.length > 0 ? { owned } : {}),
    origin: snapshot.origin,
  }
  try {
    store.setItem(STORAGE_KEY, JSON.stringify(payload))
  } catch {
    // Armazenamento cheio ou bloqueado: a bancada segue em memória durante a página.
  }
}
