import { describe, expect, it } from 'vitest'
import { parseCatalogResponse } from '../../api/guards'
import catalogFixture from '../../test/fixtures/catalog.json'
import { illustrationFor } from './illustration'

const { components } = parseCatalogResponse(catalogFixture)
const file = (id: string) => illustrationFor(components.find((component) => component.id === id)!).file
const drawings = Object.keys(import.meta.glob('../../../public/img/products/*.svg')).map((path) => path.split('/').at(-1))

describe('desenho da peça', () => {
  it('todo desenho usado no catálogo existe', () => {
    for (const component of components) expect(drawings, component.id).toContain(`${illustrationFor(component).file}.svg`)
  })

  it('segue a ficha quando ela muda o formato', () => {
    expect(file('ram-lexar-ld4au008g-b3200gsst')).toBe('memoria')
    expect(file('ram-lexar-ld4au008g-b3200gsst-x2')).toBe('memoria-dois-pentes')
    expect(file('ssd-kingston-nv3-500')).toBe('ssd-m2')
    expect(file('ssd-kingston-sa400s37-480g')).toBe('ssd-sata')
    expect(file('cooler-brazilpc-cl-823')).toBe('cooler-baixo')
    expect(file('cooler-cm-hyper-212-spectrum-v3')).toBe('cooler-torre')
  })
})
