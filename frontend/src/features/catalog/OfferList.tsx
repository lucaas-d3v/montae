import { offerHref } from '../../api/client'
import type { PriceOut } from '../../api/dto'
import { Badge } from '../../components/ui/Badge'
import { ExternalLink } from '../../components/ui/ExternalLink'
import { trackOffer } from '../../lib/analytics'
import { daysSince, formatDateBR, formatDaysAgo } from '../../lib/dates'
import { AFFILIATE_DISCLOSURE } from './affiliate'
import { PRICE_STATE_LABELS, formatMoney, offerPrice, priceStateOf, priceStateText } from './price'
import styles from './OfferList.module.css'

interface OfferListProps {
  offers: readonly PriceOut[]
  category: string
  now?: Date
}

function availability(inStock: boolean | null): string | null {
  if (inStock === true) return 'Disponível quando observado'
  if (inStock === false) return 'Indisponível quando observado'
  return null
}

/** Todas as ofertas registradas; a saída para a loja passa pelo redirecionamento do backend. */
export function OfferList({ offers, category, now }: OfferListProps) {
  if (offers.length === 0) {
    return <p className="text-secondary">Sem preço registrado. Nenhuma oferta deste componente foi coletada para o catálogo.</p>
  }
  return (
    <div>
      <ul className={styles.list}>
        {offers.map((offer, index) => {
          const state = priceStateOf(offerPrice(offer))
          const label = PRICE_STATE_LABELS[state]
          const days = daysSince(offer.last_updated_iso8601, now)
          const stock = availability(offer.in_stock)
          return (
            <li key={`${offer.store}-${index}`} className={styles.offer}>
              <div className={styles.head}>
                <div>
                  <p className={styles.store}>{offer.store}</p>
                  <p className={`${styles.amount} num`}>{formatMoney(offer.price_cents, offer.currency)}</p>
                </div>
                {offer.url ? (
                  <ExternalLink href={offerHref(offer.id)} sponsored variant="button" onClick={() => trackOffer(offer.store, category)} aria-label={`Ver na loja ${offer.store}`}>
                    Ver na loja
                  </ExternalLink>
                ) : null}
              </div>
              <div className="row">
                <Badge tone={label.tone}>{priceStateText(state, offer.last_updated_iso8601)}</Badge>
                {stock ? <Badge tone={offer.in_stock ? 'neutral' : 'error'}>{stock}</Badge> : null}
              </div>
              <p className={styles.meta}>
                Observado em {formatDateBR(offer.last_updated_iso8601)}
                {days !== null ? ` (${formatDaysAgo(days)})` : ''}
              </p>
              {offer.note ? <p className={styles.note}>{offer.note}</p> : null}
              <p className={styles.source}>Fonte: {offer.source}</p>
            </li>
          )
        })}
      </ul>
      <p className={styles.notice}>Ao abrir a loja você sai do Montaê. O preço e a disponibilidade podem ter mudado desde a observação.</p>
      <p className={styles.notice}>{AFFILIATE_DISCLOSURE}</p>
    </div>
  )
}
