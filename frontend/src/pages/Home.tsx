import { useMemo } from 'react'
import { Link, useNavigate } from 'react-router-dom'
import type { ComponentType } from '../api/dto'
import type { RecommendParams } from '../api/endpoints'
import { Keep, Kept } from '../components/Kept'
import { useBuildBudget } from '../features/build/useBuild'
import { useCatalog, useCatalogIndex } from '../features/catalog/catalogStore'
import { READY_FILTER, STATUS_PARAM } from '../features/catalog/filters'
import { catalogFor } from '../features/catalog/price'
import { BudgetForm } from '../features/recommend/BudgetForm'
import { PickSheet } from '../features/recommend/PickSheet'
import { pickTitle } from '../features/recommend/pickSummary'
import { useRecommend } from '../features/recommend/useRecommend'
import { SLOT_ORDER } from '../lib/ids'
import { CATEGORY_PLURAL } from '../lib/labels'
import { DEFAULT_BUYING, recommendPath } from '../lib/url'
import { useDocumentTitle } from '../lib/useDocumentTitle'
import styles from './Home.module.css'

const SAMPLE_BUDGET = 500_000
/** O exemplo é a primeira impressão: modo Seguro, sem kit de risco. */
const SAMPLE_BUYING = { ...DEFAULT_BUYING, safe: true }

/** Um PC de verdade, com os dados da API. Se ela não responder, a home segue sem a amostra. */
function Sample() {
  const params: RecommendParams = useMemo(() => ({ budgetCents: SAMPLE_BUDGET, configPage: 1, configPageSize: 1, reviewPage: 1, reviewPageSize: 1, buying: SAMPLE_BUYING }), [])
  const { data } = useRecommend(params)
  const catalogIndex = useCatalogIndex()
  const catalogById = useMemo(() => catalogFor(catalogIndex, SAMPLE_BUYING), [catalogIndex])
  const best = data?.picks[data.picks.length - 1]
  if (!best || catalogById.size === 0) return <div className={styles.samplePlaceholder} aria-hidden="true" />
  return (
    <div>
      <PickSheet sample title={pickTitle(best.kind, SAMPLE_BUDGET)} config={best.config} budgetCents={SAMPLE_BUDGET} catalogById={catalogById} buying={SAMPLE_BUYING} />
      <p className={styles.sampleNote}>Exemplo no modo Seguro: só peças vendidas pela própria loja. O modo Econômico pode sair mais barato e avisa quando há risco.</p>
      <Link to={recommendPath(SAMPLE_BUDGET, [], [], SAMPLE_BUYING)} className={styles.sampleLink}>
        Abrir este PC com os links das lojas
      </Link>
    </div>
  )
}

function PartLinks() {
  const catalog = useCatalog()
  if (catalog.status !== 'ready') return <Kept name="tipos" />
  if (catalog.data.components.length === 0) return <p className="text-secondary">O catálogo está indisponível agora. Tente de novo mais tarde.</p>
  // O número é o das peças que a pessoa consegue usar, e o link abre exatamente essas.
  const counts = new Map<ComponentType, number>()
  for (const { component_type: type, build_status: status } of catalog.data.components) counts.set(type, (counts.get(type) ?? 0) + (status === 'ready' ? 1 : 0))
  return (
    <Keep name="tipos">
      <p className="text-secondary">O número é de peças à venda que entram num PC conferido.</p>
      <ul className={styles.parts}>
        {SLOT_ORDER.filter((slot) => counts.has(slot)).map((slot) => (
          <li key={slot}>
            <Link to={`/catalogo?tipo=${slot}${counts.get(slot) ? `&${STATUS_PARAM}=${READY_FILTER}` : ''}`}>
              {CATEGORY_PLURAL[slot]} <span className="num">({counts.get(slot)})</span>
            </Link>
          </li>
        ))}
      </ul>
    </Keep>
  )
}

export function Component() {
  useDocumentTitle(null)
  const navigate = useNavigate()
  const budget = useBuildBudget()
  return (
    <div>
      <section className={`container ${styles.hero}`}>
        <div className={styles.text}>
          <h1 className={styles.title}>O melhor PC que cabe no seu bolso</h1>
          <p className={styles.lead}>Diga quanto dá para gastar. A gente junta as peças, confere se elas combinam e mostra o preço e o link de cada uma.</p>
          <BudgetForm budgetCents={budget} onSubmit={(cents) => void navigate(`/montar/orcamento?orcamento=${cents}`)} />
          <p>
            Já tem alguma peça? <Link to="/montar/pecas">Monte a partir dela</Link>
          </p>
        </div>
        <Sample />
      </section>

      <section className={`container ${styles.about}`} aria-labelledby="titulo-como">
        <h2 id="titulo-como">Por que confiar na lista</h2>
        <dl className={styles.reasons}>
          <div>
            <dt>As peças são conferidas</dt>
            <dd>Conferimos soquete, memória, cooler, gabinete e fonte pelas fichas. O que não dá para confirmar aparece como não confirmado. No modo Econômico, um kit barato com alguma dúvida pode aparecer, sempre com o risco escrito.</dd>
          </div>
          <div>
            <dt>O preço tem data</dt>
            <dd>Cada valor foi visto na página da loja. Depois de 30 dias sem conferir, a peça sai das recomendações.</dd>
          </div>
          <div>
            <dt>Você compra direto na loja</dt>
            <dd>
              Podemos ganhar comissão pelos links, e isso não muda a ordem. <Link to="/como-funciona">Veja as regras</Link>.
            </dd>
          </div>
        </dl>
      </section>

      <section className={`container ${styles.browse}`} aria-labelledby="titulo-pecas">
        <h2 id="titulo-pecas">Procurar peça por peça</h2>
        <PartLinks />
      </section>
    </div>
  )
}
