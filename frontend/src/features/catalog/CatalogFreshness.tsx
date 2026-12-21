import type { CatalogResponse } from '../../api/dto'
import { Alert } from '../../components/ui/Alert'
import { formatDateBR, formatDateTimeBR, formatDaysAgo } from '../../lib/dates'
import { summarizePrices } from './price'
import styles from './CatalogFreshness.module.css'

/** De onde vêm os preços (C-02): a origem informada pela API, sem presumir a que falta. */
function originStatement(data: CatalogResponse): string {
  const priced = data.components.filter((component) => component.price_cents !== null)
  const manual = priced.filter((component) => component.price_origin === 'manual').length
  if (priced.length > 0 && manual === priced.length) {
    return 'Todos os preços são de coleta manual: cada um foi lido na página do produto na loja, na data indicada.'
  }
  if (manual > 0) {
    return `${manual} de ${priced.length} preços são de coleta manual; os demais vêm da API da loja ou não têm origem informada.`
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
      {summary.aging > 0 ? (
        <Alert tone="info" title={summary.aging === 1 ? '1 preço está com aviso para conferir na loja' : `${summary.aging} preços estão com aviso para conferir na loja`} live="none">
          Eles passaram de {data.catalog.fresh_price_days} dias, mas ainda estão dentro da janela de {maxAge} dias e podem ser recomendados com aviso.
        </Alert>
      ) : null}
      {summary.stale > 0 ? (
        <Alert tone="warning" title={summary.stale === summary.withPrice ? 'Todos os preços estão desatualizados' : summary.stale === 1 ? '1 preço está desatualizado' : `${summary.stale} preços estão desatualizados`} live="none">
          Eles têm mais de {maxAge} dias. Continuam visíveis para consulta, mas o motor não recomenda configurações com preço desatualizado.
        </Alert>
      ) : null}
    </div>
  )
}
