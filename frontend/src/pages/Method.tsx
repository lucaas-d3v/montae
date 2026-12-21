import { Link } from 'react-router-dom'
import { useCatalog } from '../features/catalog/catalogStore'
import { useDocumentTitle } from '../lib/useDocumentTitle'

/** Texto baseado em `docs/API_CONTRACT.md` e nas constantes de `backend/src/domain/power.rs`. */
export function Component() {
  useDocumentTitle('Como funciona')
  const catalog = useCatalog()
  const freshDays = catalog.status === 'ready' ? catalog.data.catalog.fresh_price_days : null
  const maxAge = catalog.status === 'ready' ? catalog.data.catalog.max_price_age_days : null
  const freshText = freshDays !== null ? `${freshDays} dias` : 'a janela recente configurada no backend'
  const windowText = maxAge !== null ? `${maxAge} dias` : 'a janela configurada no backend'

  return (
    <div className="container page">
      <div className="prose">
        <header className="page-header">
          <h1>Como o Montaê funciona</h1>
          <p>O Montaê prefere admitir incerteza a afirmar compatibilidade sem evidência. Esta página explica o que o motor faz, o que ele não faz e como ler os resultados.</p>
        </header>

        <h2 id="orcamento">Recomendação por orçamento</h2>
        <p>Você informa um valor. O motor combina as peças do catálogo em PCs completos: processador, placa-mãe, memória, armazenamento, cooler, gabinete, fonte e, quando o processador não documenta gráficos integrados, uma placa de vídeo.</p>
        <p>Cada configuração gerada recebe estados independentes de compatibilidade, adequação da fonte e situação financeira. Ela só entra em Recomendadas quando todos estes critérios são verdadeiros:</p>
        <ul>
          <li>compatibilidade confirmada;</li>
          <li>fonte adequada pela estimativa ou confirmada;</li>
          <li>total conhecido e dentro do orçamento, que é inclusivo;</li>
          <li>todas as peças com preço em reais e dentro da validade;</li>
          <li>todas as ofertas disponíveis na última observação; estoque indisponível ou sem informação não é recomendado;</li>
          <li>nenhum conflito de especificação registrado.</li>
        </ul>
        <p>O que não cumpre algum critério vai para Em revisão, com os motivos dados pelo motor. Dentro de cada lista, as configurações seguem uma ordem determinística, com o menor total primeiro.</p>

        <h2 id="compatibilidade">Compatibilidade</h2>
        <p>O motor compara dados publicados das peças. Cada verificação termina em confirmada, desconhecida ou incompatível:</p>
        <ul>
          <li>processador e placa-mãe: socket igual ou, sem socket, mesma plataforma conhecida;</li>
          <li>memória e placa-mãe: tipo de memória, slots informados e suporte documentado a ECC registrada;</li>
          <li>cooler e processador: socket documentado e, quando publicada, capacidade térmica frente ao TDP;</li>
          <li>gabinete e placa-mãe: formato, sem presumir que um gabinete menor aceita uma placa maior;</li>
          <li>placa de vídeo: interface PCI Express documentada.</li>
        </ul>
        <p>Combinações comprovadamente incompatíveis são descartadas e não aparecem. Dado ausente não vira incompatibilidade nem compatibilidade: a configuração fica em revisão como compatibilidade não confirmada.</p>
        <p>O motor ainda não valida dimensões físicas de placa de vídeo e cooler, altura de memória, canais de memória, interfaces de armazenamento nem picos transitórios de potência.</p>

        <p>Na montagem por peças, as mesmas regras valem para as peças que já estão na bancada, mesmo com a montagem incompleta. Ali a incompatibilidade aparece, em vez de ser descartada, para você saber o que trocar. A fonte só é dada como adequada com todas as peças escolhidas.</p>

        <h2 id="fonte">Avaliação da fonte: método psu-v1</h2>
        <p>A adequação da fonte é uma regra documentada, não uma medição:</p>
        <ul>
          <li>processador e placa de vídeo entram com o consumo publicado (<code>published_watts</code>);</li>
          <li>as demais peças entram com valores fixos do modelo (<code>allowance_watts</code>): placa-mãe 30 W, cada memória 5 W, cada armazenamento 5 W, cooler 5 W e gabinete 5 W;</li>
          <li>a soma recebe 30% de margem, arredondada para cima, e vira <code>required_watts</code>;</li>
          <li>esse valor é comparado à potência nominal da fonte (<code>psu_watts</code>), sem inventar eficiência ou picos.</li>
        </ul>
        <p>Cada valor traz sua origem (<code>basis</code>): valor publicado ou estimativa do modelo. Os estados possíveis são:</p>
        <ul>
          <li><strong>Fonte adequada pela estimativa</strong>: o cálculo indica potência suficiente. É o resultado positivo do método atual, e estimativa não é evidência confirmada.</li>
          <li><strong>Fonte confirmada</strong>: reservado a evidência direta de consumo real. O psu-v1 não coleta esse tipo de evidência e não emite este estado.</li>
          <li><strong>Fonte não avaliada</strong>: falta o consumo publicado de processador ou placa de vídeo, ou a potência da fonte.</li>
          <li><strong>Fonte insuficiente</strong>: os dados já mostram que a fonte não atende. Essas combinações são descartadas pelo motor.</li>
        </ul>

        <h2 id="precos">Preços</h2>
        <p>Os preços são registros feitos no catálogo, cada um com loja, URL exata do anúncio, data de observação e fonte. Não há cotação em tempo real, sincronização automática nem conversão de moeda.</p>
        <p>Hoje todos os preços vêm de coleta manual: cada um foi lido na página do produto na loja, na data indicada. É uma exceção temporária, até a primeira integração com uma API ou um feed oficial de loja. Por isso, cada preço mostra a origem e a data da última verificação.</p>
        <p>Os preços são classificados pela idade desde a observação: até {freshText} são tratados como recentes, sem aviso; entre {freshText} e {windowText} continuam recomendáveis com o aviso “Preço visto em DD/MM, confira na loja”; e depois de {windowText} ficam desatualizados e não entram em recomendações, permanecendo visíveis para consulta.</p>
        <p>Quando falta preço, o custo fica indeterminado: o total não é calculado e só o subtotal conhecido aparece. Na bancada, a soma é marcada como incompleta.</p>

        <h2 id="dados">Quando faltam dados</h2>
        <p>A regra é a mesma em todo o produto: informação desconhecida permanece desconhecida. Uma especificação que diverge entre título, descrição e ficha da mesma página fica registrada como conflito de especificação, e o motor não escolhe a versão mais conveniente.</p>

        <h2 id="lojas">Links para lojas</h2>
        <p>O Montaê não vende peças, não tem estoque e não processa pagamentos. A compra acontece na loja. Cada botão "Ver na loja" passa por <code>/r/</code>, que faz uma contagem anônima do clique (oferta, componente, loja, tipo de destino e data/hora, sem IP nem dados pessoais) e redireciona para a URL exata registrada no catálogo. O preço e a disponibilidade podem ter mudado desde a observação.</p>
        <p>O modelo de negócio do Montaê é o encaminhamento com links de afiliado. Comissão não entra no cálculo do motor nem muda a ordem dos resultados. Veja o <Link to="/afiliados">aviso de afiliados</Link>.</p>

        <h2 id="limitacoes">Limitações atuais</h2>
        <ul>
          <li><Link to="/montar/pecas">Montagem por peças</Link>: o motor verifica as peças escolhidas em tempo real e também pode completar o restante da montagem dentro de um orçamento (via <code>must_use_existing</code>).</li>
          <li>Cada consulta avalia até 50.000 combinações. As peças que podem ser recomendadas vêm primeiro; o corte pode atingir a lista em revisão, e a resposta ainda não indica quando isso aconteceu.</li>
          <li>Cada configuração usa uma memória e um armazenamento; o motor não trabalha com múltiplas unidades.</li>
          <li>O catálogo é um arquivo atualizado manualmente. Nem todas as lojas puderam ser verificadas e muitos componentes ainda não têm preço.</li>
          <li>Não há contas nem configurações salvas: a bancada fica guardada só nesta sessão do navegador.</li>
          <li>As fotos de produto ficam fora do site até haver autorização de uso; as ilustrações são por categoria.</li>
        </ul>
      </div>
    </div>
  )
}
