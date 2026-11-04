import type { CatalogResponse } from '../../api/dto'
import { Alert } from '../../components/ui/Alert'
import { formatDateBR, formatDateTimeBR, formatDaysAgo } from '../../lib/dates'
import { summarizePrices } from './price'
import styles from './CatalogFreshness.module.css'

/** De onde vêm os preços (C-02): a origem informada pela API, sem presumir a que falta. */
function originStatement(data: CatalogResponse): string {
  const priced = data.components.filter((component) => component.price_cents !== null)
  const manual = priced.filter((component) => component.price_origin === 'manual').length
  const official = priced.filter((component) => component.price_origin === 'api' || component.price_origin === 'feed').length
  const unknown = priced.length - manual - official
  if (priced.length > 0 && manual === priced.length) {
    return 'Todos os preços são de coleta manual: uma pessoa conferiu cada um na página da loja.'
  }
  if (priced.length > 0 && official === priced.length) {
    return 'Todos os preços vêm de API ou feed oficial das lojas.'
  }
  if (manual > 0 || official > 0) {
    const parts = [
      manual > 0 ? `${manual} de coleta manual` : null,
      official > 0 ? `${official} de API ou feed oficial` : null,
      unknown > 0 ? `${unknown} com origem não informada` : null,
    ].filter((part): part is string => part !== null)
    return `Dos ${priced.length} preços, ${parts.join(', ')}.`
  }
  return 'Preços com origem não informada.'
}

/** Situação real dos preços, calculada da resposta da API; nenhuma data ou contagem fixa. */
export function CatalogFreshness({ data, now }: { data: CatalogResponse; now?: Date }) {
  const summary = summarizePrices(data, now)
  const maxAge = data.catalog.max_price_age_days
  return (
    <div className={styles.block}>
      <dl className={styles.stats}>
        <div>
          <dt>Componentes</dt>
          <dd className="num">{summary.total}</dd>
        </div>
        <div>
          <dt>Com preço registrado</dt>
          <dd className="num">{summary.withPrice}</dd>
        </div>
        <div>
          <dt>Última verificação</dt>
          <dd className="num">
            {summary.newestIso ? `${formatDateBR(summary.newestIso)}${summary.newestDaysAgo !== null ? ` (${formatDaysAgo(summary.newestDaysAgo)})` : ''}` : 'Nenhuma'}
          </dd>
        </div>
        <div>
          <dt>Verificação mais antiga</dt>
          <dd className="num">{summary.oldestIso ? formatDateBR(summary.oldestIso) : 'Nenhuma'}</dd>
        </div>
        <div>
          <dt>Validade para recomendar</dt>
          <dd className="num">{maxAge} dias</dd>
        </div>
      </dl>
      <p className={styles.note}>
        {originStatement(data)} Os preços são registros do catálogo, não cotações em tempo real.
        {data.catalog.updated_at ? ` Catálogo atualizado em ${formatDateTimeBR(data.catalog.updated_at)}.` : ''}
      </p>
      {summary.stale > 0 ? (
        <Alert tone="warning" title={summary.stale === summary.withPrice ? 'Todos os preços estão desatualizados' : summary.stale === 1 ? '1 preço está desatualizado' : `${summary.stale} preços estão desatualizados`} live="none">
          Eles têm mais de {maxAge} dias. Continuam visíveis para consulta, mas o motor não recomenda configurações com preço desatualizado.
        </Alert>
      ) : null}
    </div>
  )
}
