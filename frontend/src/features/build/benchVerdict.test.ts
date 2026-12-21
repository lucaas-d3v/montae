import { describe, expect, it } from 'vitest'
import type { RuleCheck } from '../../api/dto'
import { makeCheck, makePsuAssessment } from '../../test/factories'
import { benchVerdict } from './benchVerdict'

const check = (rule: string, status: RuleCheck['status'], code: string): RuleCheck => ({ rule, status, code, reason: code })

describe('benchVerdict', () => {
  it('só dá verde com a montagem completa, compatível e com fonte avaliada', () => {
    const complete = makeCheck({ compatibility: 'confirmed', missing_component_types: [], psu_assessment: makePsuAssessment() })
    expect(benchVerdict(complete).tone).toBe('success')
    expect(benchVerdict({ ...complete, missing_component_types: ['case'], psu_assessment: null }).tone).toBe('info')
    expect(benchVerdict({ ...complete, psu_assessment: makePsuAssessment({ adequacy: 'unknown', code: 'missing_power_data' }) }).tone).toBe('warning')
    expect(benchVerdict({ ...complete, psu_assessment: null }).tone).toBe('warning')
    expect(benchVerdict({ ...complete, spec_conflict_component_ids: ['mb-a'] }).tone).toBe('warning')
    expect(benchVerdict({ ...complete, compatibility: 'unknown' }).tone).toBe('warning')
    expect(benchVerdict({ ...complete, compatibility: null }).tone).toBe('neutral')
  })

  it('mostra a incompatibilidade antes do que falta confirmar, e omite o que está certo', () => {
    const verdict = benchVerdict(
      makeCheck({
        compatibility: 'incompatible',
        compatibility_checks: [
          check('cpu_motherboard', 'confirmed', 'socket_match'),
          check('ram', 'unknown', 'missing_memory_type'),
          check('case', 'incompatible', 'case_form_mismatch'),
        ],
      }),
    )
    expect(verdict).toMatchObject({ tone: 'error', blocking: true })
    expect(verdict.items.map((item) => item.key)).toEqual(['case', 'ram'])
  })

  it('fonte insuficiente é problema mesmo com peças faltando', () => {
    const verdict = benchVerdict(makeCheck({ psu_assessment: makePsuAssessment({ adequacy: 'insufficient', code: 'psu_wattage_insufficient', psu_watts: 100 }) }))
    expect(verdict).toMatchObject({ tone: 'error', blocking: true, title: 'A fonte não atende a estas peças' })
    expect(verdict.items[0]?.text).toContain('100 W')
  })
})
