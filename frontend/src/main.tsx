import { StrictMode } from 'react'
import { flushSync } from 'react-dom'
import { createRoot } from 'react-dom/client'
import { RouterProvider } from 'react-router-dom'
import { Providers } from './app/providers'
import { createAppRouter } from './app/router'
import { entry } from './lib/entry'
import '@fontsource-variable/archivo/wdth.css'
import './styles/tokens.css'
import './styles/reset.css'
import './styles/base.css'

const root = document.getElementById('root')
if (!root) throw new Error('Elemento #root não encontrado')

const router = createAppRouter()
const app = (
  <StrictMode>
    <Providers>
      <RouterProvider router={router} />
    </Providers>
  </StrictMode>
)

/** O módulo da página é carregado à parte; até lá, o React só teria uma tela vazia para mostrar. */
function pageLoaded(): Promise<void> {
  return new Promise((resolve) => {
    if (router.state.initialized) return resolve()
    const stop = router.subscribe((state) => {
      if (!state.initialized) return
      stop()
      resolve()
    })
  })
}

/** Rádios e caixas do formulário de orçamento cuja escolha a pessoa pode ter feito antes de o JavaScript chegar. */
const CHOICES = ['uso', 'modo', 'pagar'] as const

/**
 * Troca o HTML do build pela mesma página, agora viva, de uma vez só: nada some nem pula no meio. Não é hidratação, porque
 * a bancada da sessão, a query string e o preço do dia fazem a primeira tela do React ser diferente da do build.
 */
function takeOver(container: HTMLElement): void {
  const valueField = 'input[name="valor"]'
  const typing = container.querySelector<HTMLInputElement>(valueField)
  const typed = typing?.value ?? ''
  const focused = typing !== null && document.activeElement === typing
  // Só o que a pessoa mudou no HTML do build (diferente do `checked` que veio nele). O resto o React desenha pelo endereço,
  // que pode trazer outra escolha (`?modo=seguro`) e não pode ser desfeita aqui.
  const changed = new Map<string, string[]>()
  for (const name of CHOICES) {
    const inputs = [...container.querySelectorAll<HTMLInputElement>(`input[name="${name}"]`)]
    if (inputs.some((input) => input.checked !== input.defaultChecked)) changed.set(name, inputs.filter((input) => input.checked).map((input) => input.value))
  }
  const scroll = window.scrollY
  flushSync(() => createRoot(container).render(app))
  // Sem rolagem ainda, vale a do React Router: o topo ou a âncora do endereço.
  if (scroll > 0) window.scrollTo(0, scroll)
  // Só agora a rolagem suave é ligada (`base.css`): uma animação em curso continuaria depois da troca e passaria do ponto.
  delete container.dataset['path']

  // Um clique de verdade passa pelo `onChange` do React, que guarda a escolha como se a pessoa tivesse tocado agora.
  for (const [name, wanted] of changed) {
    for (const input of container.querySelectorAll<HTMLInputElement>(`input[name="${name}"]`)) {
      if (input.checked !== wanted.includes(input.value) && (input.type === 'checkbox' || !input.checked)) input.click()
    }
  }

  const field = container.querySelector<HTMLInputElement>(valueField)
  if (!field) return
  if (typed !== '') {
    // O React só percebe um valor escrito pelo setter nativo, seguido do evento.
    Object.getOwnPropertyDescriptor(HTMLInputElement.prototype, 'value')?.set?.call(field, typed)
    field.dispatchEvent(new Event('input', { bubbles: true }))
  }
  if (focused) field.focus({ preventScroll: true })
}

if (entry) void pageLoaded().then(() => takeOver(root))
else createRoot(root).render(app)
