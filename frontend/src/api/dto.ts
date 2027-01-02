/**
 * Contratos JSON do backend Rust (`backend/src/api/dto.rs`, `backend/src/domain/enums.rs`,
 * `docs/API_CONTRACT.md`). Campo a campo; nada aqui é inventado.
 */

export type ComponentType = 'cpu' | 'motherboard' | 'ram' | 'storage' | 'gpu' | 'psu' | 'cooler' | 'case' | 'other'
export const COMPONENT_TYPES: readonly ComponentType[] = ['cpu', 'motherboard', 'ram', 'storage', 'gpu', 'psu', 'cooler', 'case', 'other']

export type Platform = 'amd_am4' | 'amd_am5' | 'intel_lga1155' | 'intel_lga1700' | 'intel_lga1851' | 'intel_x99' | 'intel_xeon_lga2011_3' | 'unknown'
export const PLATFORMS: readonly Platform[] = ['amd_am4', 'amd_am5', 'intel_lga1155', 'intel_lga1700', 'intel_lga1851', 'intel_x99', 'intel_xeon_lga2011_3', 'unknown']

export type Currency = 'BRL' | 'USD' | 'EUR'
export const CURRENCIES: readonly Currency[] = ['BRL', 'USD', 'EUR']

export type CompatStatus = 'confirmed' | 'unknown' | 'incompatible'
export const COMPAT_STATUSES: readonly CompatStatus[] = ['confirmed', 'unknown', 'incompatible']

export type PsuAdequacy = 'adequate_by_model' | 'insufficient' | 'unknown' | 'confirmed'
export const PSU_ADEQUACIES: readonly PsuAdequacy[] = ['adequate_by_model', 'insufficient', 'unknown', 'confirmed']

/**
 * O que dá para fazer hoje com uma peça do catálogo. `ready`: à venda avulsa e entra numa montagem recomendada com tudo
 * confirmado. `kit_only`: só entra comprada num kit. `unconfirmed`: à venda, mas sem montagem que o motor recomende.
 * `unavailable`: sem oferta em estoque.
 */
export const BUILD_STATUSES = ['ready', 'kit_only', 'unconfirmed', 'unavailable'] as const
export type BuildStatus = (typeof BUILD_STATUSES)[number]

export type RecommendationStatus = 'recommended' | 'review'
export const RECOMMENDATION_STATUSES: readonly RecommendationStatus[] = ['recommended', 'review']

export type PowerValueBasis = 'published' | 'model_estimate'
export const POWER_VALUE_BASES: readonly PowerValueBasis[] = ['published', 'model_estimate']

export type FinancialStatus = 'within_budget' | 'over_budget' | 'indeterminate'
export const FINANCIAL_STATUSES: readonly FinancialStatus[] = ['within_budget', 'over_budget', 'indeterminate']

export type CatalogState = 'loaded' | 'empty' | 'unavailable'
export const CATALOG_STATES: readonly CatalogState[] = ['loaded', 'empty', 'unavailable']

export interface HealthResponse {
  status: string
}

/** Como o preço foi obtido. `manual`: lido na página da loja (C-02). `api`: API oficial de afiliados da loja. */
export const OFFER_ORIGINS = ['manual', 'api'] as const
export type OfferOrigin = (typeof OFFER_ORIGINS)[number]

/** Validade do preço calculada pelo backend: até 7 dias `fresh`, 8–30 `aging`, acima de 30 `stale`. */
export const PRICE_FRESHNESS = ['fresh', 'aging', 'stale'] as const
export type PriceFreshness = (typeof PRICE_FRESHNESS)[number]

export const SELLERS = ['store', 'official', 'partner'] as const
/** `store`: a própria loja. `official`: loja com selo de oficial dentro de um marketplace. `partner`: outro vendedor dentro dela. */
export type SoldBy = (typeof SELLERS)[number]

export interface PriceOut {
  /** Id estável do registro de preço; usado em `/r/{id}`. */
  id: string
  component_id: string
  store: string
  price_cents: number
  /** Valor à vista no PIX, só informativo: orçamento e ordenação usam `price_cents`. */
  pix_price_cents: number | null
  /** Imposto estimado já somado em `price_cents`; `null` em oferta nacional. */
  import_tax_cents: number | null
  currency: Currency
  last_updated_iso8601: string
  freshness: PriceFreshness | null
  source: string
  url: string | null
  in_stock: boolean | null
  note: string | null
  /** `null` quando o catálogo não informa a origem, ou quando o backend de rollback não envia o campo. */
  origin: OfferOrigin | null
  /** `null` quando a página não deixa claro quem vende. */
  sold_by: SoldBy | null
  /** Nome do vendedor oficial ou parceiro; `null` quando é a própria loja ou não se sabe. */
  seller: string | null
}

/** Cooler que vem na caixa do processador, quando a página do produto diz isso. */
export interface IncludedCooler {
  name: string
  height_mm: number
  source_url: string
  height_source_url: string
  checked_at: string
}

export interface ComponentOut {
  id: string
  component_type: ComponentType
  name: string
  /** Nome curto para listas; igual a `name` quando o catálogo não tem um. */
  short_name: string
  brand: string | null
  platform: Platform
  socket: string | null
  specs: Record<string, string>
  notes: string | null
  spec_conflicts: string[]
  image_url: string | null
  image_source_url: string | null
  image_verified_at: string | null
  /** Só processadores. */
  included_cooler: IncludedCooler | null
  /** Só memória: o id do pente de que este item são dois iguais, do mesmo anúncio. */
  pair_of: string | null
  /** Kits do catálogo que trazem esta peça; vazio dentro de uma montagem. */
  kit_ids: string[]
  /** `null` dentro de uma montagem. */
  build_status: BuildStatus | null
  /** Oferta em destaque, a mesma que o motor soma. `null` dentro de montagens. */
  price_id: string | null
  /** A oferta usada quando a pessoa paga no PIX; pode ser de outra loja. */
  pix_price_id: string | null
  /** As mesmas duas, só entre as ofertas da própria loja ou de loja oficial. */
  store_price_id: string | null
  store_pix_price_id: string | null
  price_cents: number | null
  pix_price_cents: number | null
  /** Imposto estimado já somado em `price_cents`; `null` em oferta nacional. */
  import_tax_cents: number | null
  price_currency: Currency | null
  price_store: string | null
  price_source: string | null
  price_url: string | null
  price_updated_at: string | null
  price_freshness: PriceFreshness | null
  price_in_stock: boolean | null
  price_note: string | null
  price_origin: OfferOrigin | null
  prices: PriceOut[]
}

export interface CatalogInfoOut {
  state: CatalogState
  format_version: number | null
  updated_at: string | null
  component_count: number
  price_count: number
  fresh_price_days: number
  max_price_age_days: number
  explanation: string | null
}

interface Kit {
  id: string
  name: string
  /** Sempre um processador e uma placa-mãe; memória e cooler são opcionais. */
  component_ids: string[]
  /** O que saber antes de comprar. Com algum, o kit só entra fora do modo seguro. */
  risks: string[]
  /** Os mesmos avisos em poucas palavras, para lugar sem espaço; `null` sem risco. */
  risk_summary: string | null
}

/** Peças vendidas juntas, num anúncio só. */
export interface KitOut extends Kit {
  /** A oferta que o motor usa. */
  price_id: string | null
  prices: PriceOut[]
}

/** O kit de uma montagem, com a oferta que entrou na soma. */
export interface BuildKitOut extends Kit {
  offer: PriceOut
}

export interface CatalogResponse {
  components: ComponentOut[]
  kits: KitOut[]
  catalog: CatalogInfoOut
  explanation: string | null
}

export interface RuleCheck {
  rule: string
  status: CompatStatus
  reason: string
  code: string
}

export const CPU_SUPPORT_STATUSES = ['supported', 'beta_bios_only', 'not_listed'] as const
export type CpuSupportStatus = (typeof CPU_SUPPORT_STATUSES)[number]
export const SUPPORT_SOURCES = ['manufacturer', 'store'] as const
export type SupportSource = (typeof SUPPORT_SOURCES)[number]

/** O que a lista da placa-mãe diz do processador. */
export interface CpuSupport {
  cpu_id: string
  status: CpuSupportStatus
  /** Versão mínima da BIOS; `null` quando a lista não exige uma. */
  min_bios: string | null
  /** A fonte aceita o processador, mas não publica a partir de qual BIOS. */
  bios_unlisted: boolean
  source: SupportSource
  source_url: string
  checked_at: string
}

export interface PowerComponentEstimate {
  component_id: string
  component_type: ComponentType
  watts: number
  basis: PowerValueBasis
  source: string
}

export interface PowerAssessment {
  psu_component_id: string | null
  psu_watts: number | null
  adequacy: PsuAdequacy
  reason: string
  code: string
  method: string
  safety_margin_percent: number
  published_watts: number
  allowance_watts: number
  subtotal_watts: number
  safety_margin_watts: number
  required_watts: number
  /** O mínimo que o fabricante da placa de vídeo pede para a fonte, quando publicado. */
  gpu_recommended_psu_watts: number | null
  power_data_complete: boolean
  missing_component_ids: string[]
  estimates: PowerComponentEstimate[]
}

export interface BuildConfigOut {
  id: string
  cpu: ComponentOut
  motherboard: ComponentOut
  ram: ComponentOut[]
  storage: ComponentOut[]
  gpu: ComponentOut | null
  psu: ComponentOut
  /** `null` quando vale o cooler que vem na caixa do processador (`cpu.included_cooler`). */
  cooler: ComponentOut | null
  case: ComponentOut
  compatibility: CompatStatus
  compatibility_notes: string[]
  compatibility_checks: RuleCheck[]
  /** `null` sem dado para o par processador e placa-mãe, ou em backend antigo. */
  cpu_support: CpuSupport | null
  gpu_length_unverified: UnverifiedGpuLength | null
  /** A placa de vídeo passa do que o processador acompanha: precisa de aviso. */
  gpu_outpaces_cpu: boolean
  psu_adequacy: PsuAdequacy
  psu_assessment: PowerAssessment
  recommendation_status: RecommendationStatus
  financial_status: FinancialStatus
  total_price_cents: number | null
  known_subtotal_cents: number
  currency: Currency
  price_freshness: PriceFreshness | null
  oldest_price_observed_at: string | null
  price_notice: string | null
  missing_price_component_ids: string[]
  stale_price_component_ids: string[]
  aging_price_component_ids: string[]
  unavailable_component_ids: string[]
  availability_unknown_component_ids: string[]
  incomparable_price_component_ids: string[]
  spec_conflict_component_ids: string[]
  power_missing_component_ids: string[]
  /** Peças que a pessoa já tem nesta montagem; não entram no total. Ausente no backend antigo vale []. */
  owned_component_ids: string[]
  /** O kit comprado no lugar de parte das peças; `null` com todas avulsas. */
  kit: BuildKitOut | null
}

export interface ReviewReasonOut {
  code: string
  message: string
  rule: string | null
  component_ids: string[]
}

export interface ReviewCandidateOut extends BuildConfigOut {
  review_reasons: ReviewReasonOut[]
}

export interface PageInfoOut {
  page: number
  page_size: number
  total: number
  total_pages: number
  has_next: boolean
  next_page: number | null
}

export const PICK_KINDS = ['cheapest', 'balanced', 'best'] as const
export type PickKind = (typeof PICK_KINDS)[number]

/** O mesmo nível de PC sem o risco do kit; pode passar do orçamento. */
export interface WithoutRiskOut {
  component_ids: string[]
  total_price_cents: number
}

export interface PickOut {
  kind: PickKind
  config: BuildConfigOut
  /** Só em opção de kit com risco. */
  without_risk: WithoutRiskOut | null
}

/** Falta medida para conferir a placa de vídeo no gabinete. */
export interface UnverifiedGpuLength {
  max_length_mm: number | null
}

/** `POST /api/v1/mount/options`: como uma peça combina com as da bancada. */
export interface PartOption {
  component_id: string
  /** `null` quando não há o que comparar. */
  fit: CompatStatus | null
  problems: RuleCheck[]
  /** O que ainda faltaria escolher com esta peça. */
  missing_component_types: ComponentType[]
}

export interface NextUpgradeOut {
  config: BuildConfigOut
  over_budget_cents: number
  /** O que melhora em relação à melhor opção; nada piora. */
  improved: ComponentType[]
}

export interface PixUpgradeOut {
  /** Total no PIX. */
  config: BuildConfigOut
  improved: ComponentType[]
  /** O que piora em relação à melhor opção no cartão. */
  reduced: ComponentType[]
}

export interface MountRecommendResponse {
  /** Até três opções em destaque, da mais barata para a mais cara. */
  picks: PickOut[]
  /** Só quando nada cabe no orçamento: a montagem recomendável mais barata. */
  cheapest_available: BuildConfigOut | null
  /** A montagem mais barata que cabe, quando ela não está em `picks`. */
  cheapest_within_budget: BuildConfigOut | null
  /** O passo seguinte à melhor opção, acima do orçamento. */
  next_upgrade: NextUpgradeOut | null
  /** O que o mesmo valor compra no PIX, quando compensa avisar. */
  pix_upgrade: PixUpgradeOut | null
  configs: BuildConfigOut[]
  configs_pagination: PageInfoOut
  review_candidates: ReviewCandidateOut[]
  review_candidates_pagination: PageInfoOut
  /** A busca parou no limite: `review_candidates` pode estar incompleta. */
  limit_reached: boolean
  explanation: string | null
}

export interface MountRecommendRequest {
  budget_cents: number
  /** Peças fixadas pelo usuário (no máximo uma por categoria de montagem). */
  must_use_existing?: string[]
  /** Peças que a pessoa já tem: fixas, mas custando zero no total. */
  owned_component_ids?: string[]
  /** Soma e escolhe ofertas pelo preço no PIX. */
  pay_with_pix?: boolean
  store_sold_only?: boolean
  /** Muda só quais montagens viram destaque. */
  usage?: 'games' | 'work'
}

/** `POST /api/v1/mount/check`: avaliação das peças escolhidas à mão, mesmo com a montagem incompleta. */
export interface MountCheckResponse {
  /** `null` quando as peças presentes ainda não permitem nenhuma verificação. */
  compatibility: CompatStatus | null
  compatibility_checks: RuleCheck[]
  /** A montagem completa, avaliada e somada; `null` se falta peça ou há incompatibilidade. */
  config: BuildConfigOut | null
  /** `null` sem dado para o par processador e placa-mãe, ou em backend antigo. */
  cpu_support: CpuSupport | null
  gpu_length_unverified: UnverifiedGpuLength | null
  /** A placa de vídeo passa do que o processador acompanha. */
  gpu_outpaces_cpu: boolean
  missing_component_types: ComponentType[]
  /** Só vem com a montagem completa ou quando a fonte já é insuficiente. */
  psu_assessment: PowerAssessment | null
  spec_conflict_component_ids: string[]
}

export interface ApiErrorBody {
  error_code: string
  message: string
  details: string | null
}

/** Tamanho padrão de página do contrato; o máximo aceito é 100 (`backend/src/api/validation.rs`). */
export const PAGE_SIZE_DEFAULT = 20
