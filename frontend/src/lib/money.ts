/** Dinheiro sempre em centavos inteiros. Nenhuma conta usa ponto flutuante. */

const BRL_INTEGER_GROUPS = /\B(?=(\d{3})+(?!\d))/g

export function formatBRL(cents: number): string {
  if (!Number.isInteger(cents)) {
    throw new TypeError(`formatBRL espera centavos inteiros, recebeu ${String(cents)}`)
  }
  const negative = cents < 0
  const abs = Math.abs(cents)
  const reais = Math.floor(abs / 100).toString().replace(BRL_INTEGER_GROUPS, '.')
  const centavos = (abs % 100).toString().padStart(2, '0')
  return `${negative ? '-' : ''}R$ ${reais},${centavos}`
}

/** Diferença assinada, com sinal explícito ("+R$ 10,00" / "-R$ 10,00"). */
export function formatSignedBRL(cents: number): string {
  if (cents === 0) return formatBRL(0)
  return `${cents > 0 ? '+' : '-'}${formatBRL(Math.abs(cents))}`
}

/**
 * Converte texto digitado no padrão brasileiro para centavos inteiros.
 * Aceita "3000", "3.000", "3.000,00", "R$ 3.000,00", "3000,5" e "1500.50".
 * Retorna `null` quando o texto não representa um valor não negativo.
 */
export function parseBRLInput(raw: string): number | null {
  let text = raw.trim().replace(/^r\$\s*/i, '').replace(/\s+/g, '')
  if (text === '') return null
  if (!/^[0-9.,]+$/.test(text)) return null

  let integerPart: string
  let fractionPart = ''
  const lastComma = text.lastIndexOf(',')
  if (lastComma >= 0) {
    integerPart = text.slice(0, lastComma).replace(/\./g, '')
    fractionPart = text.slice(lastComma + 1)
    if (fractionPart.includes(',') || fractionPart.includes('.')) return null
  } else {
    const dots = text.split('.')
    if (dots.length === 1) {
      integerPart = text
    } else {
      const tail = dots[dots.length - 1] ?? ''
      const groupsAreThousands = dots.slice(1).every((group) => group.length === 3)
      if (groupsAreThousands) {
        integerPart = dots.join('')
      } else if (dots.length === 2 && tail.length > 0 && tail.length <= 2) {
        // "1500.50" ou "3.5": um único ponto seguido de 1–2 dígitos é separador decimal.
        integerPart = dots[0] ?? ''
        fractionPart = tail
      } else {
        return null
      }
    }
    text = integerPart
  }

  if (integerPart === '') integerPart = '0'
  if (!/^\d+$/.test(integerPart)) return null
  if (fractionPart !== '' && !/^\d{1,2}$/.test(fractionPart)) return null

  const cents = Number.parseInt(integerPart, 10) * 100 + Number.parseInt((fractionPart || '0').padEnd(2, '0'), 10)
  if (!Number.isSafeInteger(cents)) return null
  return cents
}

/** Acima disso o valor quase certamente é erro de digitação: nenhum PC do catálogo chega perto. */
export const MAX_BUDGET_CENTS = 100_000_000

export function isPlausibleBudget(cents: number): boolean {
  return cents > 0 && cents <= MAX_BUDGET_CENTS
}

/** Soma segura de centavos; lança em overflow em vez de arredondar. */
export function sumCents(values: readonly number[]): number {
  let total = 0
  for (const value of values) {
    if (!Number.isInteger(value)) throw new TypeError('sumCents espera inteiros')
    total += value
    if (!Number.isSafeInteger(total)) throw new RangeError('soma de centavos fora da faixa segura')
  }
  return total
}
