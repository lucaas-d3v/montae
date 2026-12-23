import type { ComponentOut } from '../../api/dto'
import { formatDateBR } from '../../lib/dates'
import { Badge } from '../../components/ui/Badge'
import { PRICE_STATE_LABELS, componentPrice, formatMoney, importText, pixText, priceNotice, priceStateOf } from './price'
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
        <p className={styles.none}>{component.kit_ids.length === 0 ? 'Sem preço registrado.' : component.build_status === 'unavailable' ? 'Vendida só em kit, sem oferta agora.' : 'Vendida só em kit.'}</p>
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
      {/* O HTML do build pode ser lido semanas depois: lá, todo preço leva a data. */}
      {price.store ? <p className={styles.meta}>{price.store}{import.meta.env.SSR ? `, visto em ${formatDateBR(price.observedIso)}` : ''}</p> : null}
      {state === 'registered' ? null : <Badge tone={stateLabel.tone}>{notice ?? stateLabel.label}</Badge>}
    </div>
  )
}
