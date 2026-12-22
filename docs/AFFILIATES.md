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

## Preencher uma loja inteira

Depois que o programa aprovar o Montaê, e não antes:

```bash
python3 tools/afiliados.py listar
python3 tools/afiliados.py preencher --loja kabum
python3 tools/afiliados.py preencher --loja amazon --tag SEU-ID-20
```

Rode `make test`, abra dois links e confira se chegam ao produto certo antes do PR. `remover --loja` desfaz. Repita depois
de cadastrar ofertas novas. Shopee, AliExpress e Mercado Livre já chegam com o link pela busca de ofertas ou são gerados
no painel da loja.

## Como preencher um link

1. Entre no programa de afiliados da loja e gere o link do produto exato, o mesmo da `url` do registro:
   - Amazon Brasil: Amazon Associados (o link do produto com o parâmetro `tag` da conta);
   - Mercado Livre: Programa de Afiliados do Mercado Livre;
   - KaBuM!: link direto no domínio `kabum.com.br` ou link Awin em `www.awin1.com/cread.php`.
2. Acrescente `affiliate_url` ao registro de preço, sem mexer em `url`:

   ```json
   {
     "id": "ram-kingston-fury-beast-kf432c16bb-8-amazon-brasil",
     "component_id": "ram-kingston-fury-beast-kf432c16bb-8",
     "store": "Amazon Brasil",
     "url": "https://www.amazon.com.br/dp/B097K5J1SB",
     "affiliate_url": "https://www.amazon.com.br/dp/B097K5J1SB?tag=SEU-ID-20",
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

Outros encurtadores ou redes (`amzn.to`, `mercadolivre.com/sec/...`, etc.) continuam rejeitados.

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
