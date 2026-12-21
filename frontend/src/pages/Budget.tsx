import { useEffect, useMemo, useRef } from 'react'
import { useSearchParams } from 'react-router-dom'
import type { BuildConfigOut } from '../api/dto'
import type { RecommendParams } from '../api/endpoints'
import { describeFailure } from '../api/errors'
import { ApiErrorState } from '../components/ApiErrorState'
import { Alert } from '../components/ui/Alert'
import { Button } from '../components/ui/Button'
import { Panel } from '../components/ui/Panel'
import { Skeleton } from '../components/ui/Skeleton'
import { StatusPill } from '../components/ui/StatusPill'
import { useCatalogIndex } from '../features/catalog/catalogStore'
import { benchIds, pinKey } from '../features/build/buildReducer'
import { useBuildBudget, useBuildDispatch, useBuildOrigin, useBuildSlots } from '../features/build/useBuild'
import { BudgetForm } from '../features/recommend/BudgetForm'
import { configLabel, configToBuildSlots } from '../features/recommend/configHelpers'
import { RecommendResults } from '../features/recommend/RecommendResults'
import { useRecommend } from '../features/recommend/useRecommend'
import { COMPAT_LABELS, FINANCIAL_LABELS, PSU_LABELS } from '../lib/labels'
import { trackRecommendation } from '../lib/analytics'
import { readIds, readInt, readPage, withParams } from '../lib/url'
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
  const pinsParam = params.get('pecas') ?? ''
  const pins = useMemo(() => readIds(new URLSearchParams({ pecas: pinsParam }), 'pecas'), [pinsParam])
  const expandedId = params.get('config')

  const query: RecommendParams | null = useMemo(
    () => (budgetCents === null ? null : { budgetCents, configPage, configPageSize: PAGE_SIZE, reviewPage, reviewPageSize: PAGE_SIZE, mustUseExisting: pins }),
    [budgetCents, configPage, reviewPage, pins],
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

  // Sucesso ou "nenhuma montagem usa estas peças": nos dois casos o motor avaliou as peças da consulta.
  const evaluated =
    pins.length > 0 && (result.status === 'success' || (result.failure?.kind === 'http' && result.failure.errorCode === 'NO_CONFIG_MATCH'))
  const currentBench = pinKey(benchIds(bench))
  useEffect(() => {
    if (evaluated && budgetCents !== null) dispatch({ type: 'markEvaluated', componentIds: pins, budgetCents })
  }, [evaluated, budgetCents, pins, currentBench, dispatch])

  // Uma recomendação por orçamento e conjunto de peças; paginar não conta de novo.
  const recommendedScope = result.status === 'success' && budgetCents !== null ? `${budgetCents}|${pinKey(pins)}` : null
  const trackedScope = useRef<string | null>(null)
  useEffect(() => {
    if (recommendedScope === null || recommendedScope === trackedScope.current) return
    trackedScope.current = recommendedScope
    trackRecommendation(Number.parseInt(recommendedScope, 10))
  }, [recommendedScope])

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
  const setPins = (ids: string[]) =>
    setParams((current) => withParams(current, { pecas: ids.join(','), config_page: null, review_page: null, config: null }))
  const benchNotPinned = origin.type === 'manual' && currentBench !== '' && currentBench !== pinKey(pins)

  return (
    <div className={styles.page}>
      <header className="page-header">
        <h1>Montagem por orçamento</h1>
        <p>Diga quanto quer gastar. O motor monta PCs completos com o catálogo atual e separa o que pode recomendar do que ainda precisa de revisão.</p>
      </header>

      <Panel as="section" aria-label="Orçamento">
        <BudgetForm budgetCents={budgetCents ?? benchBudget} onSubmit={submitBudget} busy={result.isFetching} serverError={serverFieldError} />
      </Panel>

      {pins.length > 0 && !failure ? (
        <Alert tone="info" live="none" title={pins.length === 1 ? 'A peça escolhida é obrigatória nesta consulta' : `As ${pins.length} peças escolhidas são obrigatórias nesta consulta`}>
          <p>Toda montagem abaixo usa {pins.length === 1 ? 'essa peça' : 'essas peças'}; o motor completa o resto com as mesmas regras.</p>
          <Button size="sm" onClick={() => setPins([])}>
            Consultar sem as peças
          </Button>
        </Alert>
      ) : null}
      {benchNotPinned && budgetCents !== null ? (
        <Alert tone="info" live="none" title="As peças da sua bancada não são requisito desta consulta">
          <Button size="sm" onClick={() => setPins(benchIds(bench))}>
            Usar as peças da bancada
          </Button>
        </Alert>
      ) : null}

      <div ref={resultsRef}>
        {result.status === 'idle' ? <ReadingGuide /> : null}
        {result.status === 'loading' && !result.data ? <ResultsSkeleton /> : null}
        {failure ? (
          <ApiErrorState
            failure={failure}
            onRetry={result.retry}
            extraActions={pins.length > 0 ? <Button onClick={() => setPins([])}>Consultar sem as peças</Button> : null}
          />
        ) : null}
        {result.data && budgetCents !== null ? (
          <RecommendResults
            key={`${budgetCents}|${pinKey(pins)}`}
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
