import type { MountCheckResponse } from '../../api/dto'
import { PSU_LABELS, checkText, ruleLabel, type Tone } from '../../lib/labels'
import { plainPsuReason } from '../recommend/psuReason'

export interface VerdictItem {
  key: string
  label: string
  text: string
}

export interface BenchVerdict {
  tone: Tone
  title: string
  /** Há um problema comprovado, que merece aparecer mesmo com a bancada recolhida. */
  blocking: boolean
  /** O que o motor encontrou de errado ou não conseguiu confirmar. */
  items: VerdictItem[]
}

/** Traduz a resposta do motor. Nenhuma regra é decidida aqui, e só a montagem completa recebe o verde. */
export function benchVerdict(data: MountCheckResponse): BenchVerdict {
  const psu = data.psu_assessment
  const complete = data.missing_component_types.length === 0
  const items = data.compatibility_checks
    .filter((check) => check.status !== 'confirmed')
    // O que impede a montagem vem antes do que só falta confirmar.
    .sort((left, right) => Number(right.status === 'incompatible') - Number(left.status === 'incompatible'))
    .map((check) => ({ key: check.rule, label: ruleLabel(check.rule), text: checkText(check.code, check.reason) }))
  if (psu && (psu.adequacy === 'insufficient' || psu.adequacy === 'unknown')) {
    items.push({ key: 'psu', label: ruleLabel('psu'), text: plainPsuReason(psu) })
  }
  if (data.compatibility === 'incompatible') {
    return { tone: 'error', title: 'Há peças incompatíveis entre si', blocking: true, items }
  }
  if (psu?.adequacy === 'insufficient') {
    return { tone: 'error', title: 'A fonte não atende a estas peças', blocking: true, items }
  }
  if (data.compatibility === null) {
    return { tone: 'neutral', title: 'Ainda não há peças para comparar', blocking: false, items }
  }
  if (data.compatibility === 'unknown') {
    return { tone: 'warning', title: 'Compatibilidade não confirmada', blocking: false, items }
  }
  if (!complete) {
    return { tone: 'info', title: 'Sem incompatibilidade até aqui', blocking: false, items }
  }
  if (psu?.adequacy !== 'adequate_by_model' && psu?.adequacy !== 'confirmed') {
    return { tone: 'warning', title: 'Peças compatíveis, fonte não avaliada', blocking: false, items }
  }
  if (data.spec_conflict_component_ids.length > 0) {
    return { tone: 'warning', title: 'Compatíveis, com conflito de especificação', blocking: false, items }
  }
  return { tone: 'success', title: `Peças compatíveis. ${PSU_LABELS[psu.adequacy].label}.`, blocking: false, items }
}
