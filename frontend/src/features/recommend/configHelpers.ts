import type { BuildConfigOut, ComponentOut, ReviewCandidateOut } from '../../api/dto'
import { SLOT_ORDER, type Slot } from '../../lib/ids'
import type { BuildSlots } from '../build/buildReducer'

export interface ConfigSlotRow {
  slot: Slot
  components: ComponentOut[]
}

/** Os oito slots de uma configuração, na ordem da bancada. RAM e armazenamento vêm em lista. */
export function configSlotRows(config: BuildConfigOut): ConfigSlotRow[] {
  return SLOT_ORDER.map((slot) => {
    switch (slot) {
      case 'cpu':
        return { slot, components: [config.cpu] }
      case 'motherboard':
        return { slot, components: [config.motherboard] }
      case 'ram':
        return { slot, components: config.ram }
      case 'storage':
        return { slot, components: config.storage }
      case 'gpu':
        return { slot, components: config.gpu ? [config.gpu] : [] }
      case 'cooler':
        return { slot, components: config.cooler ? [config.cooler] : [] }
      case 'case':
        return { slot, components: [config.case] }
      case 'psu':
        return { slot, components: [config.psu] }
    }
  })
}

/** Nome do cooler da caixa, quando é ele que a montagem usa. */
export function boxedCoolerName(config: BuildConfigOut): string | null {
  return config.cooler === null ? (config.cpu.included_cooler?.name ?? null) : null
}

export function configComponentIds(config: BuildConfigOut): string[] {
  return configSlotRows(config).flatMap((row) => row.components.map((component) => component.id))
}

/** Slots cujas peças a pessoa já tem nesta configuração, na ordem da bancada. */
export function configToOwnedSlots(config: BuildConfigOut): Slot[] {
  const owned = new Set(config.owned_component_ids)
  return configSlotRows(config)
    .filter((row) => row.components.some((component) => owned.has(component.id)))
    .map((row) => row.slot)
}

/** Slots para a bancada. O motor gera hoje uma RAM e um armazenamento; a bancada guarda um por slot. */
export function configToBuildSlots(config: BuildConfigOut): BuildSlots {
  const slots: BuildSlots = {}
  for (const row of configSlotRows(config)) {
    const first = row.components[0]
    if (first) slots[row.slot] = first.id
  }
  return slots
}

/** Quantos componentes da bancada aparecem nesta configuração; é só uma contagem de ids. */
export function countBenchMatches(config: BuildConfigOut, bench: BuildSlots): number {
  const ids = new Set(configComponentIds(config))
  return Object.values(bench).filter((id) => id !== undefined && ids.has(id)).length
}

export interface BudgetSuggestion {
  cents: number
  /** O único motivo de revisão do candidato é o orçamento. */
  onlyOverBudget: boolean
}

/**
 * Valor a sugerir, sempre um `total_price_cents` devolvido pelo backend. Prefere um candidato cujo
 * único motivo seja o orçamento; sem ele, usa o primeiro acima do orçamento e deixa claro que há outros.
 */
export function suggestBudget(candidates: readonly ReviewCandidateOut[]): BudgetSuggestion | null {
  const overBudget = candidates.filter((candidate) => candidate.financial_status === 'over_budget' && candidate.total_price_cents !== null)
  const clean = overBudget.find((candidate) => candidate.review_reasons.every((reason) => reason.code === 'over_budget'))
  const chosen = clean ?? overBudget[0]
  if (!chosen || chosen.total_price_cents === null) return null
  return { cents: chosen.total_price_cents, onlyOverBudget: Boolean(clean) }
}

/** "Opção 3" nas recomendadas e "Candidato 3" em revisão: as duas listas têm numeração própria. */
export function configLabel(config: BuildConfigOut, position: number): string {
  return `${config.recommendation_status === 'recommended' ? 'Opção' : 'Candidato'} ${position}`
}

function pad(position: number): string {
  return String(position).padStart(2, '0')
}

export function configEyebrow(config: BuildConfigOut, position: number): string {
  return `${config.recommendation_status === 'recommended' ? 'OPÇÃO' : 'CANDIDATO'} ${pad(position)}`
}
