import { Link, useNavigate } from 'react-router-dom'
import type { ComponentType } from '../api/dto'
import { ButtonLink } from '../components/ui/Button'
import { Icon, type IconName } from '../components/ui/Icon'
import { Skeleton } from '../components/ui/Skeleton'
import { useCatalog } from '../features/catalog/catalogStore'
import { componentPrice } from '../features/catalog/price'
import { BudgetForm } from '../features/recommend/BudgetForm'
import { useBuildBudget } from '../features/build/useBuild'
import { SLOT_ORDER } from '../lib/ids'
import { CATEGORY_PLURAL } from '../lib/labels'
import { useDocumentTitle } from '../lib/useDocumentTitle'
import { BenchSchematic } from './BenchSchematic'
import styles from './Home.module.css'

function CatalogStrip() {
  const catalog = useCatalog()
  if (catalog.status === 'error') {
    return <p className="text-secondary text-sm">O catálogo não respondeu agora. Você ainda pode ler como o Montaê funciona.</p>
  }
  if (catalog.status !== 'ready') {
    return (
      <div className={styles.strip} role="status" aria-label="Carregando categorias do catálogo">
        {SLOT_ORDER.map((slot) => (
          <div key={slot} className={styles.stripItem}>
            <Skeleton width="70%" />
          </div>
        ))}
      </div>
    )
  }
  const { components, catalog: info } = catalog.data
  if (components.length === 0) {
    return <p className="text-secondary text-sm">O catálogo está {info.state === 'empty' ? 'vazio' : 'indisponível'} no momento.</p>
  }
  const counts = new Map<ComponentType, { total: number; priced: number }>()
  for (const component of components) {
    const entry = counts.get(component.component_type) ?? { total: 0, priced: 0 }
    entry.total += 1
    if (componentPrice(component)) entry.priced += 1
    counts.set(component.component_type, entry)
  }
  return (
    <ul className={styles.strip}>
      {SLOT_ORDER.filter((slot) => counts.has(slot)).map((slot) => {
        const entry = counts.get(slot)
        return (
          <li key={slot}>
            <Link className={styles.stripItem} to={`/catalogo?tipo=${slot}`}>
              <Icon name={slot as IconName} size={22} className={styles.stripIcon} />
              <span className={styles.stripName}>{CATEGORY_PLURAL[slot]}</span>
              <span className={`${styles.stripCount} num`}>
                {entry?.total} {entry?.total === 1 ? 'item' : 'itens'} · {entry?.priced} com preço
              </span>
            </Link>
          </li>
        )
      })}
    </ul>
  )
}

const TRUST: ReadonlyArray<{ icon: IconName; title: string; text: string }> = [
  { icon: 'question', title: 'Desconhecido não vira verde', text: 'Sem dado publicado, a compatibilidade fica como não confirmada. O motor não presume.' },
  { icon: 'estimate', title: 'Estimativa com esse nome', text: 'A adequação da fonte é um cálculo documentado, com a origem de cada valor à vista.' },
  { icon: 'check', title: 'Preço com loja e data', text: 'Todo preço mostra onde e quando foi observado. Preço antigo não é recomendado.' },
  { icon: 'external', title: 'A compra é na loja', text: 'Sem estoque, sem checkout. Você sai do Montaê sabendo para onde vai.' },
]

export function Component() {
  useDocumentTitle(null)
  const navigate = useNavigate()
  const budget = useBuildBudget()
  return (
    <div>
      <section className={styles.hero}>
        <div className={`container ${styles.heroInner}`}>
          <div className={styles.heroText}>
            <h1 className={styles.heroTitle}>Monte seu PC com inteligência.</h1>
            <p className={styles.heroLead}>
              Comece pelo orçamento ou pelas peças. O Montaê mostra o que foi confirmado, o que ainda não dá para garantir e onde cada peça foi encontrada em lojas brasileiras.
            </p>
            <div className={styles.heroForm}>
              <BudgetForm budgetCents={budget} submitLabel="Começar com orçamento" onSubmit={(cents) => void navigate(`/montar/orcamento?orcamento=${cents}`)} />
            </div>
            <div className={styles.heroActions}>
              <ButtonLink to="/montar/pecas" size="lg" iconEnd="arrow-right">
                Começar com peças
              </ButtonLink>
              <Link to="/catalogo" className={styles.heroLink}>
                Explorar o catálogo
              </Link>
            </div>
          </div>
          <div className={styles.heroVisual}>
            <BenchSchematic />
          </div>
        </div>
      </section>

      <section className="container" aria-labelledby="titulo-categorias">
        <div className={styles.sectionHead}>
          <h2 id="titulo-categorias">Os oito slots da bancada</h2>
          <p>Contagens lidas agora do catálogo.</p>
        </div>
        <CatalogStrip />
      </section>

      <section className="container" aria-labelledby="titulo-caminhos">
        <div className={styles.sectionHead}>
          <h2 id="titulo-caminhos">Dois jeitos de começar</h2>
        </div>
        <div className={styles.paths}>
          <div className={styles.path}>
            <p className={`${styles.pathTag} mono`}>ORÇAMENTO</p>
            <h3>O motor monta para você</h3>
            <ol className={styles.steps}>
              <li>Você informa quanto quer gastar.</li>
              <li>O motor combina as peças do catálogo em PCs completos.</li>
              <li>Você vê as recomendadas, as que estão em revisão e o porquê de cada uma.</li>
            </ol>
            <Link to="/montar/orcamento">Montar por orçamento</Link>
          </div>
          <div className={styles.path}>
            <p className={`${styles.pathTag} mono`}>PEÇAS</p>
            <h3>Você organiza na bancada</h3>
            <ol className={styles.steps}>
              <li>Você escolhe uma peça por slot, direto do catálogo.</li>
              <li>A bancada soma os preços registrados e verifica a compatibilidade em tempo real.</li>
              <li>Se quiser, informe um orçamento e o motor completa o restante mantendo suas peças.</li>
            </ol>
            <Link to="/montar/pecas">Montar por peças</Link>
          </div>
        </div>
      </section>

      <section className="container" aria-labelledby="titulo-confianca">
        <div className={styles.sectionHead}>
          <h2 id="titulo-confianca">O que você pode esperar</h2>
          <p>
            <Link to="/como-funciona">Veja como o motor funciona</Link> e quais são as limitações atuais.
          </p>
        </div>
        <ul className={styles.trust}>
          {TRUST.map((item) => (
            <li key={item.title} className={styles.trustItem}>
              <Icon name={item.icon} size={20} className={styles.trustIcon} />
              <div>
                <h3 className={styles.trustTitle}>{item.title}</h3>
                <p className={styles.trustText}>{item.text}</p>
              </div>
            </li>
          ))}
        </ul>
      </section>
    </div>
  )
}
