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

## Como preencher um link

1. Entre no programa de afiliados da loja e gere o link do produto exato, o mesmo da `url` do registro:
   - Amazon Brasil: Amazon Associados (o link do produto com o parâmetro `tag` da conta);
   - Mercado Livre: Programa de Afiliados do Mercado Livre;
   - KaBuM! e demais lojas: o programa próprio da loja ou a rede que ela usa.

   Confira as regras de cada programa antes de publicar: alguns proíbem encurtadores, exigem um texto de divulgação
   específico ou limitam o uso de preços.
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

3. Rode `make test`. O loader recusa o arquivo, e a aplicação não sobe, se o link:
   - não for `https`;
   - for igual a `url`;
   - tiver usuário ou senha na URL;
   - estiver fora do domínio da loja. O host precisa ser o domínio registrável de `url` ou um subdomínio dele: para
     `https://www.amazon.com.br/dp/...` vale `amazon.com.br`, `www.amazon.com.br` e `m.amazon.com.br`; para
     `https://produto.mercadolivre.com.br/MLB-...` vale qualquer host em `mercadolivre.com.br`;
   - existir num registro sem `url`.

   O teste `shipped_catalog_is_valid_and_references_only_existing_components` também exige que o catálogo versionado
   não tenha afiliado. Quando o primeiro link for aprovado, troque essa asserção pela contagem esperada.

4. Publique o novo `catalog.json` (ver `docs/DEPLOY_VPS.md`, que troca o arquivo sem rebuild).

Links encurtados ou de redes de afiliados em outro domínio (`amzn.to`, `mercadolivre.com/sec/...`, plataformas que
redirecionam por domínio próprio) não são aceitos de propósito: com eles, o catálogo poderia mandar a pessoa para um
site que não é a loja registrada. Use o link longo no domínio da loja. Se um programa só oferecer esse tipo de link, a
regra de domínio em `backend/src/domain/price.rs` (`validate_affiliate_url`) precisa de uma lista explícita de
domínios permitidos, com teste.

## O que é registrado no clique

Uma linha por clique, no log do backend, no alvo `montae::offer_click`. A mensagem é JSON:

```json
{"event":"offer_click","price_id":"cpu-amd-ryzen-5-7600-kabum","component_id":"cpu-amd-ryzen-5-7600","store":"KaBuM!","destination":"listing","at":"2026-12-20T15:00:00Z"}
```

- `destination`: `affiliate` quando o link de afiliado foi usado, `listing` quando foi a URL do anúncio.
- Não há IP, user agent, referrer, cookie nem qualquer identificador da pessoa. O log de acesso HTTP registra só
  método, caminho, status e latência.
- `Cache-Control: no-store` evita que o navegador reaproveite o redirecionamento sem passar pelo backend.

Para contar cliques por loja num servidor com Docker Compose:

```bash
docker compose logs montae-api --no-log-prefix \
  | grep -o '{"event":"offer_click".*}' \
  | jq -r '.store' | sort | uniq -c | sort -rn
```

Por produto, troque `.store` por `.component_id`; por tipo de destino, por `.destination`.

## O que o site diz a quem usa

- Rodapé, em todas as páginas: "O Montaê pode receber comissão por compras feitas a partir dos links de loja, sem
  custo extra para você. A comissão não influencia quais peças são recomendadas nem a ordem delas."
- O mesmo texto aparece logo abaixo de cada lista de ofertas: na página do componente e em "Onde comprar" de cada
  configuração.

O texto fica em `frontend/src/features/catalog/affiliate.ts`. Se a política mudar (por exemplo, se a comissão passar a
pesar na ordem), o texto precisa mudar junto, antes do deploy.

## Pendências do dono do site

- Cadastrar-se nos programas de afiliados das lojas do catálogo (KaBuM! e Amazon Brasil hoje; Mercado Livre quando
  houver ofertas de lá) e ler as regras de cada um sobre divulgação, redirecionamento e uso de preços.
- Preencher `affiliate_url` só para os registros com programa aprovado.
- Revisar o texto de divulgação com quem cuida do jurídico, se houver.
