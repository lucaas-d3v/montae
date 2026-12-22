import type { PowerAssessment } from '../../api/dto'

/** Leitura em português do resultado da fonte; o estado vem sempre do motor. */
export function plainPsuReason(assessment: PowerAssessment): string {
  switch (assessment.code) {
    case 'psu_wattage_sufficient':
      return `A fonte tem ${assessment.psu_watts ?? '?'} W nominais e a estimativa exige ${assessment.required_watts} W: ${assessment.subtotal_watts} W de carga mais ${assessment.safety_margin_percent}% de margem.${assessment.gpu_recommended_psu_watts !== null ? ` Também atende aos ${assessment.gpu_recommended_psu_watts} W que o fabricante da placa de vídeo pede.` : ''}`
    case 'psu_wattage_insufficient':
      return `A fonte tem ${assessment.psu_watts ?? '?'} W nominais, abaixo dos ${assessment.required_watts} W exigidos pela estimativa.`
    case 'psu_below_gpu_recommendation':
      return `A fonte tem ${assessment.psu_watts ?? '?'} W, e o fabricante da placa de vídeo pede pelo menos ${assessment.gpu_recommended_psu_watts ?? '?'} W.`
    case 'missing_power_data':
      return 'Falta o consumo publicado de alguma peça essencial, então a adequação não pôde ser concluída.'
    case 'missing_psu_wattage':
    case 'invalid_psu_wattage':
      return 'A potência nominal da fonte não está disponível de forma utilizável.'
    default:
      return assessment.reason
  }
}

/** Uma frase para a folha: a potência da fonte contra a estimativa e o que a placa de vídeo pede. */
export function psuText({ psu_watts, required_watts, gpu_recommended_psu_watts }: PowerAssessment): string {
  const maker = gpu_recommended_psu_watts !== null ? `, e o fabricante da placa de vídeo pede ${gpu_recommended_psu_watts} W` : ''
  return `A fonte tem ${psu_watts} W; estimamos que o PC precise de ${required_watts} W, já com folga${maker}.`
}
