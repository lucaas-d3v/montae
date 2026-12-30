import { Link } from 'react-router-dom'
import { ContactLink } from '../components/ContactLink'
import { useDocumentTitle } from '../lib/useDocumentTitle'

/** O que o Montaê faz e o que não faz. Sem cláusula que exonera: o CDC (art. 51, I) a anula. */
export function Component() {
  useDocumentTitle('Termos de uso')
  return (
    <div className="container page">
      <div className="prose">
        <header className="page-header">
          <h1>Termos de uso</h1>
          <p>O que o Montaê faz por você, o que ele não faz e como falar com a gente.</p>
        </header>

        <h2 id="servico">O que é o Montaê</h2>
        <p>Um site gratuito que junta peças de computador em PCs completos, pelo valor que você diz ter. Ele recomenda e mostra onde vimos cada preço. Não vende, não entrega e não recebe pagamento.</p>

        <h2 id="conferencia">O que a gente confere</h2>
        <p>Só o que está escrito em <Link to="/como-funciona">Como funciona</Link>, com as fichas dos fabricantes e das lojas. Quando falta uma informação, o PC aparece como não confirmado ou com o risco escrito. O que não conferimos também está lá: olhe esses pontos na página da loja antes de comprar.</p>

        <h2 id="precos">Preços</h2>
        <p>Cada preço tem a data em que foi visto e pode ter mudado. Vale o que a loja mostrar na hora da compra.</p>

        <h2 id="compra">A sua compra</h2>
        <p>O contrato é entre você e a loja ou o vendedor do anúncio. Entrega, garantia, troca e devolução são com eles. Em compra pela internet, o Código de Defesa do Consumidor dá 7 dias depois de receber para desistir (art. 49).</p>

        <h2 id="comissao">Como o site se paga</h2>
        <p>Podemos receber comissão por compras feitas pelos links de loja. Ela não muda quais peças entram nem a ordem dos PCs. Veja o <Link to="/afiliados">aviso de afiliados</Link>.</p>

        <h2 id="erros">Erros</h2>
        <p>Achou um? Escreva para <ContactLink />. O que confirmamos é corrigido no site, e o que pode ter afetado uma compra entra na lista de <Link to="/como-funciona#correcoes">correções</Link>.</p>

        <h2 id="dados">Seus dados</h2>
        <p>Não há cadastro. O que o site usa está em <Link to="/privacidade">Privacidade</Link>.</p>

        <h2 id="lei">Lei</h2>
        <p>Valem as leis brasileiras, incluindo o Código de Defesa do Consumidor. Nada aqui tira um direito seu.</p>
      </div>
    </div>
  )
}
