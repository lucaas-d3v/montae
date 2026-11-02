import { describe, expect, it } from 'vitest'
import catalog from '../test/fixtures/catalog.json'
import catalogUnavailable from '../test/fixtures/catalog-unavailable.json'
import errorNoConfig from '../test/fixtures/error-no-config-match.json'
import health from '../test/fixtures/health.json'
import recommend from '../test/fixtures/recommend-300000.json'
import reviewOnly from '../test/fixtures/recommend-100000-review-only.json'
import { GuardError, parseApiErrorBody, parseCatalogResponse, parseHealth, parseRecommendResponse } from './guards'

function clone<T>(value: T): T {
  return JSON.parse(JSON.stringify(value)) as T
}

describe('fixtures capturadas do backend real passam nas guardas', () => {
  it('saúde', () => {
    expect(parseHealth(health)).toEqual({ status: 'ok' })
  })

  it('catálogo carregado', () => {
    const parsed = parseCatalogResponse(catalog)
    expect(parsed.catalog.state).toBe('loaded')
    expect(parsed.components).toHaveLength(parsed.catalog.component_count)
    const priced = parsed.components.filter((component) => component.prices.length > 0)
    expect(priced.length).toBeGreaterThan(0)
    expect(priced[0]?.prices[0]?.url).toMatch(/^https:\/\//)
  })

  it('catálogo indisponível', () => {
    const parsed = parseCatalogResponse(catalogUnavailable)
    expect(parsed.catalog.state).toBe('unavailable')
    expect(parsed.components).toEqual([])
    expect(parsed.explanation).toBeTruthy()
  })

  it('recomendação com configurações', () => {
    const parsed = parseRecommendResponse(recommend)
    expect(parsed.configs.length).toBeGreaterThan(0)
    expect(parsed.configs[0]?.recommendation_status).toBe('recommended')
    expect(parsed.configs[0]?.psu_assessment.estimates.length).toBeGreaterThan(0)
    expect(parsed.configs_pagination.total).toBeGreaterThanOrEqual(parsed.configs.length)
    expect(parsed.explanation).toBeNull()
  })

  it('recomendação só com candidatos em revisão', () => {
    const parsed = parseRecommendResponse(reviewOnly)
    expect(parsed.configs).toEqual([])
    expect(parsed.review_candidates[0]?.review_reasons.length).toBeGreaterThan(0)
    expect(parsed.explanation).toBeTruthy()
  })

  it('corpo de erro', () => {
    expect(parseApiErrorBody(errorNoConfig)?.error_code).toBe('NO_CONFIG_MATCH')
  })
})

describe('respostas fora do contrato viram erro controlado', () => {
  it('campo obrigatório ausente', () => {
    const broken = clone(recommend) as Record<string, unknown>
    delete broken['configs_pagination']
    expect(() => parseRecommendResponse(broken)).toThrow(GuardError)
  })

  it('aponta o caminho do campo', () => {
    const broken = clone(recommend)
    ;(broken.configs[0] as unknown as Record<string, unknown>)['total_price_cents'] = 'caro'
    expect(() => parseRecommendResponse(broken)).toThrow(/configs\[0\]\.total_price_cents/)
  })

  it('enum desconhecido', () => {
    const broken = clone(recommend)
    ;(broken.configs[0] as unknown as Record<string, unknown>)['compatibility'] = 'talvez'
    expect(() => parseRecommendResponse(broken)).toThrow(/compatibility/)

    const brokenCatalog = clone(catalog)
    ;(brokenCatalog.components[0] as unknown as Record<string, unknown>)['component_type'] = 'monitor'
    expect(() => parseCatalogResponse(brokenCatalog)).toThrow(/component_type/)
  })

  it('tipos errados de especificação e de lista', () => {
    const broken = clone(catalog)
    ;(broken.components[0] as unknown as { specs: Record<string, unknown> }).specs['cores'] = 12
    expect(() => parseCatalogResponse(broken)).toThrow(/specs\.cores/)
    expect(() => parseCatalogResponse({ components: 'nada' })).toThrow(GuardError)
    expect(() => parseCatalogResponse(null)).toThrow(GuardError)
  })

  it('campos extras são ignorados', () => {
    const withExtra = { ...clone(health), novo: 1 }
    expect(parseHealth(withExtra)).toEqual({ status: 'ok' })
  })

  it('corpo de erro fora do formato vira null', () => {
    expect(parseApiErrorBody({ detail: 'formato antigo' })).toBeNull()
    expect(parseApiErrorBody('texto')).toBeNull()
  })
})

describe('disponibilidade das ofertas', () => {
  const config = () => clone(recommend) as { configs: Array<Record<string, unknown>> }

  it('lê as listas enviadas pelo backend', () => {
    const raw = config()
    const first = raw.configs[0] as Record<string, unknown>
    first['unavailable_component_ids'] = ['cpu-a']
    first['availability_unknown_component_ids'] = ['ram-b']
    const parsed = parseRecommendResponse(raw).configs[0]
    expect(parsed?.unavailable_component_ids).toEqual(['cpu-a'])
    expect(parsed?.availability_unknown_component_ids).toEqual(['ram-b'])
  })

  it('assume listas vazias quando o backend de rollback não envia os campos', () => {
    const raw = config()
    const first = raw.configs[0] as Record<string, unknown>
    delete first['unavailable_component_ids']
    delete first['availability_unknown_component_ids']
    const parsed = parseRecommendResponse(raw).configs[0]
    expect(parsed?.unavailable_component_ids).toEqual([])
    expect(parsed?.availability_unknown_component_ids).toEqual([])
  })

  it('recusa um valor que não é lista', () => {
    const raw = config()
    ;(raw.configs[0] as Record<string, unknown>)['unavailable_component_ids'] = 'cpu-a'
    expect(() => parseRecommendResponse(raw)).toThrow(GuardError)
  })
})

describe('origem das ofertas (C-02)', () => {
  type RawCatalog = { components: Array<Record<string, unknown> & { prices: Array<Record<string, unknown>> }> }
  const withPrice = () => {
    const raw = clone(catalog) as unknown as RawCatalog
    const index = raw.components.findIndex((component) => component.prices.length > 0)
    return { raw, component: raw.components[index] as RawCatalog['components'][number], index }
  }

  it('lê a origem manual da oferta e do preço em destaque', () => {
    const { raw, component, index } = withPrice()
    component['price_origin'] = 'manual'
    ;(component.prices[0] as Record<string, unknown>)['origin'] = 'manual'
    const parsed = parseCatalogResponse(raw).components[index]
    expect(parsed?.price_origin).toBe('manual')
    expect(parsed?.prices[0]?.origin).toBe('manual')
  })

  it('trata a ausência como origem desconhecida, para o backend de rollback', () => {
    const { raw, component, index } = withPrice()
    delete component['price_origin']
    delete (component.prices[0] as Record<string, unknown>)['origin']
    const parsed = parseCatalogResponse(raw).components[index]
    expect(parsed?.price_origin).toBeNull()
    expect(parsed?.prices[0]?.origin).toBeNull()
  })

  it('recusa uma origem fora do contrato', () => {
    const { raw, component } = withPrice()
    ;(component.prices[0] as Record<string, unknown>)['origin'] = 'scraping'
    expect(() => parseCatalogResponse(raw)).toThrow(GuardError)
  })
})
