import styles from './Skeleton.module.css'

interface SkeletonProps {
  width?: string
  height?: string
  className?: string
  /** Linhas de texto empilhadas. */
  lines?: number
}

export function Skeleton({ width = '100%', height = '1em', className, lines }: SkeletonProps) {
  if (lines && lines > 1) {
    return (
      <div className={className} aria-hidden="true">
        {Array.from({ length: lines }, (_, index) => (
          <span key={index} className={styles.line} style={{ width: index === lines - 1 ? '60%' : width, height }} />
        ))}
      </div>
    )
  }
  return <span className={[styles.line, className].filter(Boolean).join(' ')} style={{ width, height }} aria-hidden="true" />
}
