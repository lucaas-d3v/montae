import type { CatalogResponse } from '../../api/dto'
import { Alert } from '../../components/ui/Alert'
import { formatDateBR } from '../../lib/dates'
import { summarizePrices } from './price'
import styles from './CatalogFreshness.module.css'

/** Situação real dos preços, calculada da resposta da API; nenhuma data ou contagem fixa. */
export function CatalogFreshness({ data, now }: { data: CatalogResponse; now?: Date }) {
  const summary = summarizePrices(data, now)
  const maxAge = data.catalog.max_price_age_days
  return (
    <div className={styles.block}>
      <p className={styles.note}>
        {summary.oldestIso ? `Preços vistos nas lojas ${summary.newestIso && formatDateBR(summary.newestIso) !== formatDateBR(summary.oldestIso) ? `entre ${formatDateBR(summary.oldestIso)} e ${formatDateBR(summary.newestIso)}` : `em ${formatDateBR(summary.oldestIso)}`}. Confira antes de comprar.` : 'Nenhuma peça tem preço no momento.'}
      </p>
      {summary.aging > 0 && !import.meta.env.SSR ? (
        <Alert tone="info" title={summary.aging === 1 ? '1 preço está com aviso para conferir na loja' : `${summary.aging} preços estão com aviso para conferir na loja`} live="none">
          Eles passaram de {data.catalog.fresh_price_days} dias, mas ainda estão dentro da janela de {maxAge} dias e podem ser recomendados com aviso.
        </Alert>
      ) : null}
      {summary.stale > 0 ? (
        <Alert tone="warning" title={summary.stale === summary.withPrice ? 'Todos os preços estão desatualizados' : summary.stale === 1 ? '1 preço está desatualizado' : `${summary.stale} preços estão desatualizados`} live="none">
          Eles têm mais de {maxAge} dias. Continuam visíveis para consulta, mas não entram nas recomendações.
        </Alert>
      ) : null}
    </div>
  )
}
