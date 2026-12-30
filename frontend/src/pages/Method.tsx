import { Link } from 'react-router-dom'
import { useCatalog } from '../features/catalog/catalogStore'
import { useDocumentTitle } from '../lib/useDocumentTitle'

/** Texto baseado em `docs/API_CONTRACT.md` e nas constantes de `backend/src/domain/power.rs`. */
export function Component() {
  useDocumentTitle('Como funciona')
  const catalog = useCatalog()
  const freshDays = catalog.status === 'ready' ? catalog.data.catalog.fresh_price_days : null
  const maxAge = catalog.status === 'ready' ? catalog.data.catalog.max_price_age_days : null
  const freshText = freshDays !== null ? `${freshDays} dias` : 'uma semana'
  const windowText = maxAge !== null ? `${maxAge} dias` : 'um mês'

  return (
    <div className="container page">
      <div className="prose">
        <header className="page-header">
          <h1>Como o Montaê funciona</h1>
          <p>O que a gente confere, o que não confere e como escolhemos os PCs.</p>
        </header>

        <h2 id="orcamento">Como as opções são escolhidas</h2>
        <p>Você diz quanto quer gastar. O Montaê junta as peças do catálogo em PCs completos e mostra até três:</p>
        <ul>
          <li><strong>Mais em conta</strong>: o de menor preço que ainda entrega pelo menos 60% da nota do melhor, ou quase a mesma nota. Se o melhor tem placa de vídeo para jogos, ele também tem. Entre os que servem, preferimos o que não traz mais riscos que o melhor.</li>
          <li><strong>Equilibrado</strong>: o que rende mais pelo que custa entre os outros dois, com pelo menos 16 GB de RAM e 480 GB de SSD.</li>
          <li><strong>Melhor</strong>: a maior nota que cabe no seu valor, sem pagar mais de R$ 1.000 por ponto a mais. Em empate, ganha o de menor preço.</li>
        </ul>
        <p>Uma opção só aparece se for melhor que a mais barata que ela. Por isso, em alguns valores você vê uma ou duas. Quando o PC mais barato de todos rende bem menos ou traz mais risco, ele não vira opção, mas aparece logo abaixo, com o preço, o risco e o link.</p>
        <p>Um PC só entra nas opções quando tem compatibilidade confirmada, fonte adequada pela estimativa, todas as peças em estoque quando vimos, preços dentro da validade e total dentro do valor. O que não passa em algum ponto fica em "Com ressalva", com o motivo.</p>
        <p><strong>A exceção são os kits do modo Econômico.</strong> Alguns anúncios vendem processador e placa-mãe juntos por muito menos, mas não dizem uma medida, ou o fabricante só garante o par com uma BIOS beta. Esses PCs entram nas opções com o risco escrito antes do total, e nunca como confirmados. O modo Seguro não mostra nenhum deles.</p>

        <h2 id="desempenho">A nota de desempenho</h2>
        <p>A nota soma placa de vídeo (60%), processador (20%), memória RAM (12%) e SSD (8%). Ela serve para comparar os PCs entre si, pensando em jogos e uso geral.</p>
        <p>Uma placa muito acima do processador não rende tudo o que pode, porque espera por ele. Por isso, a parte dela que passa desse limite não soma pontos, e um PC assim só vira opção se você já tem essas peças ou pediu por elas. Aí ele vem com um aviso.</p>
        <p>Também não vale economizar demais no resto. Um SSD com menos de 240 GB só aparece nas opções no PC mais barato de todos, porque o Windows e um jogo grande já enchem o disco. Em PC para jogos com placa de vídeo, ele só entra se nada maior couber no seu valor ou se você já tiver um. E uma placa de vídeo intermediária ou melhor não soma todos os pontos com menos de 16 GB de RAM, que é o que muitos jogos novos pedem.</p>
        <p>Se você escolher <strong>Estudo e trabalho</strong>, a placa de vídeo não conta: a nota soma processador (60%), memória RAM (24%) e SSD (16%). Uma placa só entra quando o processador precisa dela para ter imagem. Quem edita vídeo ou trabalha com 3D deve usar Jogos, porque esses programas usam a placa.</p>
        <p>A classificação de cada processador e placa de vídeo é uma avaliação nossa, feita a partir das fichas e de análises publicadas. Não é um teste nosso nem uma previsão de quadros por segundo. Para edição de vídeo ou servidor, a melhor escolha pode ser outra.</p>

        <h2 id="compatibilidade">O que conferimos entre as peças</h2>
        <ul>
          <li>Processador e placa-mãe: soquete, o encaixe do processador na placa, e a lista de processadores aceitos pela placa. Quando ela exige uma versão mínima da BIOS, avisamos junto do PC.</li>
          <li>Memória e placa-mãe: tipo, quantidade de encaixes e suporte a memória ECC registrada.</li>
          <li>Cooler e processador: soquete e, quando a ficha informa, capacidade de resfriamento.</li>
          <li>Gabinete e placa-mãe: formato.</li>
          <li>Cooler e gabinete: altura.</li>
          <li>Cooler da caixa: só contamos quando o anúncio do processador diz que ele vem junto. Nesse caso, o total não soma outro.</li>
          <li>Placa de vídeo: interface PCI Express e, quando a loja informa, se o comprimento cabe no gabinete. Sem a medida, o PC sai com um aviso e o limite do gabinete.</li>
        </ul>
        <p>Se a ficha mostra que duas peças não funcionam juntas, o PC é descartado. Se falta informação, ele aparece como não confirmado: não damos como certo o que não vimos.</p>
        <p><strong>Não conferimos</strong> o tamanho da fonte, a altura da memória, os canais de memória nem o tipo de conexão do SSD. Olhe essas medidas na página da loja antes de comprar.</p>

        <h2 id="fonte">Como avaliamos a fonte</h2>
        <p>É uma estimativa, não uma medição. Somamos o consumo publicado do processador e da placa de vídeo com valores fixos para o resto (placa-mãe 30 W; cada memória, SSD, cooler e gabinete 5 W) e acrescentamos 30% de folga. A fonte precisa ter pelo menos essa potência. Quando o fabricante da placa de vídeo publica uma potência mínima de fonte, ela também vale: a conta não enxerga picos rápidos de consumo, e essa recomendação cobre.</p>
        <p>Sem o consumo publicado de alguma peça, a fonte aparece como não avaliada.</p>

        <h2 id="precos">Preços</h2>
        <p>Cada preço foi lido na página da loja ou informado por ela, na data indicada. Não é cotação em tempo real.</p>
        <p>Até {freshText}, o preço aparece sem aviso. Entre {freshText} e {windowText}, aparece com o aviso "Preço visto em DD/MM, confira na loja". Depois de {windowText}, a peça sai das recomendações.</p>
        <p>O total usa o preço normal, e o valor no PIX aparece à parte. Se você marcar que vai pagar no PIX, a conta e a escolha da loja passam a usar esse valor; a peça cuja loja não informa um entra pelo preço normal. Em peça importada, o total já inclui o imposto estimado; o valor final aparece no pagamento da loja.</p>

        <h2 id="lojas">Lojas e comissão</h2>
        <p>O Montaê não vende peças, não tem estoque e não recebe pagamentos. O link ao lado de cada preço passa por <code>/r/</code>, que conta o clique sem guardar IP nem dado pessoal e abre o anúncio.</p>
        <p>Podemos receber comissão por compras feitas pelos links de lojas parceiras. Ela não entra na nota nem muda a ordem. Veja o <Link to="/afiliados">aviso de afiliados</Link>.</p>

        <h2 id="correcoes">Correções</h2>
        <p>O que estava errado no site e podia afetar uma compra, do mais novo para o mais antigo:</p>
        <ul>
          <li><strong>30/12/2026:</strong> a Vinik RX 580 aparecia como uma RX 580 comum. Ela é a versão 2048SP, mais fraca. Corrigimos o nome e a nota dela.</li>
          <li><strong>24/12/2026:</strong> alguns PCs de jogos vinham com placa de vídeo atual e 8 GB de RAM, que seguram a placa. Agora eles pedem 16 GB quando cabe no valor.</li>
        </ul>
        <p>Achou outro erro? <Link to="/contato#erro">Conte para a gente</Link>.</p>

        <h2 id="limitacoes">O que ainda não fazemos</h2>
        <ul>
          <li>Cada PC usa um SSD só. A memória é um pente ou dois iguais.</li>
          <li>O catálogo é pequeno, e nem toda loja está nele.</li>
          <li>Não há conta: as peças da bancada ficam guardadas só nesta sessão do navegador.</li>
          <li>As ilustrações mostram o tipo de peça, porque ainda não temos autorização para usar fotos.</li>
        </ul>
      </div>
    </div>
  )
}
