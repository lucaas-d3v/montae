import { readFileSync, readdirSync } from 'node:fs'
import { join } from 'node:path'
import { describe, expect, it } from 'vitest'

/** Verificações sobre os arquivos-fonte: paleta, contraste e tokens em um único lugar. */
const SRC = join(import.meta.dirname, '..', 'src')
const allFiles = readdirSync(SRC, { recursive: true, encoding: 'utf8' }).map((file) => join(SRC, file))
const tokensPath = join(SRC, 'styles', 'tokens.css')
const tokensCss = readFileSync(tokensPath, 'utf8')

function token(name: string): string {
  const match = new RegExp(`--${name}:\\s*(#[0-9a-fA-F]{6})`).exec(tokensCss)
  if (!match?.[1]) throw new Error(`token --${name} não encontrado`)
  return match[1]
}

function luminance(hex: string): number {
  const channels = [1, 3, 5].map((start) => Number.parseInt(hex.slice(start, start + 2), 16) / 255)
  const [r = 0, g = 0, b = 0] = channels.map((value) => (value <= 0.03928 ? value / 12.92 : ((value + 0.055) / 1.055) ** 2.4))
  return 0.2126 * r + 0.7152 * g + 0.0722 * b
}

function contrast(a: string, b: string): number {
  const [hi, lo] = [luminance(a), luminance(b)].sort((x, y) => y - x) as [number, number]
  return (hi + 0.05) / (lo + 0.05)
}

describe('paleta aprovada', () => {
  it.each([
    ['color-bg', '#0F1115'],
    ['color-surface', '#171A21'],
    ['color-border', '#2A2D34'],
    ['color-primary', '#FF6A1F'],
    ['color-text', '#F5F5F5'],
  ])('%s é %s', (name, value) => {
    expect(token(name).toUpperCase()).toBe(value)
  })
})

describe('contraste WCAG 2.2 AA', () => {
  const surfaces = ['color-bg', 'color-surface', 'color-surface-2']
  const texts = ['color-text', 'color-text-secondary', 'color-text-muted', 'color-primary-hover', 'color-success', 'color-warning', 'color-error', 'color-info']

  it.each(surfaces)('texto normal sobre %s tem pelo menos 4,5:1', (surface) => {
    for (const text of texts) {
      expect(contrast(token(text), token(surface)), `${text} sobre ${surface}`).toBeGreaterThanOrEqual(4.5)
    }
  })

  it('texto sobre o cobre tem pelo menos 4,5:1, inclusive em hover', () => {
    expect(contrast(token('color-text-on-primary'), token('color-primary'))).toBeGreaterThanOrEqual(4.5)
    expect(contrast(token('color-text-on-primary'), token('color-primary-hover'))).toBeGreaterThanOrEqual(4.5)
  })

  it('o cobre como indicador de foco e de interface tem pelo menos 3:1', () => {
    for (const surface of surfaces) expect(contrast(token('color-primary'), token(surface))).toBeGreaterThanOrEqual(3)
  })

  it('a borda de campo tem pelo menos 3:1 em toda superfície escura (1.4.11)', () => {
    for (const surface of surfaces) expect(contrast(token('color-border-input'), token(surface)), `borda sobre ${surface}`).toBeGreaterThanOrEqual(3)
  })

  it.each(['paper', 'paper-band'])('as tintas da folha têm pelo menos 4,5:1 sobre %s', (paper) => {
    for (const ink of ['ink', 'ink-soft', 'ink-warning', 'ink-accent']) {
      expect(contrast(token(ink), token(paper)), `${ink} sobre ${paper}`).toBeGreaterThanOrEqual(4.5)
    }
  })

  it('o laranja da marca não serve de texto no papel: por isso existe --ink-accent', () => {
    expect(contrast(token('color-primary'), token('paper-band'))).toBeLessThan(4.5)
  })
})

describe('tokens em um único lugar', () => {
  it('nenhum CSS define cor literal fora de tokens.css', () => {
    const offenders = allFiles
      .filter((file) => file.endsWith('.css') && file !== tokensPath)
      .filter((file) => /:[^;{}]*(#[0-9a-fA-F]{3,8}\b|rgba?\()/.test(readFileSync(file, 'utf8')))
    expect(offenders).toEqual([])
  })

  it('nenhum componente define cor literal', () => {
    const offenders = allFiles
      .filter((file) => file.endsWith('.tsx') && !file.endsWith('.test.tsx') && !file.includes(`${join('src', 'test')}`))
      .filter((file) => /['"`]#[0-9a-fA-F]{3,8}['"`]|rgba?\(/.test(readFileSync(file, 'utf8')))
    expect(offenders).toEqual([])
  })

  it('não há any explícito nem fuga de tipos no código de produção', () => {
    const offenders = allFiles
      .filter((file) => /\.tsx?$/.test(file) && !/\.test\.tsx?$/.test(file) && !file.includes(`${join('src', 'test')}`))
      .filter((file) => /:\s*any\b|<any>|\bas any\b|@ts-ignore|@ts-expect-error/.test(readFileSync(file, 'utf8')))
    expect(offenders).toEqual([])
  })
})
