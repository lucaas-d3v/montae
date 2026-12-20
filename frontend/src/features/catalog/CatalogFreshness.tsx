import type { CatalogResponse } from '../../api/dto'
import { Alert } from '../../components/ui/Alert'
import { formatDateBR, formatDateTimeBR, formatDaysAgo } from '../../lib/dates'
import { summarizePrices } from './price'
import styles from './CatalogFreshness.module.css'

/** Situação real dos preços, calculada da resposta da API; nenhuma data ou contagem fixa. */
export function CatalogFreshness({ data, now }: { data: CatalogResponse; now?: Date }) {
  const summary = summarizePrices(data, now)
  const freshDays = data.catalog.fresh_price_days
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
          <dt>Última observação</dt>
          <dd className="num">
            {summary.newestIso ? `${formatDateBR(summary.newestIso)}${summary.newestDaysAgo !== null ? ` (${formatDaysAgo(summary.newestDaysAgo)})` : ''}` : 'Nenhuma'}
          </dd>
        </div>
        <div>
          <dt>Validade para recomendar</dt>
          <dd className="num">{maxAge} dias</dd>
        </div>
        <div>
          <dt>Preço recente</dt>
          <dd className="num">até {freshDays} dias</dd>
        </div>
      </dl>
      <p className={styles.note}>
        Os preços são registros do catálogo, não cotações em tempo real.
        {data.catalog.updated_at ? ` Catálogo atualizado em ${formatDateTimeBR(data.catalog.updated_at)}.` : ''}
      </p>
      {summary.stale > 0 ? (
        <Alert tone="warning" title={summary.stale === summary.withPrice ? 'Todos os preços estão desatualizados' : summary.stale === 1 ? '1 preço está desatualizado' : `${summary.stale} preços estão desatualizados`} live="none">
          Eles têm mais de {maxAge} dias. Continuam visíveis para consulta, mas o motor não recomenda configurações com preço desatualizado.
        </Alert>
      ) : null}
      {summary.aging > 0 ? (
        <Alert tone="info" title={summary.aging === 1 ? '1 preço tem mais de ' + freshDays + ' dias' : `${summary.aging} preços têm mais de ${freshDays} dias`} live="none">
          Eles ainda entram nas recomendações, mas aparecem com a data em que foram vistos. Confira o valor na loja antes de comprar.
        </Alert>
      ) : null}
    </div>
  )
}
