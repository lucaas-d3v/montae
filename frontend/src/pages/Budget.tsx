import { useEffect, useMemo, useRef } from 'react'
import { useSearchParams } from 'react-router-dom'
import type { BuildConfigOut } from '../api/dto'
import type { RecommendParams } from '../api/endpoints'
import { describeFailure } from '../api/errors'
import { ApiErrorState } from '../components/ApiErrorState'
import { Alert } from '../components/ui/Alert'
import { Panel } from '../components/ui/Panel'
import { Skeleton } from '../components/ui/Skeleton'
import { StatusPill } from '../components/ui/StatusPill'
import { useCatalogIndex } from '../features/catalog/catalogStore'
import { useBuildBudget, useBuildDispatch, useBuildOrigin, useBuildSlots } from '../features/build/useBuild'
import { BudgetForm } from '../features/recommend/BudgetForm'
import { configLabel, configToBuildSlots } from '../features/recommend/configHelpers'
import { RecommendResults } from '../features/recommend/RecommendResults'
import { useRecommend } from '../features/recommend/useRecommend'
import { COMPAT_LABELS, FINANCIAL_LABELS, PSU_LABELS } from '../lib/labels'
import { readInt, readPage, withParams } from '../lib/url'
import { useDocumentTitle } from '../lib/useDocumentTitle'
import styles from './Budget.module.css'

/** Cada resposta traz as duas listas; 10 itens mantêm a resposta leve sem esconder o total. */
const PAGE_SIZE = 10

function ResultsSkeleton() {
  return (
    <div className={styles.skeleton} role="status" aria-label="Consultando o motor">
      {[0, 1, 2].map((key) => (
        <div key={key} className={styles.skeletonCard}>
          <Skeleton width="40%" height="1.2em" />
          <Skeleton width="70%" height="0.9em" />
          <Skeleton width="100%" height="4.5em" />
        </div>
      ))}
    </div>
  )
}

function ReadingGuide() {
  return (
    <Panel tone="subtle" title="Como ler os resultados" as="section">
      <ul className={styles.guide}>
        <li>
          <StatusPill status={COMPAT_LABELS.unknown} />
          <span>Faltam dados para alguma verificação. O motor não presume compatibilidade.</span>
        </li>
        <li>
          <StatusPill status={PSU_LABELS.adequate_by_model} />
          <span>O cálculo indica potência suficiente, mas é uma estimativa e não uma medição.</span>
        </li>
        <li>
          <StatusPill status={FINANCIAL_LABELS.indeterminate} />
          <span>Alguma peça não tem preço registrado, então o total não é calculado.</span>
        </li>
      </ul>
    </Panel>
  )
}

export function Component() {
  useDocumentTitle('Montagem por orçamento')
  const [params, setParams] = useSearchParams()
  const budgetCents = readInt(params, 'orcamento')
  const configPage = readPage(params, 'config_page')
  const reviewPage = readPage(params, 'review_page')
  const expandedId = params.get('config')

  const query: RecommendParams | null = useMemo(
    () => (budgetCents === null ? null : { budgetCents, configPage, configPageSize: PAGE_SIZE, reviewPage, reviewPageSize: PAGE_SIZE }),
    [budgetCents, configPage, reviewPage],
  )
  const result = useRecommend(query)
  const catalogById = useCatalogIndex()
  const bench = useBuildSlots()
  const origin = useBuildOrigin()
  const benchBudget = useBuildBudget()
  const dispatch = useBuildDispatch()
  const resultsRef = useRef<HTMLDivElement>(null)

  // O orçamento consultado fica visível na bancada.
  useEffect(() => {
    if (budgetCents !== null) dispatch({ type: 'setBudget', budgetCents })
  }, [budgetCents, dispatch])

  // Link direto para uma configuração expandida: rola até ela quando os dados chegam.
  // Vale só para o id da abertura da página: expandir manualmente não deve rolar.
  const hasData = result.data !== null
  const linkedConfig = useRef(expandedId)
  useEffect(() => {
    if (!linkedConfig.current || !hasData) return
    linkedConfig.current = null
    resultsRef.current?.querySelector('article[data-expanded="true"]')?.scrollIntoView?.({ block: 'start' })
  }, [hasData])

  const submitBudget = (cents: number) => {
    if (cents === budgetCents && result.status === 'error') {
      result.retry()
      return
    }
    setParams((current) => withParams(current, { orcamento: cents, config_page: null, review_page: null, config: null }))
  }

  const applyConfig = (config: BuildConfigOut, position: number) => {
    if (budgetCents === null) return
    dispatch({ type: 'applyConfig', configId: config.id, budgetCents, slots: configToBuildSlots(config), label: configLabel(config, position) })
  }

  const failure = result.status === 'error' ? result.failure : null
  const serverFieldError = failure ? (describeFailure(failure).fieldErrors['budget'] ?? null) : null
  const manualBench = origin.type === 'manual' && Object.keys(bench).length > 0

  return (
    <div className={styles.page}>
      <header className="page-header">
        <h1>Montagem por orçamento</h1>
        <p>Diga quanto quer gastar. O motor monta PCs completos com o catálogo atual e separa o que pode recomendar do que ainda precisa de revisão.</p>
      </header>

      <Panel as="section" aria-label="Orçamento">
        <BudgetForm budgetCents={budgetCents ?? benchBudget} onSubmit={submitBudget} busy={result.isFetching} serverError={serverFieldError} />
      </Panel>

      {manualBench && budgetCents !== null ? (
        <Alert tone="info" live="none" title="Suas peças não entram como requisito">
          A API ainda não recebe peças obrigatórias. O selo em cada configuração só conta quantas peças da bancada aparecem nela, entre as configurações carregadas.
        </Alert>
      ) : null}

      <div ref={resultsRef}>
        {result.status === 'idle' ? <ReadingGuide /> : null}
        {result.status === 'loading' && !result.data ? <ResultsSkeleton /> : null}
        {failure ? <ApiErrorState failure={failure} onRetry={result.retry} /> : null}
        {result.data && budgetCents !== null ? (
          <RecommendResults
            key={budgetCents}
            data={result.data}
            budgetCents={budgetCents}
            catalogById={catalogById}
            bench={bench}
            expandedId={expandedId}
            isFetching={result.isFetching}
            onExpand={(id) => setParams((current) => withParams(current, { config: id }), { replace: true, preventScrollReset: true })}
            onConfigPage={(page) => setParams((current) => withParams(current, { config_page: page, config: null }))}
            onReviewPage={(page) => setParams((current) => withParams(current, { review_page: page, config: null }))}
            onApply={applyConfig}
            onSuggest={submitBudget}
          />
        ) : null}
      </div>
    </div>
  )
}
