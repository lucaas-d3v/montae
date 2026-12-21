import { useNavigate } from 'react-router-dom'
import { Alert } from '../components/ui/Alert'
import { Disclosure } from '../components/ui/Disclosure'
import { BenchAction } from '../features/build/BenchAction'
import { useBuildBudget, useBuildDispatch } from '../features/build/useBuild'
import { CatalogBrowser } from '../features/catalog/CatalogBrowser'
import { CatalogGate } from '../features/catalog/CatalogGate'
import { BudgetForm } from '../features/recommend/BudgetForm'
import { useDocumentTitle } from '../lib/useDocumentTitle'
import styles from './Parts.module.css'

export function Component() {
  useDocumentTitle('Montagem por peças')
  const budget = useBuildBudget()
  const dispatch = useBuildDispatch()
  const navigate = useNavigate()

  const goToRecommendations = (cents: number) => {
    dispatch({ type: 'setBudget', budgetCents: cents })
    void navigate(`/montar/orcamento?orcamento=${cents}`)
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

      <Disclosure summary="Comparar com as recomendações do motor">
        <div className={styles.bridge}>
          <p className="text-secondary text-sm">
            O motor recomenda por orçamento e a API ainda não recebe estas peças como requisito obrigatório. Na página de resultados, cada configuração indica apenas quantas peças da sua bancada aparecem nela.
          </p>
          <BudgetForm budgetCents={budget} onSubmit={goToRecommendations} submitLabel="Ver recomendações" />
        </div>
      </Disclosure>

      <CatalogGate>
        {(data) => <CatalogBrowser data={data} includeAll={false} tabsLabel="Slot da bancada" renderAction={(component) => <BenchAction component={component} />} />}
      </CatalogGate>
    </div>
  )
}
