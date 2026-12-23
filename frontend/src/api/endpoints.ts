import { DEFAULT_BUYING, type Buying } from '../lib/url'
import { request } from './client'
import { PAGE_SIZE_DEFAULT, type CatalogResponse, type ComponentType, type HealthResponse, type MountCheckResponse, type MountRecommendRequest, type MountRecommendResponse, type PartOption } from './dto'
import { parseCatalogResponse, parseCheckResponse, parseOptionsResponse, parseHealth, parseRecommendResponse } from './guards'

/** No plano gratuito o servidor dorme e leva cerca de um minuto para voltar. */
const WAKE_TIMEOUT_MS = 90_000

export const PATHS = {
  health: '/health',
  catalog: '/api/v1/catalog/components',
  recommend: '/api/v1/mount/recommend',
  check: '/api/v1/mount/check',
  options: '/api/v1/mount/options',
} as const

export function getHealth(signal?: AbortSignal): Promise<HealthResponse> {
  return request(PATHS.health, parseHealth, { signal, timeoutMs: WAKE_TIMEOUT_MS })
}

export function getCatalog(signal?: AbortSignal): Promise<CatalogResponse> {
  return request(PATHS.catalog, parseCatalogResponse, { signal, timeoutMs: WAKE_TIMEOUT_MS })
}

/** Só o que foge do padrão vai no pedido. */
function buyingBody(buying: Buying): Pick<MountRecommendRequest, 'pay_with_pix' | 'store_sold_only'> {
  return { ...(buying.pix ? { pay_with_pix: true } : {}), ...(buying.safe ? { store_sold_only: true } : {}) }
}

/** Avalia só as peças enviadas, uma por categoria. As que a pessoa já tem ficam fora do total. */
export function postCheck(componentIds: readonly string[], ownedIds: readonly string[], buying: Buying = DEFAULT_BUYING, signal?: AbortSignal): Promise<MountCheckResponse> {
  const body = { component_ids: componentIds, ...(ownedIds.length > 0 ? { owned_component_ids: ownedIds } : {}), ...buyingBody(buying) }
  return request(PATHS.check, parseCheckResponse, { method: 'POST', body, signal, timeoutMs: 15_000 })
}

/** Como cada peça da categoria combina com as da bancada. */
export function postOptions(componentIds: readonly string[], componentType: ComponentType, signal?: AbortSignal): Promise<PartOption[]> {
  return request(PATHS.options, parseOptionsResponse, { method: 'POST', body: { component_ids: componentIds, component_type: componentType }, signal, timeoutMs: 15_000 })
}

export interface RecommendParams {
  budgetCents: number
  configPage?: number
  configPageSize?: number
  reviewPage?: number
  reviewPageSize?: number
  /** Peças fixadas (enviado só quando não vazio). */
  mustUseExisting?: string[]
  /** Peças que a pessoa já tem (enviado só quando não vazio; custam zero). */
  ownedComponentIds?: string[]
  buying?: Buying
}

export function recommendKey(params: RecommendParams): string {
  return [
    params.budgetCents,
    params.configPage ?? 1,
    params.configPageSize ?? PAGE_SIZE_DEFAULT,
    params.reviewPage ?? 1,
    params.reviewPageSize ?? PAGE_SIZE_DEFAULT,
    (params.mustUseExisting ?? []).join(','),
    (params.ownedComponentIds ?? []).join(','),
    params.buying?.pix ? 'pix' : '',
    params.buying?.safe ? 'seguro' : '',
    params.buying?.work ? 'trabalho' : '',
  ].join('|')
}

export function postRecommend(params: RecommendParams, signal?: AbortSignal): Promise<MountRecommendResponse> {
  const body: MountRecommendRequest = { budget_cents: params.budgetCents, ...buyingBody(params.buying ?? DEFAULT_BUYING) }
  if (params.buying?.work) body.usage = 'work'
  if (params.mustUseExisting && params.mustUseExisting.length > 0) body.must_use_existing = params.mustUseExisting
  if (params.ownedComponentIds && params.ownedComponentIds.length > 0) body.owned_component_ids = params.ownedComponentIds
  return request(PATHS.recommend, parseRecommendResponse, {
    method: 'POST',
    body,
    query: {
      config_page: params.configPage,
      config_page_size: params.configPageSize,
      review_page: params.reviewPage,
      review_page_size: params.reviewPageSize,
    },
    signal,
    timeoutMs: WAKE_TIMEOUT_MS,
  })
}
