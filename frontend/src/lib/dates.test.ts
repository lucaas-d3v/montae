import { describe, expect, it } from 'vitest'
import { daysSince, formatDateBR, formatDateTimeBR, formatDayMonthBR, formatDaysAgo, parseIsoDate } from './dates'

describe('datas', () => {
  it('formata no fuso de São Paulo', () => {
    expect(formatDateBR('2026-10-25T16:47:22Z')).toBe('25/10/2026')
    expect(formatDateBR('2026-10-25T01:00:00Z')).toBe('24/10/2026')
    expect(formatDayMonthBR('2026-12-21T02:59:59Z')).toBe('20/12')
    expect(formatDayMonthBR('2026-12-21T03:00:00Z')).toBe('21/12')
    expect(formatDateTimeBR('2026-10-25T20:00:00Z')).toContain('25/10/2026')
  })

  it('devolve o texto original quando não interpreta', () => {
    expect(formatDateBR('ontem')).toBe('ontem')
    expect(formatDateBR(null)).toBe('')
    expect(parseIsoDate('ontem')).toBeNull()
  })

  it('conta dias inteiros', () => {
    const now = new Date('2026-10-31T12:00:00Z')
    expect(daysSince('2026-10-25T12:00:00Z', now)).toBe(6)
    expect(daysSince('2026-10-31T11:00:00Z', now)).toBe(0)
    expect(daysSince(null, now)).toBeNull()
  })

  it('descreve em português', () => {
    expect(formatDaysAgo(0)).toBe('hoje')
    expect(formatDaysAgo(1)).toBe('há 1 dia')
    expect(formatDaysAgo(6)).toBe('há 6 dias')
  })
})
