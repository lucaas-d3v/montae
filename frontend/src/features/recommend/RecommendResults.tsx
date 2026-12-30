import { useRef, useState } from 'react'
import { Link } from 'react-router-dom'
import type { BuildConfigOut, ComponentOut, MountRecommendResponse, PageInfoOut, PickKind } from '../../api/dto'
import { Alert } from '../../components/ui/Alert'
import { Button } from '../../components/ui/Button'
import { Disclosure } from '../../components/ui/Disclosure'
import { Pagination } from '../../components/ui/Pagination'
import { formatBRL } from '../../lib/money'
import type { BuildSlots } from '../build/buildReducer'
import { CompareView, type CompareEntry } from './CompareView'
import { ConfigCard } from './ConfigCard'
import { configComponentIds, suggestBudget } from './configHelpers'
import { NextUpgrade } from './NextUpgrade'
import { PixUpgrade } from './PixUpgrade'
import { Picks } from './Picks'
import { PickSheet } from './PickSheet'
import { riskText, wholeReais } from './pickSummary'
import { listPath, type Buying } from '../../lib/url'
import styles from './RecommendResults.module.css'

const MAX_COMPARE = 2

export interface RecommendResultsProps {
  data: MountRecommendResponse
  budgetCents: number
  catalogById: ReadonlyMap<string, ComponentOut>
  bench: BuildSlots
  expandedId: string | null
  /** Opção escolhida nas abas; `null` abre a melhor. */
  pick: PickKind | null
  isFetching: boolean
  /** Total e orçamento pelo preço no PIX; `catalogById` já vem nele. */
  buying: Buying
  onPick: (kind: PickKind) => void
  onEdit: (config: BuildConfigOut) => void
  onSwap: (toBuy: string[], owned: string[]) => void
  onExpand: (id: string | null) => void
  onConfigPage: (page: number) => void
  onReviewPage: (page: number) => void
  onApply: (config: BuildConfigOut, position: number) => void
  onSuggest: (cents: number) => void
  /** O próximo passo: sobe o valor uma vez e guarda o original na URL (`de`). */
  onUpgrade?: (cents: number) => void
  /** O valor que a pessoa digitou antes de aceitar o próximo passo; `null` se ela não subiu o valor. */
  fromCents?: number | null
  onPayWithPix: () => void
}

function offset(info: PageInfoOut): number {
  return (info.page - 1) * info.page_size
}

/** O PC mais barato que cabe, quando ele não serve de opção: existe, tem preço e tem link, mas não é destaque. */
function CheapestLine({ config, budgetCents, buying }: { config: BuildConfigOut; budgetCents: number; buying: Buying }) {
  if (config.total_price_cents === null) return null
  const owned = config.owned_component_ids
  const toBuy = configComponentIds(config).filter((id) => !owned.includes(id))
  return (
    <p className={styles.spare}>
      Quer só o mais barato? {config.cpu.short_name} {config.gpu ? `com ${config.gpu.short_name}` : 'sem placa de vídeo'}. {riskText(config)} {owned.length > 0 ? 'Falta comprar' : 'Sai por'}{' '}
      <span className="num">{formatBRL(config.total_price_cents)}</span>. <Link to={listPath(toBuy, owned, budgetCents, buying)}>Ver o PC mais barato</Link>
    </p>
  )
}

/**
 * Quando todas as opções em destaque levam kit com risco, o PC sem risco aparece antes das abas, sem destaque:
 * a pessoa precisa saber que ele existe antes de escolher.
 */
function WithoutRiskLine({ data, budgetCents, buying }: { data: MountRecommendResponse; budgetCents: number; buying: Buying }) {
  const best = data.picks[data.picks.length - 1]
  if (!best || !data.picks.every((pick) => (pick.config.kit?.risks.length ?? 0) > 0)) return null
  const safe = best.without_risk
  if (!safe) return null
  const owned = best.config.owned_component_ids
  const over = safe.total_price_cents - budgetCents
  return (
    <p className={styles.spare}>
      Todas as opções abaixo levam um kit com risco. Sem risco, o PC sai por <span className="num">{formatBRL(safe.total_price_cents)}</span>
      {over > 0 ? (
        <>
          , <span className="num">{formatBRL(over)}</span> acima do seu valor
        </>
      ) : null}
      . <Link to={listPath(safe.component_ids.filter((id) => !owned.includes(id)), owned, budgetCents, buying)}>Ver o PC sem risco</Link>
    </p>
  )
}

/** Sobra de pelo menos 10% sem próximo passo que compense; `null` nos demais casos. */
function spareBudget(data: MountRecommendResponse, budgetCents: number): number | null {
  const best = data.picks[data.picks.length - 1]?.config.total_price_cents ?? null
  if (best === null || data.next_upgrade !== null || data.pix_upgrade !== null) return null
  const left = budgetCents - best
  return left * 10 >= budgetCents ? left : null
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
  pick,
  isFetching,
  buying,
  onPick,
  onEdit,
  onSwap,
  onExpand,
  onConfigPage,
  onReviewPage,
  onApply,
  onSuggest,
  onUpgrade,
  fromCents = null,
  onPayWithPix,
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
  const cheapest = data.cheapest_available
  const spare = spareBudget(data, budgetCents)
  const suggestion = hasRecommended || cheapest ? null : suggestBudget(data.review_candidates)
  const deepLink = expandedId !== null || data.configs_pagination.page > 1 || data.review_candidates_pagination.page > 1
  const [allChoice, setAllChoice] = useState<boolean | null>(null)
  const allOpen = allChoice ?? (deepLink || (data.picks.length === 0 && !cheapest))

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
      <p className="sr-only" role="status">
        {hasRecommended ? `Pronto: as opções para ${formatBRL(budgetCents)} estão logo abaixo.` : `Nenhuma montagem cabe em ${formatBRL(budgetCents)}.`}
      </p>

      {fromCents !== null ? (
        <p className={styles.spare}>
          Você começou com <span className="num">{wholeReais(fromCents)}</span> e subiu para <span className="num">{wholeReais(budgetCents)}</span>.{' '}
          <button type="button" className={styles.inlineButton} onClick={() => onSuggest(fromCents)}>
            Voltar para {wholeReais(fromCents)}
          </button>
        </p>
      ) : null}
      <WithoutRiskLine data={data} budgetCents={budgetCents} buying={buying} />
      {data.picks.length > 0 ? <Picks picks={data.picks} selected={pick} budgetCents={budgetCents} catalogById={catalogById} buying={buying} onSelect={onPick} onEdit={onEdit} onSwap={onSwap} /> : null}
      {data.pix_upgrade ? <PixUpgrade upgrade={data.pix_upgrade} budgetCents={budgetCents} onPayWithPix={onPayWithPix} /> : null}
      {data.cheapest_within_budget ? <CheapestLine config={data.cheapest_within_budget} budgetCents={budgetCents} buying={buying} /> : null}
      {/* Um salto só: depois de subir o valor uma vez, o site não oferece outro. */}
      {data.next_upgrade && !data.pix_upgrade && fromCents === null ? <NextUpgrade upgrade={data.next_upgrade} budgetCents={budgetCents} onSuggest={onUpgrade ?? onSuggest} /> : null}
      {spare !== null ? (
        <p className={styles.spare}>
          Sobram <span className="num">{formatBRL(spare)}</span> do seu valor. Não achamos uma melhoria que valha a pena perto dele, então dá para guardar a diferença.
        </p>
      ) : null}

      {!hasRecommended && cheapest && cheapest.total_price_cents !== null ? (
        <section aria-labelledby="titulo-minimo" className={styles.section}>
          <div className={styles.sectionHead}>
            <h2 id="titulo-minimo">Com {wholeReais(budgetCents)} ainda não dá</h2>
            <p className={styles.sectionHint}>
              {riskText(cheapest) ? `O mais barato leva um kit. ${riskText(cheapest)} ` : null}
              {cheapest.owned_component_ids.length > 0 ? 'Com o que você já tem, completar o PC custa pelo menos' : riskText(cheapest) ? 'O PC completo custa' : 'O PC completo mais barato que conseguimos confirmar custa'} {formatBRL(cheapest.total_price_cents)}. Faltam {formatBRL(cheapest.total_price_cents - budgetCents)}.
            </p>
          </div>
          <PickSheet title="O PC mais barato" headingLevel={3} config={cheapest} budgetCents={budgetCents} catalogById={catalogById} buying={buying} onEdit={() => onEdit(cheapest)} onSwap={onSwap} />
        </section>
      ) : null}

      <Disclosure summary={hasRecommended ? `Ver ${recommendedTotal === 1 ? 'a montagem que cabe' : 'todas as montagens que cabem'}` : 'Ver outras montagens'} open={allOpen} onToggle={setAllChoice}>
        <div className={styles.all}>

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
            Cabem no orçamento
          </h2>
          <p className={styles.sectionHint}>Compatibilidade confirmada, fonte adequada e peças em estoque. A mais barata vem primeiro.</p>
        </div>
        {hasRecommended ? (
          <>
            <ol className={styles.list}>{data.configs.map((config, index) => renderCard(config, offset(data.configs_pagination) + index + 1))}</ol>
            <Pagination
              info={data.configs_pagination}
              label="Páginas de montagens que cabem"
              disabled={isFetching}
              onPage={(page) => {
                onConfigPage(page)
                recommendedHeading.current?.focus({ preventScroll: true })
              }}
            />
          </>
        ) : (
          <Alert tone="info" title="Nenhuma montagem para este valor" live="none">
            <p>Só recomendamos o que cabe no valor e tem compatibilidade confirmada. As montagens com ressalva ficam logo abaixo, com os motivos.</p>
            {data.explanation ? (
              <Disclosure summary="Detalhes técnicos">
                <p className={styles.explanation}>{data.explanation}</p>
              </Disclosure>
            ) : null}
            {suggestion ? (
              <div className={styles.suggestion}>
                <p>
                  {suggestion.onlyOverBudget
                    ? `A montagem mais próxima só não entra pelo preço: ${formatBRL(suggestion.cents)}.`
                    : `A montagem mais próxima custa ${formatBRL(suggestion.cents)}, mas tem outras ressalvas.`}
                </p>
                <Button size="sm" onClick={() => onSuggest(suggestion.cents)}>
                  Montar com {formatBRL(suggestion.cents)}
                </Button>
              </div>
            ) : null}
          </Alert>
        )}
      </section>

      <section aria-labelledby="titulo-revisao" className={styles.section}>
        <div className={styles.sectionHead}>
          <h2 id="titulo-revisao" ref={reviewHeading} tabIndex={-1} className={styles.sectionTitle}>
            Com ressalva
          </h2>
          <p className={styles.sectionHint}>Passam do valor, têm peça esgotada ou alguma compatibilidade que não deu para confirmar.{data.limit_reached ? ' A busca parou antes do fim, então esta lista não está completa. As que cabem no valor estão todas.' : ''}</p>
          {reviewTotal > 0 ? (
            <Button size="sm" aria-expanded={reviewOpen} aria-controls="lista-revisao" iconEnd="chevron-down" onClick={() => setReviewChoice(!reviewOpen)}>
              {reviewOpen ? 'Ocultar com ressalva' : 'Mostrar com ressalva'}
            </Button>
          ) : null}
        </div>
        <div id="lista-revisao" hidden={!reviewOpen}>
          {reviewOpen ? (
            <>
              <ol className={styles.list}>{data.review_candidates.map((candidate, index) => renderCard(candidate, offset(data.review_candidates_pagination) + index + 1))}</ol>
              <Pagination
                info={data.review_candidates_pagination}
                label="Páginas de montagens com ressalva"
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
      </Disclosure>
    </div>
  )
}
