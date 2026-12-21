import type { ComponentOut } from '../../api/dto'
import { Badge } from '../../components/ui/Badge'
import { PRICE_STATE_LABELS, componentPrice, formatMoney, importText, pixText, priceNotice, priceStateOf } from './price'
import { provenanceInline } from './provenance'
import styles from './PriceTag.module.css'

interface PriceTagProps {
  component: ComponentOut
}

/** Preço em destaque com loja, origem, data da verificação e estado. Sem preço, diz exatamente isso. */
export function PriceTag({ component }: PriceTagProps) {
  const price = componentPrice(component)
  if (!price) {
    return (
      <div className={styles.tag}>
        <p className={styles.none}>Sem preço registrado.</p>
      </div>
    )
  }
  const state = priceStateOf(price)
  const stateLabel = PRICE_STATE_LABELS[state]
  const pix = pixText(price.pixCents, price.currency)
  const imported = importText(component.import_tax_cents, price.currency)
  const notice = state === 'aging' ? priceNotice(price.observedIso) : null
  return (
    <div className={styles.tag}>
      <p className={`${styles.amount} num`}>{formatMoney(price.cents, price.currency)}</p>
      {pix ? <p className={`${styles.pix} num`}>{pix}</p> : null}
      {imported ? <p className={`${styles.pix} num`}>{imported}</p> : null}
      <p className={styles.meta}>
        {price.store ? <span>{price.store}</span> : null}
        <span>
          {price.store ? ' · ' : ''}
          {provenanceInline(component.price_origin, price.observedIso)}
        </span>
      </p>
      <Badge tone={stateLabel.tone}>{notice ?? stateLabel.label}</Badge>
    </div>
  )
}
