import type { ComponentType } from '../api/dto'

/** Slots da bancada, na ordem canônica de apresentação do produto. */
export const SLOT_ORDER = ['cpu', 'motherboard', 'ram', 'storage', 'gpu', 'cooler', 'case', 'psu'] as const
export type Slot = (typeof SLOT_ORDER)[number]

export function isSlot(value: string): value is Slot {
  return (SLOT_ORDER as readonly string[]).includes(value)
}

export function slotOf(type: ComponentType): Slot | null {
  return isSlot(type) ? type : null
}
