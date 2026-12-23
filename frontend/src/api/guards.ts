/**
 * Validação das respostas externas. Campo obrigatório ausente, tipo errado ou enum desconhecido
 * geram `GuardError` com o caminho do campo; campos extras são ignorados.
 */
import {
  BUILD_STATUSES,
  SELLERS,
  CATALOG_STATES,
  COMPAT_STATUSES,
  COMPONENT_TYPES,
  CPU_SUPPORT_STATUSES,
  CURRENCIES,
  FINANCIAL_STATUSES,
  OFFER_ORIGINS,
  PICK_KINDS,
  PLATFORMS,
  POWER_VALUE_BASES,
  PRICE_FRESHNESS,
  PSU_ADEQUACIES,
  RECOMMENDATION_STATUSES,
  SUPPORT_SOURCES,
  type ApiErrorBody,
  type BuildConfigOut,
  type CatalogInfoOut,
  type BuildKitOut,
  type KitOut,
  type CatalogResponse,
  type ComponentOut,
  type ComponentType,
  type CpuSupport,
  type HealthResponse,
  type IncludedCooler,
  type MountCheckResponse,
  type MountRecommendResponse,
  type NextUpgradeOut,
  type PixUpgradeOut,
  type PartOption,
  type PageInfoOut,
  type PickOut,
  type PowerAssessment,
  type PowerComponentEstimate,
  type PriceOut,
  type ReviewCandidateOut,
  type ReviewReasonOut,
  type RuleCheck,
  type UnverifiedGpuLength,
} from './dto'

export class GuardError extends Error {
  readonly path: string

  constructor(path: string, expected: string, received: unknown) {
    super(`${path}: esperado ${expected}, recebido ${describe(received)}`)
    this.name = 'GuardError'
    this.path = path
  }
}

function describe(value: unknown): string {
  if (value === null) return 'null'
  if (Array.isArray(value)) return 'array'
  if (typeof value === 'string') return `"${value.length > 40 ? `${value.slice(0, 40)}…` : value}"`
  return typeof value
}

type Obj = Record<string, unknown>

function obj(value: unknown, path: string): Obj {
  if (typeof value !== 'object' || value === null || Array.isArray(value)) {
    throw new GuardError(path, 'objeto', value)
  }
  return value as Obj
}

function str(o: Obj, key: string, path: string): string {
  const v = o[key]
  if (typeof v !== 'string') throw new GuardError(`${path}.${key}`, 'string', v)
  return v
}

function optStr(o: Obj, key: string, path: string): string | null {
  const v = o[key]
  if (v === null || v === undefined) return null
  if (typeof v !== 'string') throw new GuardError(`${path}.${key}`, 'string ou null', v)
  return v
}

function num(o: Obj, key: string, path: string): number {
  const v = o[key]
  if (typeof v !== 'number' || !Number.isFinite(v)) throw new GuardError(`${path}.${key}`, 'número', v)
  return v
}

function optNum(o: Obj, key: string, path: string): number | null {
  const v = o[key]
  if (v === null || v === undefined) return null
  if (typeof v !== 'number' || !Number.isFinite(v)) throw new GuardError(`${path}.${key}`, 'número ou null', v)
  return v
}

function bool(o: Obj, key: string, path: string): boolean {
  const v = o[key]
  if (typeof v !== 'boolean') throw new GuardError(`${path}.${key}`, 'booleano', v)
  return v
}

function optBool(o: Obj, key: string, path: string): boolean | null {
  const v = o[key]
  if (v === null || v === undefined) return null
  if (typeof v !== 'boolean') throw new GuardError(`${path}.${key}`, 'booleano ou null', v)
  return v
}

function arr<T>(o: Obj, key: string, path: string, item: (value: unknown, itemPath: string) => T): T[] {
  const v = o[key]
  if (!Array.isArray(v)) throw new GuardError(`${path}.${key}`, 'array', v)
  return v.map((entry, index) => item(entry, `${path}.${key}[${index}]`))
}

function strArray(o: Obj, key: string, path: string): string[] {
  return arr(o, key, path, (value, itemPath) => {
    if (typeof value !== 'string') throw new GuardError(itemPath, 'string', value)
    return value
  })
}

/** Campo que o backend de rollback em Python não envia: ausente vale lista vazia, tipo errado é erro. */
function optStrArray(o: Obj, key: string, path: string): string[] {
  return o[key] === undefined ? [] : strArray(o, key, path)
}

function enumOf<T extends string>(values: readonly T[]) {
  return (o: Obj, key: string, path: string): T => {
    const v = o[key]
    if (typeof v !== 'string' || !(values as readonly string[]).includes(v)) {
      throw new GuardError(`${path}.${key}`, `um de ${values.join('|')}`, v)
    }
    return v as T
  }
}

function optEnumOf<T extends string>(values: readonly T[]) {
  const required = enumOf(values)
  return (o: Obj, key: string, path: string): T | null => {
    const v = o[key]
    if (v === null || v === undefined) return null
    return required(o, key, path)
  }
}

const componentType = enumOf(COMPONENT_TYPES)
const platform = enumOf(PLATFORMS)
const currency = enumOf(CURRENCIES)
const optOrigin = optEnumOf(OFFER_ORIGINS)
const optFreshness = optEnumOf(PRICE_FRESHNESS)
const optCurrency = optEnumOf(CURRENCIES)
const optBuildStatus = optEnumOf(BUILD_STATUSES)
const compatStatus = enumOf(COMPAT_STATUSES)
const optCompatStatus = optEnumOf(COMPAT_STATUSES)
const psuAdequacy = enumOf(PSU_ADEQUACIES)
const cpuSupportStatus = enumOf(CPU_SUPPORT_STATUSES)
const supportSource = enumOf(SUPPORT_SOURCES)
const recommendationStatus = enumOf(RECOMMENDATION_STATUSES)
const pickKind = enumOf(PICK_KINDS)
const financialStatus = enumOf(FINANCIAL_STATUSES)
const catalogState = enumOf(CATALOG_STATES)
const powerBasis = enumOf(POWER_VALUE_BASES)

function specs(o: Obj, path: string): Record<string, string> {
  const raw = obj(o['specs'], `${path}.specs`)
  const out: Record<string, string> = {}
  for (const [key, value] of Object.entries(raw)) {
    if (typeof value !== 'string') throw new GuardError(`${path}.specs.${key}`, 'string', value)
    out[key] = value
  }
  return out
}

export function parseHealth(value: unknown): HealthResponse {
  const o = obj(value, 'health')
  return { status: str(o, 'status', 'health') }
}

export function parsePrice(value: unknown, path = 'price'): PriceOut {
  const o = obj(value, path)
  return {
    id: str(o, 'id', path),
    component_id: str(o, 'component_id', path),
    store: str(o, 'store', path),
    price_cents: num(o, 'price_cents', path),
    pix_price_cents: optNum(o, 'pix_price_cents', path),
    import_tax_cents: optNum(o, 'import_tax_cents', path),
    currency: currency(o, 'currency', path),
    last_updated_iso8601: str(o, 'last_updated_iso8601', path),
    freshness: optFreshness(o, 'freshness', path),
    source: str(o, 'source', path),
    url: optStr(o, 'url', path),
    in_stock: optBool(o, 'in_stock', path),
    note: optStr(o, 'note', path),
    origin: optOrigin(o, 'origin', path),
    sold_by: SELLERS.find((seller) => seller === o['sold_by']) ?? null,
    seller: optStr(o, 'seller', path),
  }
}

export function parseComponent(value: unknown, path = 'component'): ComponentOut {
  const o = obj(value, path)
  return {
    id: str(o, 'id', path),
    component_type: componentType(o, 'component_type', path),
    name: str(o, 'name', path),
    short_name: optStr(o, 'short_name', path) ?? str(o, 'name', path),
    brand: optStr(o, 'brand', path),
    platform: platform(o, 'platform', path),
    socket: optStr(o, 'socket', path),
    specs: specs(o, path),
    notes: optStr(o, 'notes', path),
    spec_conflicts: strArray(o, 'spec_conflicts', path),
    image_url: optStr(o, 'image_url', path),
    image_source_url: optStr(o, 'image_source_url', path),
    image_verified_at: optStr(o, 'image_verified_at', path),
    included_cooler: parseIncludedCooler(o['included_cooler'], `${path}.included_cooler`),
    pair_of: optStr(o, 'pair_of', path),
    kit_ids: optStrArray(o, 'kit_ids', path),
    build_status: optBuildStatus(o, 'build_status', path),
    price_id: optStr(o, 'price_id', path),
    pix_price_id: optStr(o, 'pix_price_id', path),
    store_price_id: optStr(o, 'store_price_id', path),
    store_pix_price_id: optStr(o, 'store_pix_price_id', path),
    price_cents: optNum(o, 'price_cents', path),
    pix_price_cents: optNum(o, 'pix_price_cents', path),
    import_tax_cents: optNum(o, 'import_tax_cents', path),
    price_currency: optCurrency(o, 'price_currency', path),
    price_store: optStr(o, 'price_store', path),
    price_source: optStr(o, 'price_source', path),
    price_url: optStr(o, 'price_url', path),
    price_updated_at: optStr(o, 'price_updated_at', path),
    price_freshness: optFreshness(o, 'price_freshness', path),
    price_in_stock: optBool(o, 'price_in_stock', path),
    price_note: optStr(o, 'price_note', path),
    price_origin: optOrigin(o, 'price_origin', path),
    prices: Array.isArray(o['prices']) ? arr(o, 'prices', path, parsePrice) : [],
  }
}

function parseCatalogInfo(value: unknown, path: string): CatalogInfoOut {
  const o = obj(value, path)
  return {
    state: catalogState(o, 'state', path),
    format_version: optNum(o, 'format_version', path),
    updated_at: optStr(o, 'updated_at', path),
    component_count: num(o, 'component_count', path),
    price_count: num(o, 'price_count', path),
    fresh_price_days: num(o, 'fresh_price_days', path),
    max_price_age_days: num(o, 'max_price_age_days', path),
    explanation: optStr(o, 'explanation', path),
  }
}

function parseKitFields(o: Obj, path: string) {
  return { id: str(o, 'id', path), name: str(o, 'name', path), component_ids: strArray(o, 'component_ids', path), risks: strArray(o, 'risks', path), risk_summary: optStr(o, 'risk_summary', path) }
}

function parseKit(value: unknown, path: string): KitOut {
  const o = obj(value, path)
  return { ...parseKitFields(o, path), price_id: optStr(o, 'price_id', path), prices: arr(o, 'prices', path, parsePrice) }
}

function parseBuildKit(value: unknown, path: string): BuildKitOut | null {
  if (value === undefined || value === null) return null
  const o = obj(value, path)
  return { ...parseKitFields(o, path), offer: parsePrice(o['offer'], `${path}.offer`) }
}

export function parseCatalogResponse(value: unknown): CatalogResponse {
  const path = 'catalog'
  const o = obj(value, path)
  return {
    components: arr(o, 'components', path, parseComponent),
    kits: o['kits'] === undefined ? [] : arr(o, 'kits', path, parseKit),
    catalog: parseCatalogInfo(o['catalog'], `${path}.catalog`),
    explanation: optStr(o, 'explanation', path),
  }
}

function parseRuleCheck(value: unknown, path: string): RuleCheck {
  const o = obj(value, path)
  return {
    rule: str(o, 'rule', path),
    status: compatStatus(o, 'status', path),
    reason: str(o, 'reason', path),
    code: str(o, 'code', path),
  }
}

/** Ausente em backend antigo vale `null`: sem dado, sem aviso. */
function parseUnverifiedLength(value: unknown, path: string): UnverifiedGpuLength | null {
  if (value === null || value === undefined) return null
  const o = obj(value, path)
  const limit = o['max_length_mm']
  return { max_length_mm: limit === null || limit === undefined ? null : num(o, 'max_length_mm', path) }
}

function parseIncludedCooler(value: unknown, path: string): IncludedCooler | null {
  if (value === null || value === undefined) return null
  const o = obj(value, path)
  return {
    name: str(o, 'name', path),
    height_mm: num(o, 'height_mm', path),
    source_url: str(o, 'source_url', path),
    height_source_url: str(o, 'height_source_url', path),
    checked_at: str(o, 'checked_at', path),
  }
}

function parseCpuSupport(value: unknown, path: string): CpuSupport | null {
  if (value === null || value === undefined) return null
  const o = obj(value, path)
  return {
    cpu_id: str(o, 'cpu_id', path),
    status: cpuSupportStatus(o, 'status', path),
    min_bios: optStr(o, 'min_bios', path),
    bios_unlisted: bool(o, 'bios_unlisted', path),
    source: supportSource(o, 'source', path),
    source_url: str(o, 'source_url', path),
    checked_at: str(o, 'checked_at', path),
  }
}

function parseEstimate(value: unknown, path: string): PowerComponentEstimate {
  const o = obj(value, path)
  return {
    component_id: str(o, 'component_id', path),
    component_type: componentType(o, 'component_type', path),
    watts: num(o, 'watts', path),
    basis: powerBasis(o, 'basis', path),
    source: str(o, 'source', path),
  }
}

function parsePowerAssessment(value: unknown, path: string): PowerAssessment {
  const o = obj(value, path)
  return {
    psu_component_id: optStr(o, 'psu_component_id', path),
    psu_watts: optNum(o, 'psu_watts', path),
    adequacy: psuAdequacy(o, 'adequacy', path),
    reason: str(o, 'reason', path),
    code: str(o, 'code', path),
    method: str(o, 'method', path),
    safety_margin_percent: num(o, 'safety_margin_percent', path),
    published_watts: num(o, 'published_watts', path),
    allowance_watts: num(o, 'allowance_watts', path),
    subtotal_watts: num(o, 'subtotal_watts', path),
    safety_margin_watts: num(o, 'safety_margin_watts', path),
    required_watts: num(o, 'required_watts', path),
    gpu_recommended_psu_watts: optNum(o, 'gpu_recommended_psu_watts', path),
    power_data_complete: bool(o, 'power_data_complete', path),
    missing_component_ids: strArray(o, 'missing_component_ids', path),
    estimates: arr(o, 'estimates', path, parseEstimate),
  }
}

function componentTypes(o: Record<string, unknown>, key: string, path: string): ComponentType[] {
  return arr(o, key, path, (entry, itemPath) => componentType({ entry }, 'entry', itemPath))
}

export function parseOptionsResponse(value: unknown): PartOption[] {
  const path = 'options'
  return arr(obj(value, path), 'options', path, (entry, itemPath) => {
    const o = obj(entry, itemPath)
    return {
      component_id: str(o, 'component_id', itemPath),
      fit: o['fit'] === null ? null : compatStatus(o, 'fit', itemPath),
      problems: arr(o, 'problems', itemPath, parseRuleCheck),
      // Backend antigo não informa; sem o dado, só falta o aviso.
      missing_component_types: o['missing_component_types'] === undefined ? [] : componentTypes(o, 'missing_component_types', itemPath),
    }
  })
}

export function parseCheckResponse(value: unknown): MountCheckResponse {
  const path = 'check'
  const o = obj(value, path)
  const psu = o['psu_assessment']
  return {
    compatibility: optCompatStatus(o, 'compatibility', path),
    compatibility_checks: arr(o, 'compatibility_checks', path, parseRuleCheck),
    config: o['config'] === null || o['config'] === undefined ? null : parseBuildConfig(o['config'], `${path}.config`),
    cpu_support: parseCpuSupport(o['cpu_support'], `${path}.cpu_support`),
    gpu_length_unverified: parseUnverifiedLength(o['gpu_length_unverified'], `${path}.gpu_length_unverified`),
    gpu_outpaces_cpu: bool(o, 'gpu_outpaces_cpu', path),
    missing_component_types: componentTypes(o, 'missing_component_types', path),
    psu_assessment: psu === null || psu === undefined ? null : parsePowerAssessment(psu, `${path}.psu_assessment`),
    spec_conflict_component_ids: strArray(o, 'spec_conflict_component_ids', path),
  }
}

export function parseBuildConfig(value: unknown, path = 'config'): BuildConfigOut {
  const o = obj(value, path)
  const gpu = o['gpu']
  const cooler = o['cooler']
  return {
    id: str(o, 'id', path),
    cpu: parseComponent(o['cpu'], `${path}.cpu`),
    motherboard: parseComponent(o['motherboard'], `${path}.motherboard`),
    ram: arr(o, 'ram', path, parseComponent),
    storage: arr(o, 'storage', path, parseComponent),
    gpu: gpu === null || gpu === undefined ? null : parseComponent(gpu, `${path}.gpu`),
    psu: parseComponent(o['psu'], `${path}.psu`),
    cooler: cooler === null || cooler === undefined ? null : parseComponent(cooler, `${path}.cooler`),
    case: parseComponent(o['case'], `${path}.case`),
    compatibility: compatStatus(o, 'compatibility', path),
    compatibility_notes: strArray(o, 'compatibility_notes', path),
    compatibility_checks: arr(o, 'compatibility_checks', path, parseRuleCheck),
    cpu_support: parseCpuSupport(o['cpu_support'], `${path}.cpu_support`),
    gpu_length_unverified: parseUnverifiedLength(o['gpu_length_unverified'], `${path}.gpu_length_unverified`),
    gpu_outpaces_cpu: bool(o, 'gpu_outpaces_cpu', path),
    psu_adequacy: psuAdequacy(o, 'psu_adequacy', path),
    psu_assessment: parsePowerAssessment(o['psu_assessment'], `${path}.psu_assessment`),
    recommendation_status: recommendationStatus(o, 'recommendation_status', path),
    financial_status: financialStatus(o, 'financial_status', path),
    total_price_cents: optNum(o, 'total_price_cents', path),
    known_subtotal_cents: num(o, 'known_subtotal_cents', path),
    currency: currency(o, 'currency', path),
    price_freshness: optFreshness(o, 'price_freshness', path),
    oldest_price_observed_at: optStr(o, 'oldest_price_observed_at', path),
    price_notice: optStr(o, 'price_notice', path),
    missing_price_component_ids: strArray(o, 'missing_price_component_ids', path),
    stale_price_component_ids: strArray(o, 'stale_price_component_ids', path),
    aging_price_component_ids: optStrArray(o, 'aging_price_component_ids', path),
    unavailable_component_ids: optStrArray(o, 'unavailable_component_ids', path),
    availability_unknown_component_ids: optStrArray(o, 'availability_unknown_component_ids', path),
    incomparable_price_component_ids: strArray(o, 'incomparable_price_component_ids', path),
    spec_conflict_component_ids: strArray(o, 'spec_conflict_component_ids', path),
    power_missing_component_ids: strArray(o, 'power_missing_component_ids', path),
    owned_component_ids: optStrArray(o, 'owned_component_ids', path),
    kit: parseBuildKit(o['kit'], `${path}.kit`),
  }
}

function parseReviewReason(value: unknown, path: string): ReviewReasonOut {
  const o = obj(value, path)
  return {
    code: str(o, 'code', path),
    message: str(o, 'message', path),
    rule: optStr(o, 'rule', path),
    component_ids: strArray(o, 'component_ids', path),
  }
}

export function parseReviewCandidate(value: unknown, path = 'candidate'): ReviewCandidateOut {
  const o = obj(value, path)
  return {
    ...parseBuildConfig(value, path),
    review_reasons: arr(o, 'review_reasons', path, parseReviewReason),
  }
}

function parsePageInfo(value: unknown, path: string): PageInfoOut {
  const o = obj(value, path)
  return {
    page: num(o, 'page', path),
    page_size: num(o, 'page_size', path),
    total: num(o, 'total', path),
    total_pages: num(o, 'total_pages', path),
    has_next: bool(o, 'has_next', path),
    next_page: optNum(o, 'next_page', path),
  }
}

function parsePick(value: unknown, path: string): PickOut {
  const o = obj(value, path)
  const safer = o['without_risk'] === null || o['without_risk'] === undefined ? null : obj(o['without_risk'], `${path}.without_risk`)
  return {
    kind: pickKind(o, 'kind', path),
    config: parseBuildConfig(o['config'], `${path}.config`),
    without_risk: safer && { component_ids: strArray(safer, 'component_ids', path), total_price_cents: num(safer, 'total_price_cents', path) },
  }
}

function parseNextUpgrade(value: unknown, path: string): NextUpgradeOut | null {
  if (value === null || value === undefined) return null
  const o = obj(value, path)
  return {
    config: parseBuildConfig(o['config'], `${path}.config`),
    over_budget_cents: num(o, 'over_budget_cents', path),
    improved: arr(o, 'improved', path, (entry, itemPath) => componentType({ entry }, 'entry', itemPath)),
  }
}

function parsePixUpgrade(value: unknown, path: string): PixUpgradeOut | null {
  if (value === null || value === undefined) return null
  const o = obj(value, path)
  const types = (key: string) => arr(o, key, path, (entry, itemPath) => componentType({ entry }, 'entry', itemPath))
  return { config: parseBuildConfig(o['config'], `${path}.config`), improved: types('improved'), reduced: types('reduced') }
}

export function parseRecommendResponse(value: unknown): MountRecommendResponse {
  const path = 'recommend'
  const o = obj(value, path)
  const optConfig = (key: string) => (o[key] === null || o[key] === undefined ? null : parseBuildConfig(o[key], `${path}.${key}`))
  return {
    picks: Array.isArray(o['picks']) ? arr(o, 'picks', path, parsePick) : [],
    cheapest_available: optConfig('cheapest_available'),
    cheapest_within_budget: optConfig('cheapest_within_budget'),
    next_upgrade: parseNextUpgrade(o['next_upgrade'], `${path}.next_upgrade`),
    pix_upgrade: parsePixUpgrade(o['pix_upgrade'], `${path}.pix_upgrade`),
    configs: arr(o, 'configs', path, parseBuildConfig),
    configs_pagination: parsePageInfo(o['configs_pagination'], `${path}.configs_pagination`),
    review_candidates: arr(o, 'review_candidates', path, parseReviewCandidate),
    review_candidates_pagination: parsePageInfo(o['review_candidates_pagination'], `${path}.review_candidates_pagination`),
    limit_reached: o['limit_reached'] === true,
    explanation: optStr(o, 'explanation', path),
  }
}

export function parseApiErrorBody(value: unknown): ApiErrorBody | null {
  try {
    const o = obj(value, 'error')
    return {
      error_code: str(o, 'error_code', 'error'),
      message: str(o, 'message', 'error'),
      details: optStr(o, 'details', 'error'),
    }
  } catch {
    return null
  }
}
