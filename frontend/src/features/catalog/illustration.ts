import type { ComponentOut, ComponentType } from '../../api/dto'

export interface Illustration {
  file: string
  /** O que o desenho mostra, para o texto alternativo. */
  subject: string
}

const BY_TYPE: Record<ComponentType, Illustration> = {
  cpu: { file: 'cpu', subject: 'processador' },
  motherboard: { file: 'placa-mae', subject: 'placa-mãe' },
  ram: { file: 'memoria', subject: 'pente de memória' },
  storage: { file: 'ssd-sata', subject: 'SSD de 2,5 polegadas' },
  gpu: { file: 'placa-de-video', subject: 'placa de vídeo' },
  cooler: { file: 'cooler-torre', subject: 'cooler em torre' },
  case: { file: 'gabinete', subject: 'gabinete' },
  psu: { file: 'fonte', subject: 'fonte' },
  other: { file: 'outra-peca', subject: 'peça' },
}

/** Coolers em torre começam perto de 12 cm; os baixos ficam na faixa do cooler de caixa. */
const LOW_COOLER_MAX_MM = 80

/** O desenho segue a ficha quando ela muda o formato da peça. É genérico: não mostra o modelo. */
export function illustrationFor({ component_type: type, specs, pair_of: pairOf }: Pick<ComponentOut, 'component_type' | 'specs' | 'pair_of'>): Illustration {
  if (type === 'ram' && pairOf) return { file: 'memoria-dois-pentes', subject: 'dois pentes de memória' }
  if (type === 'storage' && String(specs['form_factor'] ?? '').startsWith('M.2')) return { file: 'ssd-m2', subject: 'SSD M.2' }
  const height = Number(specs['height_mm'])
  if (type === 'cooler' && height > 0 && height <= LOW_COOLER_MAX_MM) return { file: 'cooler-baixo', subject: 'cooler baixo' }
  return BY_TYPE[type]
}
