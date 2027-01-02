import guides from 'virtual:montae-guias'
import { useEffect, useMemo, useState } from 'react'
import { Link, useNavigate } from 'react-router-dom'
import type { ComponentType } from '../api/dto'
import { getHealth, type RecommendParams } from '../api/endpoints'
import { Keep, Kept } from '../components/Kept'
import { useBuildBudget, useBuildBuying } from '../features/build/useBuild'
import { useCatalog, useCatalogIndex } from '../features/catalog/catalogStore'
import { READY_FILTER, STATUS_PARAM } from '../features/catalog/filters'
import { catalogFor } from '../features/catalog/price'
import { BudgetForm } from '../features/recommend/BudgetForm'
import { PickSheet } from '../features/recommend/PickSheet'
import { pickTitle, sheetRows, wholeReais } from '../features/recommend/pickSummary'
import { useRecommend } from '../features/recommend/useRecommend'
import { SLOT_ORDER } from '../lib/ids'
import { CATEGORY_PLURAL } from '../lib/labels'
import { formatDateBR } from '../lib/dates'
import { DEFAULT_BUYING, recommendPath, type Buying } from '../lib/url'
import { useDocumentTitle } from '../lib/useDocumentTitle'
import { LinkList } from '../components/LinkList'
import styles from './Home.module.css'

/** Um valor do público (R$ 1.000 a R$ 3.000), no modo que não traz kit de risco. */
const SAMPLE_BUDGET = 300_000
/** O exemplo é a primeira impressão: modo Seguro, sem kit de risco. */
const SAMPLE_BUYING = { ...DEFAULT_BUYING, safe: true }
/** No celular, o exemplo mostra só as primeiras linhas (`Home.module.css`), e o resto abre com um toque. */
const SAMPLE_ROWS_FOLDED = 4

/** Um PC de verdade, com os dados da API. O espaço fica guardado enquanto ele chega; se a API falhar, a home segue sem ele. */
function Sample() {
  const params: RecommendParams = useMemo(() => ({ budgetCents: SAMPLE_BUDGET, configPage: 1, configPageSize: 1, reviewPage: 1, reviewPageSize: 1, buying: SAMPLE_BUYING }), [])
  const { data, status } = useRecommend(params)
  const catalogStatus = useCatalog().status
  const catalogIndex = useCatalogIndex()
  const catalogById = useMemo(() => catalogFor(catalogIndex, SAMPLE_BUYING), [catalogIndex])
  const [open, setOpen] = useState(false)
  const best = data?.picks[data.picks.length - 1]
  // Sem resposta, o espaço guardado sai: a home segue sem a amostra em vez de mostrar um buraco.
  if (status === 'error' || catalogStatus === 'error' || (status === 'success' && !best)) return null
  if (!best || catalogById.size === 0) return <div className={styles.sample} aria-hidden="true" />
  const rows = sheetRows(best.config, catalogById)
  const dates = rows.flatMap((row) => (row.entry?.price_updated_at ? [row.entry.price_updated_at] : []))
  const seenAt = dates.length > 0 ? dates.reduce((a, b) => (a < b ? a : b)) : null
  const folds = rows.length > SAMPLE_ROWS_FOLDED
  return (
    <div className={styles.sample}>
      <div id="exemplo-pc" className={styles.sampleSheet} data-folded={folds && !open ? true : undefined}>
        <PickSheet sample title={pickTitle(best.kind, SAMPLE_BUDGET)} config={best.config} budgetCents={SAMPLE_BUDGET} catalogById={catalogById} buying={SAMPLE_BUYING} />
      </div>
      {folds ? (
        <button type="button" className={styles.sampleToggle} aria-expanded={open} aria-controls="exemplo-pc" onClick={() => setOpen(!open)}>
          {open ? 'Mostrar menos' : `Ver o PC inteiro: as ${rows.length} peças`}
        </button>
      ) : null}
      <p className={styles.sampleNote}>
        Exemplo real de {wholeReais(SAMPLE_BUDGET)} no modo Seguro: só peças da própria loja ou de loja oficial{seenAt ? `, com preços vistos em ${formatDateBR(seenAt)}` : ''}.{best.config.gpu ? '' : ' Sem placa de vídeo: dá para pôr uma depois.'} O modo Econômico pode sair mais barato e avisa quando há risco.
      </p>
      <Link to={recommendPath(SAMPLE_BUDGET, [], [], SAMPLE_BUYING)} className={styles.sampleLink}>
        Abrir este PC com os links das lojas
      </Link>
    </div>
  )
}

/** Os guias mais procurados, na ordem em que aparecem. */
const POPULAR = ['/pc-gamer-barato', '/pc-ate-2000-reais', '/pc-ate-3000-reais', '/pc-ate-4000-reais', '/melhor-placa-de-video-custo-beneficio', '/processador-com-video-integrado', '/pc-para-trabalho-e-estudo', '/pc-pronto-ou-montar']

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

/** Acorda o servidor assim que a Home abre: no plano gratuito ele dorme, e o primeiro envio esperaria até um minuto. */
function useWakeServer() {
  useEffect(() => {
    // Sem `abort` ao sair: o pedido só precisa chegar, e a página do orçamento aproveita o servidor acordado.
    getHealth().catch(() => {
      // Silencioso: se falhar, o envio mostra o aviso de espera de sempre.
    })
  }, [])
}

export function Component() {
  useDocumentTitle(null)
  useWakeServer()
  const navigate = useNavigate()
  const budget = useBuildBudget()
  const stored = useBuildBuying()
  // Até a pessoa tocar numa opção, vale a última escolha guardada (ou o padrão: Econômico, Jogos). O PIX não aparece
  // aqui, então não vai escondido no endereço: ele se marca na página do orçamento.
  const [chosen, setChosen] = useState<Buying | null>(null)
  const buying = chosen ?? (stored.pix ? { ...stored, pix: false } : stored)
  return (
    <div>
      <section className={`container ${styles.hero}`}>
        <div className={styles.text}>
          <h1 className={styles.title}>O melhor PC que cabe no seu bolso</h1>
          <p className={styles.lead}>Diga quanto dá para gastar. A gente junta as peças, confere se elas combinam e mostra o preço e o link de cada uma.</p>
          <BudgetForm layout="stacked" showPix={false} budgetCents={budget} buying={buying} onBuying={setChosen} onSubmit={(cents, next) => void navigate(recommendPath(cents, [], [], next))} />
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
            <dd>Conferimos pelas fichas se o processador encaixa na placa-mãe, e também a memória, o cooler, o gabinete e a fonte. O que não dá para confirmar aparece como não confirmado. No modo Econômico, um kit barato com alguma dúvida pode aparecer, sempre com o risco escrito.</dd>
          </div>
          <div>
            <dt>O preço tem data</dt>
            <dd>Cada valor foi visto na página da loja ou informado por ela. Depois de 30 dias sem conferir, a peça sai das recomendações.</dd>
          </div>
          <div>
            <dt>Você compra direto na loja</dt>
            <dd>
              Podemos ganhar comissão pelos links, e isso não muda a ordem. <Link to="/como-funciona">Veja as regras</Link>.
            </dd>
          </div>
        </dl>
      </section>

      <div className={`container ${styles.browse}`}>
        <LinkList title="Já tem uma ideia do que quer?" items={POPULAR.flatMap((path) => guides.filter((guide) => guide.path === path))} outsideApp>
          <p className="text-secondary">Listas e comparações prontas, com os preços que vimos nas lojas.</p>
        </LinkList>
      </div>

      <section className={`container ${styles.browse}`} aria-labelledby="titulo-pecas">
        <h2 id="titulo-pecas">Procurar peça por peça</h2>
        <PartLinks />
      </section>
    </div>
  )
}
