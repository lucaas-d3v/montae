import type { ComponentOut } from '../../api/dto'
import { Button, type ButtonProps } from '../../components/ui/Button'
import { slotOf } from '../../lib/ids'
import { unconfirmedNoteId } from '../catalog/buildStatus'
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
      <Button size={size} variant="secondary" icon="trash" aria-label={`Remover da bancada: ${component.short_name}`} onClick={() => dispatch({ type: 'removeSlot', slot, name: component.short_name })}>
        Remover da bancada
      </Button>
    )
  }
  const replacing = currentId !== undefined
  return (
    <Button
      size={size}
      variant={replacing || size === 'sm' ? 'secondary' : 'primary'}
      icon="plus"
      aria-describedby={unconfirmedNoteId(component)}
      aria-label={`${replacing ? 'Substituir na bancada' : 'Adicionar à bancada'}: ${component.short_name}`}
      onClick={() => dispatch({ type: 'setSlot', slot, componentId: component.id, name: component.short_name })}
    >
      {replacing ? 'Substituir na bancada' : 'Adicionar à bancada'}
    </Button>
  )
}
