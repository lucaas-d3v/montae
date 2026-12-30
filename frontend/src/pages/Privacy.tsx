import { Link } from 'react-router-dom'
import { ContactLink } from '../components/ContactLink'
import { COUNTS_VISITS } from '../lib/analytics'
import { searchStores, storeNames } from '../lib/storeSearch'
import { useDocumentTitle } from '../lib/useDocumentTitle'

/** Descreve o que o código faz hoje. Ao incluir analytics, contas ou banco de dados, esta página muda junto. */
export function Component() {
  useDocumentTitle('Privacidade')
  return (
    <div className="container page">
      <div className="prose">
        <header className="page-header">
          <h1>Privacidade</h1>
          <p>O Montaê funciona sem cadastro e não pede nome, e-mail nem dados de pagamento. Esta página explica o pouco que passa por aqui. Atualizada em 30 de dezembro de 2026.</p>
        </header>

        <h2 id="navegador">O que fica no seu navegador</h2>
        <p>As peças da bancada e o orçamento ficam no armazenamento da sessão do navegador (<code>sessionStorage</code>). Eles servem para a bancada continuar montada enquanto você navega, e somem quando você fecha a aba.</p>
        <p>O Montaê não cria cookies e não usa anúncios{COUNTS_VISITS ? '' : ', ferramentas de análise nem pixels'}.</p>

        {COUNTS_VISITS ? (
          <>
            <h2 id="visitas">Como contamos as visitas</h2>
            <p>Para saber quantas pessoas usam o site, uma imagem invisível avisa o <a href="https://www.goatcounter.com/privacy" target="_blank" rel="noopener">GoatCounter<span className="sr-only"> (abre em nova aba)</span></a> quando você abre uma página, recebe uma montagem ou sai para uma loja. Vão junto o endereço da página, sem orçamento nem peças, o site de onde você veio e o nome da campanha, se o link tiver um.</p>
            <p>Quando você sai para uma loja, a contagem diz qual loja, de que tela (a folha da montagem, a página da peça, o catálogo), o tipo da peça e a posição dela na lista, como &quot;Amazon, folha, placa de vídeo, 3ª linha&quot;. Quando você recebe uma montagem, vai a faixa de valor, como &quot;até R$ 2.000&quot;, o modo e o uso que marcou. Nunca vão o valor exato que você digitou, o nome da peça nem qualquer dado seu.</p>
            <p>O GoatCounter recebe seu endereço IP e o tipo de navegador, como qualquer site que entrega uma imagem. Segundo a política dele, o IP não é guardado, e a visita é reconhecida por até 8 horas por um código que não identifica você. Se o seu navegador envia o sinal de "não rastrear", essa contagem só acontece nos guias, como o de PC até R$ 2.000.</p>
          </>
        ) : null}

        <h2 id="servidor">O que chega ao servidor</h2>
        <p>Para recomendar e verificar peças, o site envia ao motor o orçamento e os identificadores das peças escolhidas. Eles são usados para calcular a resposta e não são guardados em banco de dados nem ligados a você.</p>
        <p>Como em qualquer site, o servidor registra acessos: endereço IP, data, página pedida e tipo de navegador. Quando você abre ou recarrega uma página de resultados, o endereço registrado inclui o orçamento. Esses registros servem para manter o site no ar, investigar falhas e conter abuso. O site está hospedado no Render, que processa os acessos em nome do Montaê e pode fazer isso fora do Brasil.</p>

        <h2 id="lojas">Quando você vai para uma loja</h2>
        <p>Os links "visto na" e "Ver na loja", ao lado do preço, passam por um redirecionamento próprio (<code>/r/</code>) antes de abrir a loja registrada no catálogo. Nessa etapa fazemos apenas uma contagem anônima de cliques (identificador da oferta, componente, loja, se o destino é link direto ou de afiliado e data/hora em UTC), sem guardar IP, navegador, origem da visita, cookie nem qualquer dado pessoal.</p>
        {searchStores().length > 0 ? <p>Os botões de busca abrem direto a {storeNames(searchStores(), 'disjunction')}, com o código de afiliado do Montaê e o nome da peça.{searchStores().some(({ name }) => name === 'Shopee') ? <> Na Shopee, o link também leva o nome da tela de onde você saiu (como <code>montae-folha</code>), para o relatório de afiliados separar as vendas por tela.</> : null} Eles não passam pelo nosso servidor.</p> : null}
        <p>Depois do redirecionamento você entra no site de terceiros, que tem a própria política e pode usar cookies. Em um link de afiliado, a loja ou a rede de afiliados identifica que a visita veio do Montaê. Podemos receber relatórios de cliques e vendas, sem o seu nome nem os dados do pagamento. Veja o <Link to="/afiliados">aviso de afiliados</Link>.</p>

        <h2 id="email">Se você escrever para nós</h2>
        <p>Usamos seu e-mail e o conteúdo da mensagem só para responder e resolver o que você pediu.</p>

        <h2 id="direitos">Seus direitos</h2>
        <p>Pela Lei Geral de Proteção de Dados (LGPD), você pode perguntar quais dados seus tratamos e pedir acesso, correção ou exclusão. O responsável é uma pessoa física, no Brasil, que mantém o Montaê. O contato é <ContactLink />.</p>
        <p>Se esta página mudar, a data no início muda junto.</p>
      </div>
    </div>
  )
}
