# Links de afiliado

O Montaê é pago por links de afiliado: quando alguém compra numa loja a partir de uma oferta do site, a loja pode
pagar comissão. Este documento diz como o link é registrado, como o clique é contado e o que o site informa a quem o
usa. Nenhum `affiliate_url` está preenchido no catálogo: cada um depende de um programa de afiliados aprovado em nome
do dono do site.

## Como funciona

1. Cada registro de preço do catálogo (`data/catalog.json`, `format_version: 2`) tem um `id` estável, como
   `cpu-amd-ryzen-5-7600-kabum`.
2. O frontend nunca aponta para a loja. Todo botão "Ver na loja" aponta para `/r/{id}` no backend, abre em nova aba e
   leva `rel="sponsored noopener"`.
3. O backend grava o clique e responde `302` para o `affiliate_url` do registro ou, sem ele, para a `url` exata do
   anúncio. O destino vem sempre do catálogo: a rota não aceita URL de fora, então não serve como redirecionamento
   aberto.
4. A recomendação não sabe se um link é de afiliado. Preço, compatibilidade, fonte e ordem das configurações são os
   mesmos com ou sem comissão.

## Amazon: preço só pela API oficial

**Decisão de 22/12/2026:** o Montaê não mostra preço nem estoque da Amazon até ter acesso à API oficial dela, mesmo que
alguns PCs fiquem mais caros. As 18 ofertas que existiam, todas digitadas à mão, saíram do catálogo.

- **Por quê:** a cláusula 2(b) dos requisitos do Programa de Associados só permite mostrar preço e disponibilidade em dois
  casos: num link servido pela própria Amazon ou com dados da API oficial. Quem descumpre pode perder a conta. Fontes, na
  versão de 14/04/2026, lidas em 22/12/2026: [Brasil](https://associados.amazon.com.br/help/operating/policies) e
  [Estados Unidos](https://affiliate-program.amazon.com/help/operating/policies).
- **Como a regra é cumprida:** o carregador recusa o catálogo inteiro se houver oferta da Amazon sem `origin: "api"`. Ele
  olha o nome da loja e o endereço do anúncio. A regra está em `PriceRecord::validate`, com teste em
  `backend/tests/loader.rs`. `tools/precos.py conferir` também não aceita digitar esse preço.
- **O que faz a regra mudar:** ter acesso aprovado à API. Aí as ofertas entram com `origin: "api"`, sem mexer no
  carregador. Antes de publicar a primeira, é preciso cumprir o resto da licença (cláusula 2, itens h, i e k), que o site
  ainda não cumpre: atualizar o dado pelo menos a cada 24 horas (hoje um preço vale 30 dias), mostrar a hora ao lado do
  preço quando ele tem mais de uma hora e avisar que o valor pode mudar e que o conteúdo vem da Amazon. Releia as páginas
  acima antes: as regras mudam.
- **Se também houver preço de outra loja ao lado:** a mesma cláusula pede que apareça o menor preço "novo" da Amazon.
  A cláusula 6(z) ainda proíbe usar conteúdo do programa para promover produto vendido em outro site.

## Preencher uma loja inteira

Depois que o programa aprovar o Montaê, e não antes:

```bash
python3 tools/afiliados.py listar
python3 tools/afiliados.py preencher --loja kabum
python3 tools/afiliados.py preencher --loja amazon --tag SEU-ID-20
```

O comando da Amazon só tem efeito quando houver ofertas dela vindas da API.

Rode `make test`, abra dois links e confira se chegam ao produto certo antes do PR. `remover --loja` desfaz. Repita depois
de cadastrar ofertas novas. Shopee, AliExpress e Mercado Livre já chegam com o link pela busca de ofertas ou são gerados
no painel da loja.

## Como preencher um link

1. Entre no programa de afiliados da loja e gere o link do produto exato, o mesmo da `url` do registro:
   - Amazon Brasil: Amazon Associados (o link do produto com o parâmetro `tag` da conta), só em oferta vinda da API;
   - Mercado Livre: Programa de Afiliados do Mercado Livre;
   - KaBuM!: link direto no domínio `kabum.com.br` ou link Awin em `www.awin1.com/cread.php`.
2. Acrescente `affiliate_url` ao registro de preço, sem mexer em `url`:

   ```json
   {
     "id": "ram-kingston-fury-beast-kf432c16bb-8-kabum",
     "component_id": "ram-kingston-fury-beast-kf432c16bb-8",
     "store": "KaBuM!",
     "url": "https://www.kabum.com.br/produto/172365/memoria-ram-kingston-fury-beast-8gb-3200mhz-ddr4-cl16-preto-kf432c16bb-8",
     "affiliate_url": "https://www.awin1.com/cread.php?awinmid=17729&awinaffid=3196224&ued=https%3A%2F%2Fwww.kabum.com.br%2F...",
     "...": "..."
   }
   ```

3. Rode `make test`. O loader recusa o arquivo, e a aplicação não sobe, se `affiliate_url`:
   - não for `https`, tiver espaços/caracteres de controle ou usuário/senha (`@`) na URL;
   - for igual a `url` ou existir num registro sem `url`;
   - estiver fora do domínio registrável de `url` (ou subdomínio dele), salvo a exceção explícita da Awin abaixo.

### Exceção Awin para KaBuM!

O domínio `www.awin1.com` é aceito **somente** quando todas as condições valem:

- a loja do registro é exatamente `KaBuM!` e o domínio registrável de `url` é `kabum.com.br`;
- esquema `https`, host exato `www.awin1.com` (sem porta diferente de `443`) e sem `#fragment`;
- caminho exato `/cread.php`;
- query string sem parâmetros duplicados e apenas com chaves em `awinmid`, `awinaffid`, `ued` e `clickref` (opcional);
- `awinmid=17729`, `awinaffid=3196224` e `ued` decodificado exatamente igual à `url` do registro.

### Links do gerador do Mercado Livre

O gerador entrega links curtos. Em registro cuja `url` é de `mercadolivre.com.br`, são aceitos `https://meli.la/CODIGO` (só
letras e números, sem porta, query ou fragmento) e `https://mercadolivre.com/sec/CODIGO`. O link curto não mostra o destino:
antes do PR, abra cada um e confira se chega ao mesmo anúncio da `url`.

Outros encurtadores ou redes (`amzn.to`, etc.) continuam rejeitados.

## O que é registrado no clique

Uma linha por clique, no log do backend, no alvo `montae::offer_click`. A mensagem é JSON:

```json
{"event":"offer_click","price_id":"cpu-amd-ryzen-5-7600-kabum","component_id":"cpu-amd-ryzen-5-7600","store":"KaBuM!","destination":"listing","at":"2026-12-20T15:00:00Z"}
```

- `destination`: `affiliate` quando o link de afiliado foi usado, `listing` quando foi a URL do anúncio.
- Não há IP, user agent, referrer, cookie nem qualquer identificador da pessoa. O log de acesso HTTP registra só
  método, caminho, status e latência.
- `Cache-Control: no-store` evita que o navegador reaproveite o redirecionamento sem passar pelo backend.

## O que o site diz a quem usa

- Rodapé, em todas as páginas, e abaixo de cada lista de ofertas (página do componente e "Onde comprar"):
  o texto em `frontend/src/features/catalog/affiliate.ts`.
- `/privacidade` documenta a contagem anônima de cliques via `/r/{price_id}`.

## Busca em outras lojas

`frontend/src/lib/storeSearch.ts` monta, para cada peça e para os acessórios, um link que abre a busca da loja com o código de
afiliado. Esses botões têm mais destaque que o link da loja onde vimos o preço, que continua embaixo de cada valor para dar para
conferir. O destaque não muda a peça escolhida, e a página de afiliados diz por que ele existe. Não há preço nem anúncio escolhido, então nada disso entra no total ou na recomendação. Os códigos ficam em
`AMAZON_TAG` e `SHOPEE_AFFILIATE_ID`, no próprio arquivo, porque aparecem em todo link; vazio desliga a loja.

- **Amazon:** as políticas do programa aceitam link para resultado de busca em página com conteúdo próprio e pedem o código como
  parâmetro da URL. Preço da Amazon só com a API deles.
- **Shopee:** formato `an_redir` do guia oficial. O guia só mostra página de produto como destino: confira no painel se o clique em
  uma busca foi contado antes de contar com essa comissão.
- **AliExpress:** pela Awin (anunciante 125862), desligado. Quando a Awin mostrar o programa como ativo, confira nos termos se link
  de busca vale, troque `ALIEXPRESS_APPROVED` para `true` e publique. O aviso de imposto e prazo aparece junto.
- **Mercado Livre:** fora. Link de busca não rende comissão, e o programa não deixa montar nem editar o link à mão.
