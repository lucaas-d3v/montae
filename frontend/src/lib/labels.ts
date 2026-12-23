import type {
  CatalogState,
  CompatStatus,
  ComponentType,
  FinancialStatus,
  Platform,
  PowerValueBasis,
  PsuAdequacy,
  RecommendationStatus,
} from '../api/dto.ts'

export type Tone = 'neutral' | 'primary' | 'success' | 'warning' | 'error' | 'info'

export interface StatusLabel {
  label: string
  short: string
  tone: Tone
  /** Ícone semântico; nunca o único portador de significado. */
  icon: 'check' | 'alert' | 'question' | 'block' | 'estimate' | 'info'
  description: string
}

export const CATEGORY_LABELS: Record<ComponentType, string> = {
  cpu: 'Processador',
  motherboard: 'Placa-mãe',
  ram: 'Memória RAM',
  storage: 'Armazenamento',
  gpu: 'Placa de vídeo',
  cooler: 'Cooler',
  case: 'Gabinete',
  psu: 'Fonte',
  other: 'Outro',
}

export const CATEGORY_PLURAL: Record<ComponentType, string> = {
  cpu: 'Processadores',
  motherboard: 'Placas-mãe',
  ram: 'Memórias',
  storage: 'Armazenamento',
  gpu: 'Placas de vídeo',
  cooler: 'Coolers',
  case: 'Gabinetes',
  psu: 'Fontes',
  other: 'Outros',
}

export const PLATFORM_LABELS: Record<Platform, string> = {
  amd_am4: 'AMD AM4',
  amd_am5: 'AMD AM5',
  intel_lga1155: 'Intel LGA1155',
  intel_lga1700: 'Intel LGA1700',
  intel_lga1851: 'Intel LGA1851',
  intel_x99: 'Intel X99',
  intel_xeon_lga2011_3: 'Intel Xeon LGA2011-3',
  unknown: 'Plataforma não informada',
}

export const COMPAT_LABELS: Record<CompatStatus, StatusLabel> = {
  confirmed: {
    label: 'Compatibilidade confirmada',
    short: 'Compatível',
    tone: 'success',
    icon: 'check',
    description: 'Todas as verificações entre as peças foram confirmadas com dados publicados.',
  },
  unknown: {
    label: 'Compatibilidade não confirmada',
    short: 'Não confirmada',
    tone: 'warning',
    icon: 'question',
    description: 'Faltam dados para pelo menos uma verificação. Não presumimos compatibilidade.',
  },
  incompatible: {
    label: 'Incompatível',
    short: 'Incompatível',
    tone: 'error',
    icon: 'block',
    description: 'As fichas mostram que as peças não funcionam juntas.',
  },
}

export const PSU_LABELS: Record<PsuAdequacy, StatusLabel> = {
  adequate_by_model: {
    label: 'Fonte adequada pela estimativa',
    short: 'Adequada (estimativa)',
    tone: 'success',
    icon: 'estimate',
    description:
      'A metodologia psu-v2 (valores publicados, allowances de modelo, margem de 30% e a fonte mínima que a placa de vídeo pede) indica potência suficiente. É uma estimativa, não uma medição.',
  },
  confirmed: {
    label: 'Fonte confirmada',
    short: 'Confirmada',
    tone: 'success',
    icon: 'check',
    description: 'Há evidência direta de consumo ou comportamento elétrico. A metodologia atual não produz este estado.',
  },
  unknown: {
    label: 'Fonte não avaliada',
    short: 'Não avaliada',
    tone: 'warning',
    icon: 'question',
    description: 'Faltam dados essenciais (consumo publicado de CPU/GPU ou potência nominal da fonte).',
  },
  insufficient: {
    label: 'Fonte insuficiente',
    short: 'Insuficiente',
    tone: 'error',
    icon: 'block',
    description: 'Os dados disponíveis já indicam que a fonte não atende à potência exigida.',
  },
}

export const FINANCIAL_LABELS: Record<FinancialStatus, StatusLabel> = {
  within_budget: {
    label: 'Dentro do orçamento',
    short: 'No orçamento',
    tone: 'success',
    icon: 'check',
    description: 'Total conhecido e menor ou igual ao orçamento informado.',
  },
  over_budget: {
    label: 'Acima do orçamento',
    short: 'Acima',
    tone: 'warning',
    icon: 'alert',
    description: 'Total conhecido e maior que o orçamento informado.',
  },
  indeterminate: {
    label: 'Custo indeterminado',
    short: 'Indeterminado',
    tone: 'info',
    icon: 'question',
    description: 'Pelo menos um componente não tem preço registrado em BRL; o total não é calculado.',
  },
}

export const RECOMMENDATION_LABELS: Record<RecommendationStatus, StatusLabel> = {
  recommended: {
    label: 'Recomendada',
    short: 'Recomendada',
    tone: 'primary',
    icon: 'check',
    description: 'Cumpre todos os critérios: compatibilidade confirmada, fonte adequada, preços atuais e orçamento.',
  },
  review: {
    label: 'Com ressalva',
    short: 'Com ressalva',
    tone: 'neutral',
    icon: 'alert',
    description: 'Não cumpre pelo menos um critério; os motivos aparecem na montagem.',
  },
}

export const CATALOG_STATE_LABELS: Record<CatalogState, StatusLabel> = {
  loaded: { label: 'Catálogo carregado', short: 'Carregado', tone: 'success', icon: 'check', description: '' },
  empty: {
    label: 'Catálogo vazio',
    short: 'Vazio',
    tone: 'info',
    icon: 'info',
    description: 'O arquivo de catálogo é válido, mas não tem componentes.',
  },
  unavailable: {
    label: 'Catálogo indisponível',
    short: 'Indisponível',
    tone: 'error',
    icon: 'alert',
    description: 'A lista de peças não carregou.',
  },
}

export const BASIS_LABELS: Record<PowerValueBasis, string> = {
  published: 'valor publicado',
  model_estimate: 'estimativa do modelo',
}

export const RULE_LABELS: Record<string, string> = {
  cpu_motherboard: 'Processador × placa-mãe',
  ram: 'Memória × placa-mãe',
  cooler: 'Cooler × processador',
  case: 'Gabinete × placa-mãe',
  cooler_case: 'Cooler × gabinete',
  gpu_case: 'Placa de vídeo × gabinete',
  gpu: 'Placa de vídeo',
  psu: 'Fonte',
}

export function ruleLabel(rule: string | null): string {
  if (!rule) return 'Geral'
  return RULE_LABELS[rule] ?? rule
}

export const REVIEW_REASON_LABELS: Record<string, { title: string; tone: Tone }> = {
  compatibility_unknown: { title: 'Compatibilidade não confirmada', tone: 'warning' },
  psu_unknown: { title: 'Fonte não avaliada', tone: 'warning' },
  psu_insufficient: { title: 'Fonte insuficiente', tone: 'error' },
  over_budget: { title: 'Acima do orçamento', tone: 'warning' },
  cost_indeterminate: { title: 'Custo indeterminado', tone: 'info' },
  stale_price: { title: 'Preço desatualizado', tone: 'warning' },
  unavailable_offer: { title: 'Oferta indisponível', tone: 'warning' },
  availability_unknown: { title: 'Disponibilidade não informada', tone: 'info' },
  incomparable_price: { title: 'Preço em outra moeda', tone: 'info' },
  spec_conflict: { title: 'Conflito de especificação', tone: 'warning' },
  not_recommended: { title: 'Não recomendada', tone: 'neutral' },
}

export function reviewReasonLabel(code: string): { title: string; tone: Tone } {
  return REVIEW_REASON_LABELS[code] ?? { title: code, tone: 'neutral' }
}

export const SPEC_LABELS: Record<string, string> = {
  tdp_watts: 'TDP',
  base_clock_ghz: 'Clock base',
  turbo_clock_ghz: 'Clock turbo',
  cache_mb: 'Cache',
  cores: 'Núcleos',
  threads: 'Threads',
  memory_types: 'Memória suportada',
  integrated_graphics: 'Gráficos integrados',
  chipset: 'Chipset',
  ram_type: 'Tipo de memória',
  memory_type: 'Tipo de memória',
  ram_slots: 'Slots de memória',
  memory_slots: 'Slots de memória',
  max_ram_gb: 'RAM máxima',
  memory_channels: 'Canais de memória',
  m2_slots: 'Slots M.2',
  sata_ports: 'Portas SATA',
  ecc_support: 'Suporte a ECC',
  ecc_type: 'Tipo ECC',
  form_factor: 'Formato',
  voltage: 'Tensão',
  speed_mhz: 'Frequência',
  cas_latency: 'Latência CAS',
  pcie_version: 'PCIe',
  sata_version: 'SATA',
  usb_version: 'USB',
  interface: 'Interface',
  wattage: 'Potência nominal',
  efficiency: 'Eficiência',
  pfc: 'PFC',
  standard: 'Padrão',
  read_mb_s: 'Leitura',
  write_mb_s: 'Escrita',
  power_draw_watts: 'Consumo',
  recommended_psu_watts: 'Fonte mínima recomendada',
  driver_support: 'Driver',
  cooling_capacity_watts: 'Capacidade térmica',
  includes_psu: 'Inclui fonte',
  capacity_gb: 'Capacidade',
  memory_gb: 'Memória de vídeo',
  socket: 'Sockets suportados',
  fan_size_mm: 'Ventoinha',
  kit: 'Kit',
  modules: 'Módulos',
  thickness_mm: 'Espessura',
  height_mm: 'Altura',
  length_mm: 'Comprimento',
  max_cooler_height_mm: 'Altura máxima do cooler',
  max_gpu_length_mm: 'Comprimento máximo da placa de vídeo',
  type: 'Tipo',
}

const SPEC_UNITS: Record<string, string> = {
  tdp_watts: ' W',
  base_clock_ghz: ' GHz',
  turbo_clock_ghz: ' GHz',
  cache_mb: ' MB',
  max_ram_gb: ' GB',
  speed_mhz: ' MHz',
  wattage: ' W',
  read_mb_s: ' MB/s',
  write_mb_s: ' MB/s',
  power_draw_watts: ' W',
  recommended_psu_watts: ' W',
  cooling_capacity_watts: ' W',
  capacity_gb: ' GB',
  memory_gb: ' GB',
  fan_size_mm: ' mm',
  thickness_mm: ' mm',
  height_mm: ' mm',
  length_mm: ' mm',
  max_cooler_height_mm: ' mm',
  max_gpu_length_mm: ' mm',
  voltage: ' V',
}

const SPEC_VALUE_LABELS: Record<string, string> = {
  legacy: 'só correções, sem ajustes para jogos novos',
  yes: 'Sim',
  no: 'Não',
  true: 'Sim',
  false: 'Não',
  active: 'Ativo',
  passive: 'Passivo',
  non_ecc: 'Sem ECC',
  registered: 'Registrada (RDIMM)',
  unbuffered: 'Sem buffer (UDIMM)',
  registered_and_unbuffered: 'Registrada e sem buffer',
  unknown: 'Não informado',
}

export function specLabel(key: string): string {
  return SPEC_LABELS[key] ?? key.replace(/_/g, ' ').replace(/^\w/, (c) => c.toUpperCase())
}

export function specValue(key: string, value: string): string {
  const mapped = SPEC_VALUE_LABELS[value.toLowerCase()]
  if (mapped) return mapped
  const unit = SPEC_UNITS[key]
  if (unit && /^\d+([.,]\d+)?$/.test(value)) return `${value.replace('.', ',')}${unit}`
  return value
}

/** Grupos de especificações para leitura; o restante cai em "Outros". */
export const SPEC_GROUPS: ReadonlyArray<{ title: string; keys: readonly string[] }> = [
  {
    title: 'Desempenho',
    keys: ['cores', 'threads', 'base_clock_ghz', 'turbo_clock_ghz', 'cache_mb', 'read_mb_s', 'write_mb_s', 'memory_gb', 'capacity_gb', 'driver_support'],
  },
  {
    title: 'Memória e plataforma',
    keys: ['memory_types', 'ram_type', 'memory_type', 'ram_slots', 'memory_slots', 'max_ram_gb', 'memory_channels', 'ecc_support', 'ecc_type', 'speed_mhz', 'cas_latency', 'kit', 'modules', 'chipset', 'socket', 'integrated_graphics'],
  },
  {
    title: 'Energia',
    keys: ['tdp_watts', 'power_draw_watts', 'recommended_psu_watts', 'wattage', 'efficiency', 'pfc', 'standard', 'voltage', 'cooling_capacity_watts', 'includes_psu'],
  },
  {
    title: 'Físico e conexões',
    keys: ['form_factor', 'interface', 'pcie_version', 'sata_version', 'sata_ports', 'm2_slots', 'usb_version', 'height_mm', 'length_mm', 'max_cooler_height_mm', 'max_gpu_length_mm', 'fan_size_mm', 'thickness_mm', 'type'],
  },
]

/** Especificação de destaque por categoria, usada nos cartões. */
export const HEADLINE_SPECS: Record<ComponentType, readonly string[]> = {
  cpu: ['cores', 'threads', 'base_clock_ghz', 'tdp_watts'],
  motherboard: ['chipset', 'ram_type', 'ram_slots', 'form_factor'],
  ram: ['capacity_gb', 'ram_type', 'speed_mhz', 'ecc_type'],
  storage: ['capacity_gb', 'interface', 'form_factor', 'read_mb_s'],
  gpu: ['memory_gb', 'memory_type', 'interface', 'power_draw_watts'],
  cooler: ['cooling_capacity_watts', 'fan_size_mm', 'socket'],
  case: ['form_factor', 'includes_psu'],
  psu: ['wattage', 'efficiency', 'pfc', 'standard'],
  other: [],
}

/**
 * Leitura em português dos códigos de `compatibility_checks` (`backend/src/compatibility/rules.rs`).
 * Código desconhecido cai no `reason` da API; o status vem sempre do motor.
 */
export const CHECK_CODE_TEXT: Record<string, string> = {
  cpu_supported: 'O processador está na lista da placa-mãe.',
  cpu_supported_bios_unlisted: 'A placa-mãe aceita o processador, mas a fonte não diz a partir de qual versão da BIOS.',
  cpu_supported_min_bios: 'O processador está na lista da placa-mãe, a partir de uma versão da BIOS.',
  cpu_beta_bios_only: 'A placa-mãe só aceita este processador com uma BIOS de teste (beta). Não recomendamos.',
  cpu_not_listed: 'O encaixe é o mesmo, mas o fabricante não lista este processador para a placa-mãe.',
  missing_cpu_support_data: 'O encaixe é o mesmo, mas não achamos uma lista que confirme este processador na placa-mãe.',
  socket_mismatch: 'O socket do processador e o da placa-mãe são diferentes.',
  platform_mismatch: 'Processador e placa-mãe pertencem a plataformas diferentes.',
  missing_socket_data: 'Faltam dados de socket ou de plataforma para comparar as duas peças.',
  ram_compatible: 'O tipo de memória coincide com o da placa, sem exceder os slots informados e sem impedimento de ECC.',
  memory_type_mismatch: 'O tipo de memória do módulo é diferente do aceito pela placa.',
  memory_slots_exceeded: 'A quantidade de módulos excede os slots informados pela placa.',
  missing_memory_slots: 'A placa-mãe não informa quantos pentes aceita.',
  missing_memory_type: 'A placa-mãe não informa o tipo de memória.',
  missing_ram_type: 'O módulo não informa o tipo de memória.',
  missing_ecc_support: 'O módulo é ECC registrada e a placa não documenta se oferece suporte.',
  ecc_not_supported: 'A placa documenta que não aceita memória ECC registrada.',
  cooler_included: 'O cooler vem na caixa do processador.',
  cooler_socket_match: 'O socket do processador está entre os documentados pelo cooler.',
  cooler_socket_mismatch: 'O socket do processador não está entre os documentados pelo cooler.',
  cooler_tdp_insufficient: 'A capacidade térmica do cooler é menor que o TDP do processador.',
  missing_cooler_socket_data: 'Faltam dados de socket do cooler ou do processador.',
  case_form_match: 'O gabinete aceita o formato da placa-mãe.',
  case_form_mismatch: 'O gabinete não aceita o formato da placa-mãe.',
  missing_case_form_factor_data: 'Faltam dados de formato da placa-mãe ou do gabinete.',
  cooler_height_ok: 'A altura do cooler cabe no gabinete.',
  cooler_too_tall: 'O cooler é mais alto do que o gabinete aceita.',
  missing_cooler_height_data: 'Falta a altura do cooler ou o limite do gabinete.',
  gpu_length_ok: 'O comprimento da placa de vídeo cabe no gabinete.',
  gpu_too_long: 'A placa de vídeo é mais comprida do que o gabinete aceita.',
  gpu_interface_ok: 'A placa de vídeo documenta interface PCI Express.',
  missing_gpu_interface: 'A placa de vídeo não documenta a interface.',
  unsupported_gpu_interface: 'A interface documentada pela placa de vídeo não é PCI Express.',
}

export function checkText(code: string, reason: string): string {
  return CHECK_CODE_TEXT[code] ?? reason
}

/** O nome da categoria no meio de uma frase: "memória RAM", "placa de vídeo". */
export function inSentence(label: string): string {
  return label.toLowerCase().replace(/\bram\b/, 'RAM')
}
