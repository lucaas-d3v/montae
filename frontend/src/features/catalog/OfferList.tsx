import { offerHref } from '../../api/client'
import type { PriceOut } from '../../api/dto'
import { Badge } from '../../components/ui/Badge'
import { ExternalLink } from '../../components/ui/ExternalLink'
import { daysSince, formatDaysAgo } from '../../lib/dates'
import { AFFILIATE_DISCLOSURE } from './affiliate'
import { PRICE_STATE_LABELS, formatMoney, importText, offerPrice, pixText, priceNotice, priceStateOf, sellerText } from './price'
import { provenanceText } from './provenance'
import styles from './OfferList.module.css'

interface OfferListProps {
  offers: readonly PriceOut[]
  now?: Date
}

function availability(inStock: boolean | null): string | null {
  if (inStock === true) return 'Disponível quando observado'
  if (inStock === false) return 'Indisponível quando observado'
  return null
}

/** Todas as ofertas registradas; a saída para a loja é explícita e a URL é a exata do catálogo. */
export function OfferList({ offers, now }: OfferListProps) {
  if (offers.length === 0) {
    return <p className="text-secondary">Sem preço registrado. Nenhuma oferta deste componente foi coletada para o catálogo.</p>
  }
  return (
    <div>
      <ul className={styles.list}>
        {offers.map((offer, index) => {
          const seen = priceStateOf(offerPrice(offer))
          // O HTML do build não sabe quando será lido: não chama preço nenhum de recente nem conta os dias.
          const state = import.meta.env.SSR && seen === 'registered' ? 'aging' : seen
          const label = PRICE_STATE_LABELS[state]
          const notice = state === 'aging' ? priceNotice(offer.last_updated_iso8601) : null
          const pix = pixText(offer.pix_price_cents, offer.currency)
          const imported = importText(offer.import_tax_cents, offer.currency)
          const days = import.meta.env.SSR ? null : daysSince(offer.last_updated_iso8601, now)
          const stock = availability(offer.in_stock)
          return (
            <li key={`${offer.store}-${index}`} className={styles.offer}>
              <div className={styles.head}>
                <div>
                  <p className={styles.store}>{offer.store}</p>
                  <p className={styles.meta}>{sellerText(offer.sold_by, offer.store)}</p>
                  <p className={`${styles.amount} num`}>{formatMoney(offer.price_cents, offer.currency)}</p>
                  {pix ? <p className={`${styles.meta} num`}>{pix}</p> : null}
                  {imported ? <p className={`${styles.meta} num`}>{imported}. O prazo de entrega costuma ser maior.</p> : null}
                </div>
                {offer.url ? (
                  <ExternalLink href={offerHref(offer.id)} sponsored variant="button" aria-label={`Ver na loja ${offer.store}`}>
                    Ver na loja
                  </ExternalLink>
                ) : null}
              </div>
              <div className="row">
                <Badge tone={label.tone}>{notice ?? label.label}</Badge>
                {stock ? <Badge tone={offer.in_stock ? 'neutral' : 'error'}>{stock}</Badge> : null}
              </div>
              <p className={styles.meta}>
                {provenanceText(offer.origin, offer.last_updated_iso8601)}
                {days !== null ? ` (${formatDaysAgo(days)})` : ''}
              </p>
              {offer.note ? <p className={styles.note}>{offer.note}</p> : null}
              <p className={styles.source}>Fonte: {offer.source}</p>
            </li>
          )
        })}
      </ul>
      <p className={styles.notice}>
        Ao abrir a loja você sai do Montaê. O preço pode ter mudado desde a observação e está sujeito à disponibilidade de estoque. {AFFILIATE_DISCLOSURE}
      </p>
    </div>
  )
}
