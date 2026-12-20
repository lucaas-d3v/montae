import { useRef, useState } from 'react'
import { Link } from 'react-router-dom'
import type { BuildConfigOut, ComponentOut, MountRecommendResponse, PageInfoOut } from '../../api/dto'
import { Alert } from '../../components/ui/Alert'
import { Button } from '../../components/ui/Button'
import { Disclosure } from '../../components/ui/Disclosure'
import { Pagination } from '../../components/ui/Pagination'
import { formatBRL } from '../../lib/money'
import type { BuildSlots } from '../build/buildReducer'
import { CompareView, type CompareEntry } from './CompareView'
import { ConfigCard } from './ConfigCard'
import { suggestBudget } from './configHelpers'
import styles from './RecommendResults.module.css'

const MAX_COMPARE = 2

export interface RecommendResultsProps {
  data: MountRecommendResponse
  budgetCents: number
  catalogById: ReadonlyMap<string, ComponentOut>
  bench: BuildSlots
  expandedId: string | null
  isFetching: boolean
  onExpand: (id: string | null) => void
  onConfigPage: (page: number) => void
  onReviewPage: (page: number) => void
  onApply: (config: BuildConfigOut, position: number) => void
  onSuggest: (cents: number) => void
}

function offset(info: PageInfoOut): number {
  return (info.page - 1) * info.page_size
}

function plural(count: number, one: string, many: string): string {
  return `${count.toLocaleString('pt-BR')} ${count === 1 ? one : many}`
}

/**
 * O chamador passa `key={budgetCents}`: o estado financeiro depende do orçamento, então comparação e
 * abertura de "Em revisão" recomeçam a cada novo valor.
 */
export function RecommendResults({
  data,
  budgetCents,
  catalogById,
  bench,
  expandedId,
  isFetching,
  onExpand,
  onConfigPage,
  onReviewPage,
  onApply,
  onSuggest,
}: RecommendResultsProps) {
  const recommendedTotal = data.configs_pagination.total
  const reviewTotal = data.review_candidates_pagination.total
  const hasRecommended = recommendedTotal > 0
  const expandedInReview = data.review_candidates.some((candidate) => candidate.id === expandedId)
  const [reviewChoice, setReviewChoice] = useState<boolean | null>(null)
  const reviewOpen = reviewChoice ?? (!hasRecommended || data.review_candidates_pagination.page > 1 || expandedInReview)
  const [compare, setCompare] = useState<CompareEntry[]>([])
  const recommendedHeading = useRef<HTMLHeadingElement>(null)
  const reviewHeading = useRef<HTMLHeadingElement>(null)
  const suggestion = hasRecommended ? null : suggestBudget(data.review_candidates)

  const toggleCompare = (config: BuildConfigOut, position: number) => {
    setCompare((current) => {
      if (current.some((entry) => entry.config.id === config.id)) return current.filter((entry) => entry.config.id !== config.id)
      if (current.length >= MAX_COMPARE) return current
      return [...current, { config, position }]
    })
  }

  const renderCard = (config: BuildConfigOut, position: number) => (
    <li key={config.id}>
      <ConfigCard
        config={config}
        position={position}
        budgetCents={budgetCents}
        catalogById={catalogById}
        bench={bench}
        expanded={expandedId === config.id}
        onToggleExpanded={(open) => onExpand(open ? config.id : null)}
        compareSelected={compare.some((entry) => entry.config.id === config.id)}
        compareDisabled={compare.length >= MAX_COMPARE}
        onToggleCompare={() => toggleCompare(config, position)}
        onApply={() => onApply(config, position)}
      />
    </li>
  )

  return (
    <div className={styles.results} aria-busy={isFetching} data-fetching={isFetching}>
      <p className={styles.summary} role="status">
        <span className="num">{formatBRL(budgetCents)}</span>: {plural(recommendedTotal, 'configuração recomendada', 'configurações recomendadas')} e{' '}
        {plural(reviewTotal, 'em revisão', 'em revisão')}.
      </p>
      {data.limit_reached ? (
        <p className={styles.limitNote}>
          A busca parou no limite de combinações. As peças que podem ser recomendadas são avaliadas primeiro, mas parte das combinações ficou de fora.{' '}
          <Link to="/como-funciona#limitacoes">Como a busca funciona</Link>.
        </p>
      ) : null}

      {compare.length > 0 ? (
        <CompareView
          entries={compare}
          budgetCents={budgetCents}
          onRemove={(id) => setCompare((current) => current.filter((entry) => entry.config.id !== id))}
          onClear={() => setCompare([])}
        />
      ) : null}

      <section aria-labelledby="titulo-recomendadas" className={styles.section}>
        <div className={styles.sectionHead}>
          <h2 id="titulo-recomendadas" ref={recommendedHeading} tabIndex={-1} className={styles.sectionTitle}>
            Recomendadas <span className={`${styles.count} num`}>{recommendedTotal.toLocaleString('pt-BR')}</span>
          </h2>
          <p className={styles.sectionHint}>Cumprem todos os critérios do motor. A ordem vem do motor: menor total primeiro.</p>
        </div>
        {hasRecommended ? (
          <>
            <ol className={styles.list}>{data.configs.map((config, index) => renderCard(config, offset(data.configs_pagination) + index + 1))}</ol>
            <Pagination
              info={data.configs_pagination}
              label="Páginas de configurações recomendadas"
              disabled={isFetching}
              onPage={(page) => {
                onConfigPage(page)
                recommendedHeading.current?.focus({ preventScroll: true })
              }}
            />
          </>
        ) : (
          <Alert tone="info" title="Nenhuma configuração recomendada para este orçamento" live="none">
            <p>Isso não é um erro: o motor só recomenda o que cumpre todos os critérios. As configurações geradas ficam em revisão, logo abaixo, com os motivos.</p>
            {data.explanation ? (
              <Disclosure summary="Explicação do motor" defaultOpen>
                <p className={styles.explanation}>{data.explanation}</p>
              </Disclosure>
            ) : null}
            {suggestion ? (
              <div className={styles.suggestion}>
                <p>
                  {suggestion.onlyOverBudget
                    ? `Um candidato cujo único motivo de revisão é o orçamento custa ${formatBRL(suggestion.cents)}.`
                    : `O primeiro candidato acima do orçamento custa ${formatBRL(suggestion.cents)}, mas também tem outros motivos de revisão.`}
                </p>
                <Button size="sm" onClick={() => onSuggest(suggestion.cents)}>
                  Consultar com {formatBRL(suggestion.cents)}
                </Button>
              </div>
            ) : null}
          </Alert>
        )}
      </section>

      <section aria-labelledby="titulo-revisao" className={styles.section}>
        <div className={styles.sectionHead}>
          <h2 id="titulo-revisao" ref={reviewHeading} tabIndex={-1} className={styles.sectionTitle}>
            Em revisão <span className={`${styles.count} num`}>{reviewTotal.toLocaleString('pt-BR')}</span>
          </h2>
          <p className={styles.sectionHint}>Não cumprem algum critério ou têm limitação. Cada uma traz os motivos dados pelo motor.</p>
          {reviewTotal > 0 ? (
            <Button size="sm" aria-expanded={reviewOpen} aria-controls="lista-revisao" iconEnd="chevron-down" onClick={() => setReviewChoice(!reviewOpen)}>
              {reviewOpen ? 'Ocultar em revisão' : 'Mostrar em revisão'}
            </Button>
          ) : null}
        </div>
        <div id="lista-revisao" hidden={!reviewOpen}>
          {reviewOpen ? (
            <>
              <ol className={styles.list}>{data.review_candidates.map((candidate, index) => renderCard(candidate, offset(data.review_candidates_pagination) + index + 1))}</ol>
              <Pagination
                info={data.review_candidates_pagination}
                label="Páginas de configurações em revisão"
                disabled={isFetching}
                onPage={(page) => {
                  onReviewPage(page)
                  reviewHeading.current?.focus({ preventScroll: true })
                }}
              />
            </>
          ) : null}
        </div>
      </section>
    </div>
  )
}
