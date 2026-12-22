import { describe, expect, it } from 'vitest'
import { CATALOG_STATES, COMPAT_STATUSES, COMPONENT_TYPES, FINANCIAL_STATUSES, PLATFORMS, POWER_VALUE_BASES, PSU_ADEQUACIES, RECOMMENDATION_STATUSES } from '../api/dto'
import catalogFixture from '../test/fixtures/catalog.json'
import {
  BASIS_LABELS,
  CATALOG_STATE_LABELS,
  CATEGORY_LABELS,
  CATEGORY_PLURAL,
  CHECK_CODE_TEXT,
  COMPAT_LABELS,
  FINANCIAL_LABELS,
  PLATFORM_LABELS,
  PSU_LABELS,
  RECOMMENDATION_LABELS,
  REVIEW_REASON_LABELS,
  checkText,
  reviewReasonLabel,
  ruleLabel,
  specLabel,
  specValue,
} from './labels'

describe('todo valor do contrato tem rótulo em texto', () => {
  it('estados de compatibilidade, fonte, finanças, recomendação e catálogo', () => {
    for (const value of COMPAT_STATUSES) expect(COMPAT_LABELS[value].label).toBeTruthy()
    for (const value of PSU_ADEQUACIES) expect(PSU_LABELS[value].label).toBeTruthy()
    for (const value of FINANCIAL_STATUSES) expect(FINANCIAL_LABELS[value].label).toBeTruthy()
    for (const value of RECOMMENDATION_STATUSES) expect(RECOMMENDATION_LABELS[value].label).toBeTruthy()
    for (const value of CATALOG_STATES) expect(CATALOG_STATE_LABELS[value].label).toBeTruthy()
    for (const value of POWER_VALUE_BASES) expect(BASIS_LABELS[value]).toBeTruthy()
    for (const value of PLATFORMS) expect(PLATFORM_LABELS[value]).toBeTruthy()
    for (const value of COMPONENT_TYPES) {
      expect(CATEGORY_LABELS[value]).toBeTruthy()
      expect(CATEGORY_PLURAL[value]).toBeTruthy()
    }
  })

  it('usa os textos aprovados', () => {
    expect(COMPAT_LABELS.confirmed.label).toBe('Compatibilidade confirmada')
    expect(COMPAT_LABELS.unknown.label).toBe('Compatibilidade não confirmada')
    expect(PSU_LABELS.adequate_by_model.label).toBe('Fonte adequada pela estimativa')
    expect(PSU_LABELS.confirmed.label).toBe('Fonte confirmada')
    expect(PSU_LABELS.unknown.label).toBe('Fonte não avaliada')
    expect(PSU_LABELS.insufficient.label).toBe('Fonte insuficiente')
    expect(FINANCIAL_LABELS.within_budget.label).toBe('Dentro do orçamento')
    expect(FINANCIAL_LABELS.over_budget.label).toBe('Acima do orçamento')
    expect(FINANCIAL_LABELS.indeterminate.label).toBe('Custo indeterminado')
  })

  it('cada motivo de revisão documentado tem título', () => {
    for (const code of ['compatibility_unknown', 'psu_unknown', 'psu_insufficient', 'over_budget', 'cost_indeterminate', 'stale_price', 'incomparable_price', 'spec_conflict', 'not_recommended']) {
      expect(REVIEW_REASON_LABELS[code]).toBeDefined()
    }
  })
})

describe('honestidade dos estados', () => {
  it('desconhecido nunca é verde', () => {
    expect(COMPAT_LABELS.unknown.tone).not.toBe('success')
    expect(PSU_LABELS.unknown.tone).not.toBe('success')
    expect(FINANCIAL_LABELS.indeterminate.tone).not.toBe('success')
  })

  it('estimativa tem ícone próprio, distinto de confirmado', () => {
    expect(PSU_LABELS.adequate_by_model.icon).not.toBe(PSU_LABELS.confirmed.icon)
    expect(PSU_LABELS.adequate_by_model.description).toContain('estimativa')
  })
})

describe('fallbacks', () => {
  it('código desconhecido não some', () => {
    expect(reviewReasonLabel('novo_codigo').title).toBe('novo_codigo')
    expect(ruleLabel('nova_regra')).toBe('nova_regra')
    expect(ruleLabel(null)).toBe('Geral')
    expect(checkText('novo', 'texto da api')).toBe('texto da api')
    expect(checkText('cpu_supported', 'cpu is in the board support list')).toBe(CHECK_CODE_TEXT['cpu_supported'])
  })

  it('especificações têm rótulo e unidade', () => {
    expect(specLabel('tdp_watts')).toBe('TDP')
    expect(specLabel('nova_chave')).toBe('Nova chave')
    expect(specValue('tdp_watts', '105')).toBe('105 W')
    expect(specValue('base_clock_ghz', '2.2')).toBe('2,2 GHz')
    expect(specValue('integrated_graphics', 'no')).toBe('Não')
    expect(specValue('interface', 'PCIe 3.0 x16')).toBe('PCIe 3.0 x16')
  })
})

describe('motivos de disponibilidade', () => {
  it('têm título próprio em português', () => {
    expect(reviewReasonLabel('unavailable_offer').title).toBe('Oferta indisponível')
    expect(reviewReasonLabel('availability_unknown').title).toBe('Disponibilidade não informada')
  })
})

describe('fichas do catálogo', () => {
  it('toda especificação ativa tem rótulo em português', () => {
    const keys = new Set(catalogFixture.components.flatMap((component) => Object.keys(component.specs)))
    // Sem rótulo, a tela mostraria a chave em inglês, como "Max gpu length mm".
    const raw = [...keys].filter((key) => key.includes('_') && specLabel(key) === key.replace(/_/g, ' ').replace(/^\w/, (c) => c.toUpperCase()))
    expect(raw).toEqual([])
  })
})
