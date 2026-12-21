import type { PowerAssessment } from '../../api/dto'

/** Leitura em português do resultado da fonte; o estado vem sempre do motor. */
export function plainPsuReason(assessment: PowerAssessment): string {
  switch (assessment.code) {
    case 'psu_wattage_sufficient':
      return `A fonte tem ${assessment.psu_watts ?? '?'} W nominais e a estimativa exige ${assessment.required_watts} W: ${assessment.subtotal_watts} W de carga mais ${assessment.safety_margin_percent}% de margem.`
    case 'psu_wattage_insufficient':
      return `A fonte tem ${assessment.psu_watts ?? '?'} W nominais, abaixo dos ${assessment.required_watts} W exigidos pela estimativa.`
    case 'missing_power_data':
      return 'Falta o consumo publicado de alguma peça essencial, então a adequação não pôde ser concluída.'
    case 'missing_psu_wattage':
    case 'invalid_psu_wattage':
      return 'A potência nominal da fonte não está disponível de forma utilizável.'
    default:
      return assessment.reason
  }
}
