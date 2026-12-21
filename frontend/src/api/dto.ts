/**
 * Contratos JSON do backend Rust (`backend/src/api/dto.rs`, `backend/src/domain/enums.rs`,
 * `docs/API_CONTRACT.md`). Campo a campo; nada aqui é inventado.
 */

export type ComponentType = 'cpu' | 'motherboard' | 'ram' | 'storage' | 'gpu' | 'psu' | 'cooler' | 'case' | 'other'
export const COMPONENT_TYPES: readonly ComponentType[] = ['cpu', 'motherboard', 'ram', 'storage', 'gpu', 'psu', 'cooler', 'case', 'other']

export type Platform = 'amd_am4' | 'amd_am5' | 'intel_lga1700' | 'intel_lga1851' | 'intel_x99' | 'intel_xeon_lga2011_3' | 'unknown'
export const PLATFORMS: readonly Platform[] = ['amd_am4', 'amd_am5', 'intel_lga1700', 'intel_lga1851', 'intel_x99', 'intel_xeon_lga2011_3', 'unknown']

export type Currency = 'BRL' | 'USD' | 'EUR'
export const CURRENCIES: readonly Currency[] = ['BRL', 'USD', 'EUR']

export type CompatStatus = 'confirmed' | 'unknown' | 'incompatible'
export const COMPAT_STATUSES: readonly CompatStatus[] = ['confirmed', 'unknown', 'incompatible']

export type PsuAdequacy = 'adequate_by_model' | 'insufficient' | 'unknown' | 'confirmed'
export const PSU_ADEQUACIES: readonly PsuAdequacy[] = ['adequate_by_model', 'insufficient', 'unknown', 'confirmed']

/** Idade do preço avaliada pelo backend contra o instante da resposta (`docs/API_CONTRACT.md#freshness`). */
export type PriceFreshness = 'fresh' | 'aging' | 'stale'
export const PRICE_FRESHNESSES: readonly PriceFreshness[] = ['fresh', 'aging', 'stale']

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

export interface PriceOut {
  /** Id estável do registro de preço; a saída para a loja passa por `/r/{id}`. */
  id: string
  component_id: string
  store: string
  price_cents: number
  currency: Currency
  last_updated_iso8601: string
  source: string
  url: string | null
  in_stock: boolean | null
  note: string | null
  freshness: PriceFreshness | null
}

export interface ComponentOut {
  id: string
  component_type: ComponentType
  name: string
  brand: string | null
  platform: Platform
  socket: string | null
  specs: Record<string, string>
  notes: string | null
  spec_conflicts: string[]
  image_url: string | null
  image_source_url: string | null
  image_verified_at: string | null
  /** Preço em destaque (primeiro em BRL ou, sem BRL, o primeiro registrado). `null` dentro de montagens. */
  price_cents: number | null
  price_currency: Currency | null
  price_store: string | null
  price_source: string | null
  price_url: string | null
  price_updated_at: string | null
  price_in_stock: boolean | null
  price_note: string | null
  price_freshness: PriceFreshness | null
  prices: PriceOut[]
}

export interface CatalogInfoOut {
  state: CatalogState
  format_version: number | null
  updated_at: string | null
  component_count: number
  price_count: number
  /** Até esta idade, em dias, o preço é `fresh`. */
  fresh_price_days: number
  /** Acima desta idade o preço é `stale` e a configuração não é recomendada. */
  max_price_age_days: number
  explanation: string | null
}

export interface CatalogResponse {
  components: ComponentOut[]
  catalog: CatalogInfoOut
  explanation: string | null
}

export interface RuleCheck {
  rule: string
  status: CompatStatus
  reason: string
  code: string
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
  cooler: ComponentOut
  case: ComponentOut
  compatibility: CompatStatus
  compatibility_notes: string[]
  compatibility_checks: RuleCheck[]
  psu_adequacy: PsuAdequacy
  psu_assessment: PowerAssessment
  recommendation_status: RecommendationStatus
  financial_status: FinancialStatus
  total_price_cents: number | null
  known_subtotal_cents: number
  currency: Currency
  price_freshness: PriceFreshness | null
  oldest_price_observed_at: string | null
  /** "Preço visto em DD/MM/AAAA — confira na loja." quando o pior estado é `aging`. */
  price_notice: string | null
  missing_price_component_ids: string[]
  stale_price_component_ids: string[]
  aging_price_component_ids: string[]
  incomparable_price_component_ids: string[]
  spec_conflict_component_ids: string[]
  /** Peças cujo preço selecionado foi observado como indisponível. */
  out_of_stock_component_ids: string[]
  power_missing_component_ids: string[]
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

export interface MountRecommendResponse {
  configs: BuildConfigOut[]
  configs_pagination: PageInfoOut
  review_candidates: ReviewCandidateOut[]
  review_candidates_pagination: PageInfoOut
  explanation: string | null
  /** Montagens geradas pela busca: recomendadas mais as em revisão. */
  generated_total: number
  /** A busca parou no limite de combinações e parte delas não foi visitada. */
  limit_reached: boolean
}

export interface MountRecommendRequest {
  budget_cents: number
  /** Peças que toda montagem deve usar: ids do catálogo, no máximo um por categoria. */
  must_use_existing?: string[]
}

export interface ApiErrorBody {
  error_code: string
  message: string
  details: string | null
}

/** Tamanho padrão de página do contrato; o máximo aceito é 100 (`backend/src/api/validation.rs`). */
export const PAGE_SIZE_DEFAULT = 20
