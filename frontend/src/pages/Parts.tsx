import { useNavigate } from 'react-router-dom'
import { Alert } from '../components/ui/Alert'
import { Disclosure } from '../components/ui/Disclosure'
import { BenchAction } from '../features/build/BenchAction'
import { benchIds } from '../features/build/buildReducer'
import { useBuildBudget, useBuildDispatch, useBuildSlots } from '../features/build/useBuild'
import { CatalogBrowser } from '../features/catalog/CatalogBrowser'
import { CatalogGate } from '../features/catalog/CatalogGate'
import { BudgetForm } from '../features/recommend/BudgetForm'
import { recommendPath } from '../lib/url'
import { useDocumentTitle } from '../lib/useDocumentTitle'
import styles from './Parts.module.css'

export function Component() {
  useDocumentTitle('Montagem por peças')
  const budget = useBuildBudget()
  const slots = useBuildSlots()
  const dispatch = useBuildDispatch()
  const navigate = useNavigate()
  const pins = benchIds(slots)

  const goToRecommendations = (cents: number) => {
    dispatch({ type: 'setBudget', budgetCents: cents })
    void navigate(recommendPath(cents, pins))
  }

  return (
    <div className={styles.page}>
      <header className="page-header">
        <h1>Montagem por peças</h1>
        <p>Organize na bancada as peças que você quer usar. Escolha uma peça por slot, troque quando quiser e veja a soma dos preços registrados.</p>
      </header>

      <Alert tone="info" live="none" title="O motor verifica as peças enquanto você escolhe">
        A bancada avisa quando duas peças não funcionam juntas e o que ainda não dá para confirmar. O motor não confere tamanho das peças nem conexão do armazenamento: olhe isso na página da loja antes de comprar.
      </Alert>

      <Disclosure summary="Completar a montagem com o motor">
        <div className={styles.bridge}>
          <p className="text-secondary text-sm">
            {pins.length > 0
              ? 'Informe o orçamento e o motor monta o restante do PC mantendo todas as peças que já estão na bancada.'
              : 'Informe o orçamento e o motor recomenda montagens completas com o catálogo atual.'}
          </p>
          <BudgetForm budgetCents={budget} onSubmit={goToRecommendations} submitLabel="Completar montagem" />
        </div>
      </Disclosure>

      <CatalogGate>
        {(data) => <CatalogBrowser data={data} includeAll={false} tabsLabel="Slot da bancada" renderAction={(component) => <BenchAction component={component} />} />}
      </CatalogGate>
    </div>
  )
}
