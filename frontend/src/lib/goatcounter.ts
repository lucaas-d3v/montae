/** Endereço de contagem do GoatCounter. Sem dependência do navegador: os guias estáticos também usam. */

/** Vazia desliga a contagem; inválida falha o build em vez de perder os números calada. */
export function goatcounterUrl(code: string | undefined): string | null {
  const value = code?.trim() ?? ''
  if (value === '') return null
  if (!/^[a-z0-9][a-z0-9-]{0,49}$/.test(value)) throw new Error(`VITE_GOATCOUNTER deve ser só o código do site no GoatCounter, como montae: ${value}`)
  return `https://${value}.goatcounter.com/count`
}

const CAMPAIGN_KEYS = ['utm_source', 'utm_medium', 'utm_campaign'] as const

export interface Hit {
  /** Caminho da página ou nome do evento. */
  path: string
  event?: boolean
  /** Busca da página: só os nomes de campanha saem daqui. Orçamento e peças ficam. */
  search?: string
  /** Página de onde a pessoa veio: só o domínio sai daqui. */
  referrer?: string
  origin?: string
}

export function hitUrl(base: string, { path, event = false, search = '', referrer = '', origin = '' }: Hit): string {
  const query = new URLSearchParams({ p: path })
  if (event) query.set('e', 'true')
  const source = new URLSearchParams(search)
  const campaign = new URLSearchParams()
  for (const key of CAMPAIGN_KEYS) {
    const value = source.get(key)
    if (value) campaign.set(key, value.slice(0, 60))
  }
  if (campaign.size > 0) query.set('q', campaign.toString())
  const from = URL.canParse(referrer) ? new URL(referrer).origin : ''
  if (from.startsWith('http') && from !== origin) query.set('r', from)
  return `${base}?${query}`
}
