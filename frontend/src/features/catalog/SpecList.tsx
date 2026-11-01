import { DefinitionList } from '../../components/ui/DefinitionList'
import { groupSpecs } from './specGroups'
import styles from './SpecList.module.css'

export function SpecList({ specs }: { specs: Record<string, string> }) {
  const groups = groupSpecs(specs)
  if (groups.length === 0) {
    return <p className="text-secondary text-sm">Nenhuma especificação registrada para este componente.</p>
  }
  return (
    <div className={styles.groups}>
      {groups.map((group) => (
        <section key={group.title}>
          <h3 className={styles.title}>{group.title}</h3>
          <DefinitionList items={group.items} />
        </section>
      ))}
    </div>
  )
}
