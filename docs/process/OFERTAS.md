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

A busca do Mercado Livre usa `/products/search`, porque há relatos de 403 em `/sites/MLB/search`. **Nenhuma das três
integrações foi testada com credencial real ainda.** O link de afiliado do Mercado Livre é gerado no painel deles.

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
