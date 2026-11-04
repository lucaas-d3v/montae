import type { OfferOrigin } from '../../api/dto'
import { formatDateBR } from '../../lib/dates'

/**
 * Origem do preço, como a API informa. Hoje todo preço é de coleta manual: uma pessoa conferiu a página
 * da loja. É a exceção temporária autorizada pela decisão C-02, que exige mostrar a origem e a data da
 * última verificação sempre que o preço aparece. API e feed oficiais entram com a primeira integração.
 */
export const ORIGIN_LABELS: Record<OfferOrigin, string> = {
  manual: 'Coleta manual',
  api: 'API oficial da loja',
  feed: 'Feed oficial da loja',
}

const UNKNOWN_ORIGIN = 'Origem não informada'

function originLabel(origin: OfferOrigin | null): string {
  return origin ? ORIGIN_LABELS[origin] : UNKNOWN_ORIGIN
}

/** "Coleta manual · verificado em 01/11/2026", para uma linha própria. */
export function provenanceText(origin: OfferOrigin | null, verifiedIso: string | null): string {
  const label = originLabel(origin)
  return verifiedIso ? `${label} · verificado em ${formatDateBR(verifiedIso)}` : label
}

/** "coleta manual, verificado em 01/11/2026", para continuar a linha de preço e loja. */
export function provenanceInline(origin: OfferOrigin | null, verifiedIso: string | null): string {
  const label = originLabel(origin).toLowerCase()
  return verifiedIso ? `${label}, verificado em ${formatDateBR(verifiedIso)}` : label
}
