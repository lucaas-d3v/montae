import { Link } from 'react-router-dom'
import { ContactLink } from '../components/ContactLink'
import { searchStores, storeNames } from '../lib/storeSearch'
import { useDocumentTitle } from '../lib/useDocumentTitle'

export function Component() {
  useDocumentTitle('Aviso de afiliados')
  return (
    <div className="container page">
      <div className="prose">
        <header className="page-header">
          <h1>Aviso de afiliados</h1>
          <p>Alguns links do Montaê para lojas podem ser links de afiliado. Se você comprar por um deles, o Montaê pode receber uma comissão da loja, e você não paga nada a mais por isso.</p>
        </header>

        <h2 id="recomendacoes">Comissão não muda a recomendação</h2>
        <p>O Montaê acompanha os preços de um conjunto de lojas e, entre elas, prefere listar as que pagam comissão. Quando a mesma peça custa exatamente o mesmo em duas lojas, fica o link da que paga. Um centavo a mais já perde a vaga. A comissão não muda a ordem das montagens nem a compatibilidade: as peças são escolhidas por compatibilidade, adequação da fonte, preço, estoque e orçamento, do mesmo jeito com ou sem comissão. Nenhuma loja paga para aparecer ou subir na lista.</p>
        <p>Quando falamos em menor preço, é o menor entre as lojas que acompanhamos, não o de toda a internet. As regras estão em <Link to="/como-funciona">Como funciona</Link>.</p>

        {searchStores().length > 0 ? (
          <>
            <h2 id="busca">Botões {storeNames(searchStores())}</h2>
            <p>Quando conferimos um anúncio da peça na loja, o botão vai direto nele e, se o valor for outro, mostra quanto é. Sem anúncio conferido, ele abre a busca. Nos dois casos o link é de afiliado. Os botões aparecem com mais destaque que o link da loja onde vimos o preço porque pagam comissão. Eles não mudam a peça indicada, que continua sendo escolhida pelo menor preço entre as lojas que acompanhamos. Compare antes de comprar.{searchStores().some(({ name }) => name === 'Amazon') ? ' Como associado da Amazon, o Montaê recebe por compras qualificadas.' : ''}</p>
          </>
        ) : null}

        <h2 id="precos">Preço e estoque</h2>
        <p>O preço mostrado foi observado na data indicada e pode ter mudado. Vale sempre o que a loja mostrar na hora da compra. Ofertas são válidas enquanto durarem os estoques.</p>

        <h2 id="compra">Quem vende é a loja</h2>
        <p>O Montaê não vende, não entrega e não processa pagamentos. Pedido, garantia, troca e devolução são com a loja ou com o vendedor do anúncio. Em lojas com marketplace, confira quem é o vendedor antes de comprar.</p>

        <h2 id="contato">Dúvidas</h2>
        <p>Se um link levar ao produto errado ou você quiser saber se ele é de afiliado, escreva para <ContactLink />.</p>
      </div>
    </div>
  )
}
