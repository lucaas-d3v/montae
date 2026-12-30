import { useEffect, useMemo, useRef } from 'react'
import { Link, useNavigate, useSearchParams } from 'react-router-dom'
import guides from 'virtual:montae-guias'
import { PICK_KINDS, type BuildConfigOut } from '../api/dto'
import type { RecommendParams } from '../api/endpoints'
import { describeFailure } from '../api/errors'
import { ApiErrorState } from '../components/ApiErrorState'
import { LinkList } from '../components/LinkList'
import { Alert } from '../components/ui/Alert'
import { Button } from '../components/ui/Button'
import { Panel } from '../components/ui/Panel'
import { Skeleton } from '../components/ui/Skeleton'
import { WakingNotice } from '../components/WakingNotice'
import { benchIds, benchOwnedIds, benchToBuyIds, pinKey } from '../features/build/buildReducer'
import { useCatalogIndex } from '../features/catalog/catalogStore'
import { useBuildBudget, useBuildDispatch, useBuildOrigin, useBuildOwned, useBuildSlots } from '../features/build/useBuild'
import { BudgetForm } from '../features/recommend/BudgetForm'
import { configLabel, configToBuildSlots, configToOwnedSlots } from '../features/recommend/configHelpers'
import { RecommendResults } from '../features/recommend/RecommendResults'
import { useRecommend } from '../features/recommend/useRecommend'
import { countEvent, mountDetail } from '../lib/analytics'
import { isPlausibleBudget, parseBRLInput } from '../lib/money'
import { catalogFor } from '../features/catalog/price'
import { type Buying, buyingParams, listPath, readBuying, readIds, readInt, readPage, withParams } from '../lib/url'
import { useDocumentTitle } from '../lib/useDocumentTitle'
import styles from './Budget.module.css'

/** Cada resposta traz as duas listas; 10 itens mantêm a resposta leve sem esconder o total. */
const PAGE_SIZE = 10

function ResultsSkeleton() {
  return (
    <div className={styles.skeleton} role="status" aria-label="Montando as opções">
      <WakingNotice />
      {[0].map((key) => (
        <div key={key} className={styles.skeletonCard}>
          <Skeleton width="40%" height="1.2em" />
          <Skeleton width="70%" height="0.9em" />
          <Skeleton width="100%" height="4.5em" />
        </div>
      ))}
    </div>
  )
}

export function Component() {
  useDocumentTitle('Montar por orçamento')
  const [params, setParams] = useSearchParams()
  // `valor` é o texto do campo, de quem enviou o formulário antes de o React carregar.
  const typed = params.get('valor') ?? ''
  const linkBudget = readInt(params, 'orcamento') ?? parseBRLInput(typed)
  const budgetCents = linkBudget !== null && isPlausibleBudget(linkBudget) ? linkBudget : null
  // Um link quebrado ou editado à mão não pode parecer que a página ignorou a pessoa.
  const brokenLink = budgetCents === null && Boolean(params.get('orcamento') || typed)
  const configPage = readPage(params, 'config_page')
  const reviewPage = readPage(params, 'review_page')
  const expandedId = params.get('config')
  const pick = PICK_KINDS.find((kind) => kind === params.get('opcao')) ?? null
  const pins = useMemo(() => readIds(params, 'pecas'), [params])
  const ownedIds = useMemo(() => readIds(params, 'ja_tenho'), [params])
  const buying = useMemo(() => readBuying(params), [params])
  // Valor de antes do próximo passo: só vale se for menor que o atual, senão o link foi editado à mão.
  const fromParam = readInt(params, 'de')
  const fromCents = fromParam !== null && budgetCents !== null && isPlausibleBudget(fromParam) && fromParam < budgetCents ? fromParam : null

  const query: RecommendParams | null = useMemo(
    () =>
      budgetCents === null
        ? null
        : {
            budgetCents,
            configPage,
            configPageSize: PAGE_SIZE,
            reviewPage,
            reviewPageSize: PAGE_SIZE,
            ...(pins.length > 0 ? { mustUseExisting: pins } : {}),
            ...(ownedIds.length > 0 ? { ownedComponentIds: ownedIds } : {}),
            buying,
          },
    [budgetCents, configPage, reviewPage, pins, ownedIds, buying],
  )
  const result = useRecommend(query)
  const catalogIndex = useCatalogIndex()
  const catalogById = useMemo(() => catalogFor(catalogIndex, buying), [catalogIndex, buying])
  const bench = useBuildSlots()
  const benchOwned = useBuildOwned()
  const origin = useBuildOrigin()
  const benchBudget = useBuildBudget()
  const dispatch = useBuildDispatch()
  const navigate = useNavigate()
  const resultsRef = useRef<HTMLDivElement>(null)

  // Uma contagem por orçamento respondido: trocar de página ou de opção não conta de novo.
  const outcome = result.status === 'success' && result.data ? (result.data.picks.length > 0 ? 'montagem' : 'montagem-sem-resultado') : null
  const counted = useRef<number | null>(null)
  useEffect(() => {
    if (outcome === null || budgetCents === null || counted.current === budgetCents) return
    counted.current = budgetCents
    countEvent(outcome, mountDetail(budgetCents, buying))
  }, [outcome, budgetCents, buying])

  // A consulta fica na bancada: o valor aparece nela, e os links de volta levam as mesmas escolhas.
  useEffect(() => {
    if (budgetCents === null) return
    dispatch({ type: 'setBudget', budgetCents })
    dispatch({ type: 'setBuying', buying })
  }, [budgetCents, buying, dispatch])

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
    setParams((current) => withParams(current, { orcamento: cents, de: null, valor: null, opcao: null, config_page: null, review_page: null, config: null }))
  }

  const upgradeBudget = (cents: number) => {
    if (budgetCents === null) return
    setParams((current) => withParams(current, { orcamento: cents, de: budgetCents, valor: null, opcao: null, config_page: null, review_page: null, config: null }))
  }

  const applyConfig = (config: BuildConfigOut, position: number) => {
    if (budgetCents === null) return
    dispatch({ type: 'applyConfig', configId: config.id, budgetCents, slots: configToBuildSlots(config), owned: configToOwnedSlots(config), label: configLabel(config, position) })
  }

  const editConfig = (config: BuildConfigOut) => {
    if (budgetCents === null) return
    dispatch({ type: 'applyConfig', configId: config.id, budgetCents, slots: configToBuildSlots(config), owned: configToOwnedSlots(config), label: config.cpu.short_name })
    void navigate('/montar/pecas')
  }

  const failure = result.status === 'error' ? result.failure : null
  const serverFieldError = failure ? (describeFailure(failure).fieldErrors['budget'] ?? null) : null
  const manualSlots = origin.type === 'manual' ? benchIds(bench) : []
  const manualToBuy = origin.type === 'manual' ? benchToBuyIds(bench, benchOwned) : []
  const manualOwned = origin.type === 'manual' ? benchOwnedIds(bench, benchOwned) : []
  const manualBench = manualSlots.length > 0
  const benchMatchesPins =
    manualBench && pinKey(manualToBuy) === pinKey(pins) && pinKey(manualOwned) === pinKey(ownedIds)

  const clearPins = () => {
    setParams((current) => withParams(current, { pecas: null, config_page: null, review_page: null, config: null }))
  }
  const clearPinsAndOwned = () => {
    setParams((current) => withParams(current, { pecas: null, ja_tenho: null, config_page: null, review_page: null, config: null }))
  }
  const clearOwned = () => {
    setParams((current) => withParams(current, { ja_tenho: null, config_page: null, review_page: null, config: null }))
  }
  const useBenchPins = () => {
    setParams((current) =>
      withParams(current, {
        pecas: manualToBuy.length > 0 ? manualToBuy.join(',') : null,
        ja_tenho: manualOwned.length > 0 ? manualOwned.join(',') : null,
        config_page: null,
        review_page: null,
        config: null,
      }),
    )
  }

  const changeBuying = (next: Buying) => setParams((current) => withParams(current, { ...buyingParams(next), opcao: null, config_page: null, review_page: null, config: null }), { preventScrollReset: true })

  return (
    <div className={styles.page}>
      <header className="page-header">
        <h1>Seu PC pelo valor que você tem</h1>
      </header>

      <Panel as="section" aria-label="Orçamento">
        <BudgetForm budgetCents={brokenLink ? null : (budgetCents ?? benchBudget)} onSubmit={submitBudget} buying={buying} onBuying={changeBuying} busy={result.isFetching} compact={budgetCents !== null} serverError={serverFieldError ?? (brokenLink ? 'O valor que veio no link não é válido. Digite quanto você quer gastar.' : null)} />
      </Panel>

      {pins.length > 0 ? (
        <Alert tone="info" live="none" title={pins.length === 1 ? 'Completando com 1 peça escolhida' : `Completando com ${pins.length} peças escolhidas`}>
          <p>Estas peças ficam em todas as montagens, e a gente completa o resto.</p>
          <p className="text-sm">{pins.map((id) => catalogById.get(id)?.short_name ?? id).join(', ')}</p>
          <Button size="sm" onClick={clearPins}>
            Montar sem as peças
          </Button>
        </Alert>
      ) : null}

      {ownedIds.length > 0 && budgetCents !== null ? (
        <Alert tone="info" live="none" title={ownedIds.length === 1 ? 'Com 1 peça que você já tem' : `Com ${ownedIds.length} peças que você já tem`}>
          <p>Estas peças entram na montagem sem custo: o orçamento vale só para o que falta comprar.</p>
          <p className="text-sm">{ownedIds.map((id) => catalogById.get(id)?.short_name ?? id).join(', ')}</p>
          <Button size="sm" onClick={clearOwned}>
            Comprar todas as peças
          </Button>
        </Alert>
      ) : null}

      {manualBench && !benchMatchesPins && budgetCents !== null ? (
        <Alert tone="info" live="none" title="Sua bancada tem peças escolhidas manualmente">
          <p>Dá para manter essas peças e completar o resto dentro deste valor.</p>
          <Button size="sm" onClick={useBenchPins}>
            Usar as peças da bancada
          </Button>
        </Alert>
      ) : null}

      {budgetCents === null ? (
        <LinkList title="PCs prontos por valor" items={guides.filter((guide) => guide.group === 'PC por valor')} outsideApp>
          <p className="text-secondary">
            Com o seu valor, você recebe até três PCs completos, com o preço e o link de cada peça. <Link to="/como-funciona">Veja como escolhemos</Link>. Nestes guias, a escolha já está feita:
          </p>
        </LinkList>
      ) : null}

      <div ref={resultsRef}>
        {result.status === 'loading' && !result.data ? <ResultsSkeleton /> : null}
        {failure ? (
          <ApiErrorState
            failure={failure}
            onRetry={result.retry}
            extraActions={
              (pins.length > 0 || ownedIds.length > 0) && failure.kind === 'http' && (failure.errorCode === 'NO_CONFIG_MATCH' || failure.errorCode === 'VALIDATION_ERROR') ? (
                <Button onClick={clearPinsAndOwned}>Montar sem as peças</Button>
              ) : undefined
            }
          />
        ) : null}
        {result.data && budgetCents !== null ? (
          <RecommendResults
            key={`${budgetCents}|${pinKey(pins)}|${pinKey(ownedIds)}|${buying.pix}|${buying.safe}|${buying.work}`}
            data={result.data}
            budgetCents={budgetCents}
            catalogById={catalogById}
            bench={bench}
            expandedId={expandedId}
            pick={pick}
            onPick={(kind) => setParams((current) => withParams(current, { opcao: kind }), { replace: true, preventScrollReset: true })}
            onEdit={editConfig}
            onSwap={(toBuy, owned) => void navigate(listPath(toBuy, owned, budgetCents, buying))}
            isFetching={result.isFetching}
            buying={buying}
            onExpand={(id) => setParams((current) => withParams(current, { config: id }), { replace: true, preventScrollReset: true })}
            onConfigPage={(page) => setParams((current) => withParams(current, { config_page: page, config: null }))}
            onReviewPage={(page) => setParams((current) => withParams(current, { review_page: page, config: null }))}
            onApply={applyConfig}
            onSuggest={submitBudget}
            onUpgrade={upgradeBudget}
            fromCents={fromCents}
            onPayWithPix={() => changeBuying({ ...buying, pix: true })}
          />
        ) : null}
      </div>
    </div>
  )
}
