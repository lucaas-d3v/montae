import type { ComponentOut } from '../../api/dto'
import { Button, type ButtonProps } from '../../components/ui/Button'
import { slotOf } from '../../lib/ids'
import { useBuildDispatch, useSlotComponentId } from './useBuild'

interface BenchActionProps {
  component: ComponentOut
  size?: ButtonProps['size']
}

/** Coloca, troca ou remove o componente do slot da sua categoria. */
export function BenchAction({ component, size = 'sm' }: BenchActionProps) {
  const slot = slotOf(component.component_type)
  if (!slot) return null
  return <BenchActionButton component={component} slot={slot} size={size} />
}

function BenchActionButton({ component, slot, size }: BenchActionProps & { slot: NonNullable<ReturnType<typeof slotOf>> }) {
  const currentId = useSlotComponentId(slot)
  const dispatch = useBuildDispatch()
  const isSelected = currentId === component.id
  if (isSelected) {
    return (
      <Button size={size} variant="secondary" icon="trash" aria-label={`Remover da bancada: ${component.name}`} onClick={() => dispatch({ type: 'removeSlot', slot, name: component.name })}>
        Remover da bancada
      </Button>
    )
  }
  const replacing = currentId !== undefined
  return (
    <Button
      size={size}
      variant={replacing ? 'secondary' : 'primary'}
      icon="plus"
      aria-label={`${replacing ? 'Substituir na bancada' : 'Adicionar à bancada'}: ${component.name}`}
      onClick={() => dispatch({ type: 'setSlot', slot, componentId: component.id, name: component.name })}
    >
      {replacing ? 'Substituir na bancada' : 'Adicionar à bancada'}
    </Button>
  )
}
