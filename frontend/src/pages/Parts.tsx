import { useNavigate } from 'react-router-dom'
import { Alert } from '../components/ui/Alert'
import { Disclosure } from '../components/ui/Disclosure'
import { BenchAction } from '../features/build/BenchAction'
import { MANUAL_NOTICE } from '../features/build/manualNotice'
import { benchIds } from '../features/build/buildReducer'
import { useBuildBudget, useBuildDispatch, useBuildOrigin, useBuildSlots, useEvaluatedBudget } from '../features/build/useBuild'
import { CatalogBrowser } from '../features/catalog/CatalogBrowser'
import { CatalogGate } from '../features/catalog/CatalogGate'
import { BudgetForm } from '../features/recommend/BudgetForm'
import { recommendPath } from '../lib/url'
import { useDocumentTitle } from '../lib/useDocumentTitle'
import styles from './Parts.module.css'

export function Component() {
  useDocumentTitle('Montagem por peças')
  const budget = useBuildBudget()
  const dispatch = useBuildDispatch()
  const pins = benchIds(useBuildSlots())
  const origin = useBuildOrigin()
  const evaluated = useEvaluatedBudget() !== null || (origin.type === 'config' && pins.length > 0)
  const navigate = useNavigate()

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

      {evaluated ? null : (
        <Alert tone="warning" live="none" title={MANUAL_NOTICE}>
          As peças ficam organizadas na bancada, mas ainda não se sabe se funcionam juntas. O motor verifica soquete, memória e fonte e completa o que falta.
        </Alert>
      )}

      <Disclosure summary="Completar a montagem com o motor">
        <div className={styles.bridge}>
          <p className="text-secondary text-sm">
            O motor usa todas as peças da bancada como requisito e escolhe o resto dentro do orçamento, com as mesmas regras de compatibilidade, fonte e preço.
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
