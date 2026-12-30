import { Link } from 'react-router-dom'
import { ContactLink } from '../components/ContactLink'
import { useDocumentTitle } from '../lib/useDocumentTitle'

export function Component() {
  useDocumentTitle('Contato')
  return (
    <div className="container page">
      <div className="prose">
        <header className="page-header">
          <h1>Contato</h1>
          <p>
            Escreva para <ContactLink />.
          </p>
        </header>

        <h2 id="erro">Achou um erro?</h2>
        <p>Preço errado, link que leva a outro produto ou peças que não funcionam juntas: conte o que aconteceu e inclua o endereço da página. Isso ajuda a corrigir mais rápido.</p>

        <h2 id="quem">Quem faz</h2>
        <p>O Montaê é feito por uma pessoa só, no Brasil. O código e o catálogo são públicos: <a href="https://github.com/lucaas-d3v/montae" target="_blank" rel="noopener">github.com/lucaas-d3v/montae</a>.</p>

        <h2 id="pedido">É sobre uma compra?</h2>
        <p>O Montaê não vende peças e não tem acesso ao seu pedido. Entrega, pagamento, troca e garantia são com a loja onde você comprou.</p>

        <h2 id="lojas">Lojas e programas de afiliados</h2>
        <p>O mesmo e-mail serve para falar sobre parcerias. Antes, veja o <Link to="/afiliados">aviso de afiliados</Link>: comissão não altera as recomendações.</p>

        <h2 id="dados">Seus dados</h2>
        <p>Para pedidos sobre dados pessoais, veja a página de <Link to="/privacidade">privacidade</Link>.</p>
      </div>
    </div>
  )
}
