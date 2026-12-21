const DAY_MS = 86_400_000

const dateFormatter = new Intl.DateTimeFormat('pt-BR', {
  day: '2-digit',
  month: '2-digit',
  year: 'numeric',
  timeZone: 'America/Sao_Paulo',
})

const dayMonthFormatter = new Intl.DateTimeFormat('pt-BR', {
  day: '2-digit',
  month: '2-digit',
  timeZone: 'America/Sao_Paulo',
})

const dateTimeFormatter = new Intl.DateTimeFormat('pt-BR', {
  day: '2-digit',
  month: '2-digit',
  year: 'numeric',
  hour: '2-digit',
  minute: '2-digit',
  timeZone: 'America/Sao_Paulo',
})

export function parseIsoDate(iso: string | null | undefined): Date | null {
  if (!iso) return null
  const date = new Date(iso)
  return Number.isNaN(date.getTime()) ? null : date
}

/** "25/10/2026" ou o texto original quando a data não é interpretável. */
export function formatDateBR(iso: string | null | undefined): string {
  const date = parseIsoDate(iso)
  return date ? dateFormatter.format(date) : (iso ?? '')
}

/** "25/10" no horário de Brasília, ou o texto original quando a data não é interpretável. */
export function formatDayMonthBR(iso: string | null | undefined): string {
  const date = parseIsoDate(iso)
  return date ? dayMonthFormatter.format(date) : (iso ?? '')
}

export function formatDateTimeBR(iso: string | null | undefined): string {
  const date = parseIsoDate(iso)
  return date ? dateTimeFormatter.format(date) : (iso ?? '')
}

/** Dias inteiros decorridos desde `iso` até `now`; `null` se a data não for interpretável. */
export function daysSince(iso: string | null | undefined, now: Date = new Date()): number | null {
  const date = parseIsoDate(iso)
  if (!date) return null
  return Math.floor((now.getTime() - date.getTime()) / DAY_MS)
}

export function formatDaysAgo(days: number): string {
  if (days <= 0) return 'hoje'
  if (days === 1) return 'há 1 dia'
  return `há ${days} dias`
}
