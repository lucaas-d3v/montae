import type { ComponentOut, MountCheckResponse, PowerAssessment } from '../api/dto'

export function makeComponent(given: Partial<ComponentOut> = {}): ComponentOut {
  const overrides = given.name && !given.short_name ? { ...given, short_name: given.name } : given
  return {
    id: 'componente-teste',
    component_type: 'cpu',
    name: 'Componente de teste',
    short_name: 'Componente de teste',
    brand: 'Marca',
    platform: 'unknown',
    socket: null,
    specs: { cores: '4' },
    notes: null,
    spec_conflicts: [],
    image_url: null,
    image_source_url: null,
    image_verified_at: null,
    included_cooler: null,
    price_id: null,
    pair_of: null,
    kit_ids: [],
    build_status: null,
    pix_price_id: null,
    store_price_id: null,
    store_pix_price_id: null,
    price_cents: null,
    pix_price_cents: null,
    import_tax_cents: null,
    price_currency: null,
    price_store: null,
    price_source: null,
    price_url: null,
    price_updated_at: null,
    price_freshness: null,
    price_in_stock: null,
    price_note: null,
    price_origin: null,
    prices: [],
    ...overrides,
  }
}

/** Sem mudanças, a resposta real para uma única peça: nada a comparar. */
export function makeCheck(overrides: Partial<MountCheckResponse> = {}): MountCheckResponse {
  return {
    compatibility: null,
    compatibility_checks: [],
    config: null,
    cpu_support: null,
    gpu_length_unverified: null,
    gpu_outpaces_cpu: false,
    missing_component_types: ['motherboard', 'ram', 'storage', 'gpu', 'cooler', 'case', 'psu'],
    psu_assessment: null,
    spec_conflict_component_ids: [],
    ...overrides,
  }
}

export function makePsuAssessment(overrides: Partial<PowerAssessment> = {}): PowerAssessment {
  return {
    psu_component_id: 'psu-a',
    psu_watts: 500,
    adequacy: 'adequate_by_model',
    reason: 'psu wattage 500 W meets the required 267 W (205 W estimate + 30% headroom)',
    code: 'psu_wattage_sufficient',
    method: 'psu-v2',
    safety_margin_percent: 30,
    published_watts: 155,
    allowance_watts: 50,
    subtotal_watts: 205,
    safety_margin_watts: 62,
    required_watts: 267,
    gpu_recommended_psu_watts: null,
    power_data_complete: true,
    missing_component_ids: [],
    estimates: [],
    ...overrides,
  }
}
