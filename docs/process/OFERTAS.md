# Ofertas de AliExpress, Shopee e Mercado Livre

`tools/ofertas.py` pesquisa peças nas APIs oficiais de afiliados e grava no catálogo só o que for aprovado. Não há
raspagem de página: as lojas pedem login ou verificação de robô, e contornar isso põe a conta de afiliado em risco.

## Credenciais

Ficam em variáveis de ambiente, nunca no repositório. Loja sem credencial é pulada.

| Loja | Variáveis | Onde pegar |
| --- | --- | --- |
| AliExpress | `ALIEXPRESS_APP_KEY`, `ALIEXPRESS_APP_SECRET`, `ALIEXPRESS_TRACKING_ID` | Portal de afiliados do AliExpress e Open Platform. É um cadastro separado da Awin |
| Shopee | `SHOPEE_APP_ID`, `SHOPEE_APP_SECRET` | Painel de afiliados, seção Open API, depois da aprovação |
| Mercado Livre | `MERCADO_LIVRE_APP_ID`, `MERCADO_LIVRE_SECRET` | Aplicação no portal de desenvolvedores, com o fluxo Client Credentials ligado. A ferramenta pede o token sozinha |

Testado com credencial real em 02/01/2027:

- **Shopee: funciona.** KaBuM!, Terabyte e Pichau têm loja oficial lá dentro, muitas vezes pelo mesmo preço, e ali pagam
  comissão. Às vezes a API responde "System Error"; a ferramenta tenta de novo.
- **Mercado Livre: não dá preço.** A chave é aceita e `/products/search` responde, mas `/products/{id}/items` e
  `/sites/MLB/search` dão 403 (`PA_UNAUTHORIZED_RESULT_FROM_POLICIES`) em todos os produtos testados. É permissão da
  aplicação do lado deles. O link de afiliado também só sai no painel.
- **AliExpress: sem chave ainda.**

## Quem entra

`buscar --confiaveis` mostra só anúncio com um preço só (sem variação), nota 4,7 ou mais, 3 vendas ou mais (ou loja
oficial) e valor acima de 60% do que já temos. Uma pessoa ainda confere o modelo no título antes de `aprovar`.

Anúncio de loja com o selo de oficial (`shopType` 1) entra com `sold_by: "official"` e vale também no modo Seguro; os demais
são `partner` e só aparecem no Econômico. O robô relê o selo: quem o perde volta a ser parceiro sozinho.

Depois de aprovado, o anúncio é relido pelo número dele, duas vezes por semana, no workflow **Atualizar preços**
(`atualizar`). Título que deixou de bater, preço que passou a variar ou mudança acima de 30% não entram: a oferta fica
com a data antiga até alguém olhar. Importado usa o dólar PTAX do Banco Central com 2% de folga.

**Empate:** quando a mesma peça custa o mesmo em duas lojas, o motor usa a que tem `affiliate_url`. Um centavo a mais já
perde. A regra está na página de afiliados.

## Busca automática

O workflow **Buscar ofertas** roda toda segunda-feira e também à mão, em Actions. Ele lê as mesmas variáveis dos segredos
do repositório (Settings → Secrets and variables → Actions → New repository secret), mostra no resumo da execução só o
que custa menos que o catálogo e guarda a lista completa no artefato `ofertas-candidatas`. **Não muda o catálogo:** quem
aprova é uma pessoa, com `aprovar`. Baixe o arquivo para a raiz do repositório antes de aprovar.

O resumo e o artefato de um repositório público ficam visíveis para quem tem conta no GitHub. Eles levam título, preço e
link; as chaves, não.

## Uso

```bash
python3 tools/ofertas.py buscar --mais-baratas
python3 tools/ofertas.py aprovar 1 4 --importado 4 --dolar 5.40
```

Abra cada link antes de aprovar: confira modelo, variação escolhida, estoque e se o envio é do exterior. O preço mais
baixo de um anúncio pode ser de outra variação.

Sem API, dá para cadastrar uma oferta vista na loja:

```bash
python3 tools/ofertas.py adicionar --peca cpu-intel-xeon-e5-2650-v4 --loja Shopee \
  --preco 52,81 --link "https://shopee.com.br/..." --importado --dolar 5.40
```

Depois: `make test`, `bash frontend/scripts/capture-guides.sh` e PR. O que pesquisar fica em `data/offer_searches.json`.

## Imposto

`price_cents` guarda o total com o imposto estimado, e `import_tax_cents` diz quanto dele é imposto. O orçamento usa o
total. Regra de 12/05/2026 para lojas do Remessa Conforme: até US$ 50, imposto de importação zero; acima disso, 60%
menos US$ 30. O ICMS vai de 17% a 20% conforme o estado; a estimativa usa 20%. Revise as constantes no script se a
regra mudar.

O motor usa a oferta em estoque e dentro da validade mais barata de cada peça.
