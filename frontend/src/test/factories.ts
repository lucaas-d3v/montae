import type { ComponentOut } from '../api/dto'

export function makeComponent(overrides: Partial<ComponentOut> = {}): ComponentOut {
  return {
    id: 'componente-teste',
    component_type: 'cpu',
    name: 'Componente de teste',
    brand: 'Marca',
    platform: 'unknown',
    socket: null,
    specs: { cores: '4' },
    notes: null,
    spec_conflicts: [],
    image_url: null,
    image_source_url: null,
    image_verified_at: null,
    price_cents: null,
    price_currency: null,
    price_store: null,
    price_source: null,
    price_url: null,
    price_updated_at: null,
    price_in_stock: null,
    price_note: null,
    price_freshness: null,
    prices: [],
    ...overrides,
  }
}
