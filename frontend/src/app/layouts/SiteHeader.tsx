import { Link, NavLink } from 'react-router-dom'
import logo from '../../assets/logo-64.png'
import { Icon } from '../../components/ui/Icon'
import { useBuildBudget, useBuildBuying, useFilledSlotCount } from '../../features/build/useBuild'
import { recommendPath } from '../../lib/url'
import styles from './SiteHeader.module.css'

export function SiteHeader() {
  const filled = useFilledSlotCount()
  const budget = useBuildBudget()
  const buying = useBuildBuying()
  // Voltar ao orçamento reabre a última consulta, em vez de começar do zero.
  const nav = [
    { to: recommendPath(budget, [], [], buying), label: 'Orçamento' },
    { to: '/montar/pecas', label: 'Peças' },
    { to: '/catalogo', label: 'Catálogo' },
    { to: '/como-funciona', label: 'Como funciona' },
  ]
  return (
    <header className={styles.header}>
      <div className={`container ${styles.inner}`}>
        <Link to="/" className={styles.brand} aria-label="Montaê, página inicial">
          <img src={logo} alt="" width={28} height={28} className={styles.logo} />
          <span className={styles.wordmark}>Montaê</span>
        </Link>
        <nav aria-label="Navegação principal" className={styles.nav}>
          {nav.map((item) => (
            <NavLink key={item.label} to={item.to} className={({ isActive }) => `${styles.link} ${isActive ? styles.active : ''}`}>
              {item.label}
            </NavLink>
          ))}
        </nav>
        <Link to="/montar/pecas" className={styles.bench} aria-label={`Bancada: ${filled} ${filled === 1 ? 'peça escolhida' : 'peças escolhidas'}`}>
          <Icon name="bench" size={18} />
          <span className="num">{filled}</span>
        </Link>
      </div>
    </header>
  )
}
