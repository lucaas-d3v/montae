import type { ComponentType } from '../../api/dto'
import { CATEGORY_LABELS } from '../../lib/labels'
import styles from './ComponentImage.module.css'

const FALLBACKS: Record<ComponentType, string> = {
  cpu: '/img/products/fallback-cpu.svg',
  motherboard: '/img/products/fallback-motherboard.svg',
  ram: '/img/products/fallback-ram.svg',
  storage: '/img/products/fallback-storage.svg',
  gpu: '/img/products/fallback-gpu.svg',
  cooler: '/img/products/fallback-cooler.svg',
  case: '/img/products/fallback-case.svg',
  psu: '/img/products/fallback-psu.svg',
  other: '/img/products/fallback-other.svg',
}

interface ComponentImageProps {
  type: ComponentType
  size?: number
  className?: string
}

/**
 * Ilustração por categoria. As fotos do catálogo vêm de páginas de lojas e não têm autorização de
 * redistribuição comprovada (pendência B6), então `image_url` não é exibido.
 */
export function ComponentImage({ type, size = 72, className }: ComponentImageProps) {
  return (
    <img
      src={FALLBACKS[type]}
      width={size}
      height={size}
      loading="lazy"
      decoding="async"
      alt={`Ilustração da categoria ${CATEGORY_LABELS[type]}`}
      className={[styles.image, className].filter(Boolean).join(' ')}
    />
  )
}
