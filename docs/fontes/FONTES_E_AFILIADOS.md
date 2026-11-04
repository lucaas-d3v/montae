# Fontes de preço e programas de afiliados

**Data:** 03/11/2026 · **Situação:** levantamento documental, **sem cadastro, contrato ou credencial**. Nenhuma fonte
foi integrada nem ativada. Nenhuma inscrição foi feita: isso é decisão do proprietário.

**Marcações:** **[E]** lido em página oficial da loja, do programa ou da rede de afiliados nesta data · **[NC]** não
confirmado: a página oficial recusou leitura automatizada ou não trata do ponto · **[S]** só em fonte secundária, sem
valor de prova.

Regras que valem para todas (RF-32, PT-09): uma loja só entra na coleta automática com API ou feed oficial, termos
lidos e arquivados, credencial real e amostra inspecionada. Página de cadastro não é integração.

## 1. Matriz

| Loja | Fonte oficial de preços | Programa de afiliados | Requisitos e restrições | Pendências |
| --- | --- | --- | --- | --- |
| **KaBuM!** (26 ofertas no catálogo) | **Não confirmada.** A Awin oferece feeds de produtos dos anunciantes, em formato Awin ou Google Shopping, com preço obrigatório [E]; a página do programa da KaBuM! não menciona feed, e a documentação geral não garante campo de estoque [E]. Só com conta aprovada dá para ver se o feed existe | Awin, programa 17729 [E]: 2,30% em produtos vendidos e entregues pela KaBuM! (1P e 2P), 1,15% em marketplace (3P), atribuição de 1 dia e só na mesma sessão do último clique [E] | Pessoa física, maior de 18 anos [E]. **Proibidos: "Search direto e indireto" (mídia paga em buscador) e retargeting** [E]. Cupons só os enviados pela Awin; preço "De/Por" exige o aviso "Oferta válida enquanto durarem os estoques" [E]. Comissões em reais pagas em euro, com dedução de 5% [E]. Comparador de preços: não mencionado [NC] | Cadastro na Awin e aprovação; confirmar o feed, os campos (estoque) e a frequência; confirmar por escrito que um comparador é aceito; reavaliar o plano de mídia paga (C-11) |
| **Amazon Brasil** (11 ofertas) | **Creators API**, sucessora oficial da PA-API 5, que foi descontinuada [E]; vale só para o marketplace em que o associado se registrou (associados.amazon.com.br) [E]. Datas de desligamento da PA-API divergem nas páginas oficiais (30/04 e 15/05/2026) [E]. Exigência de vendas qualificadas para liberar a API: não encontrada na documentação lida [NC] | Programa de Associados da Amazon.com.br [E] | Preço e disponibilidade **só** via link da Amazon ou pela API, com data/hora ao lado e atualização pelo menos de hora em hora; cache de até 24 h, imagens nunca armazenadas [E]. Exibição comparativa deve mostrar o menor preço "novo" [E]. Aviso obrigatório: "Como participante do Programa de Associados da Amazon, sou remunerado pelas compras qualificadas efetuadas." [E]. **Desde 14/04/2026, compra vinda de qualquer anúncio pago ou impulsionado vinculado à Amazon não gera comissão**, com exceções limitadas não descritas [E]. Pagamento cerca de 60 dias após o mês, mínimo de R$ 30 [E] | Cadastro; credencial da Creators API; confirmar a elegibilidade no Brasil. **O preço manual atual da Amazon não pode continuar se o Montaê entrar no programa:** a regra exige a API |
| **Terabyte** (fora do catálogo) | **Candidata:** a Lomadee (rede de afiliados) documenta uma API de afiliados com `GET /affiliate/products`, com preço, estoque e variantes, chave por afiliado e limite de 60 pedidos/min [E]. Se os produtos da Terabyte estão nela e se o termo permite exibir os preços: [NC] | Programa próprio de parceiros (regras de 30/09/2025 segundo busca; a página oficial recusou leitura automatizada) [NC]; na Lomadee: 2%, cookie de 1 dia [E] | Links criados em plataformas de anúncio não valem [S] | Conta Lomadee e chave; amostra real do endpoint de produtos; termos de exibição de preço |
| **Pichau** (fora do catálogo) | Nenhuma encontrada | Página oficial de parceiros recusou leitura automatizada [NC]; a existência do programa só aparece no `llms.txt` do site [NC] | Desconhecidos | Consultar a loja diretamente |
| **Mercado Livre** (fora do catálogo) | API oficial de itens e buscas, com token de acesso em todas as chamadas [E]. Uso dos dados num comparador: não encontrado nos termos lidos [NC] | Programa de Afiliados e Criadores [E]; a página oficial pede perfil em rede social com 10 mil seguidores [E, resumo da página]; a página de ajuda recusou leitura automatizada | Mídia paga em buscador proibida [S] | Ler os termos da API e do programa; o requisito de seguidores pode excluir um site |
| **Magazine Luiza** (fora do catálogo) | Nenhuma encontrada | Parceiro Magalu / Influenciador Magalu [S] | Regras oficiais não lidas [NC] | Consultar `parceiromagalu.com.br` |

Fontes oficiais lidas: [KaBuM! na Awin](https://ui.awin.com/merchant-profile/17729) ·
[Afiliados KaBuM!](https://kabum.com.br/hotsite/afiliados/) ·
[Awin: feeds de produtos](https://help.awin.com/docs/product-feed-faqs) ·
[Creators API: substituição da PA-API 5](https://affiliate-program.amazon.com/creatorsapi/docs/en-us/paapiv5-deprecation) ·
[Creators API: cadastro](https://affiliate-program.amazon.com/creatorsapi/docs/en-us/onboarding/sign-up-as-an-amazon-associate) ·
[PA-API 5: Brasil](https://webservices.amazon.com/paapi5/documentation/locale-reference/brazil.html) ·
[Associados: contrato](https://associados.amazon.com.br/help/operating/agreement) ·
[Associados: políticas](https://associados.amazon.com.br/help/operating/policies/) ·
[Associados: mudanças de 14/04/2026](https://associados.amazon.com.br/help/operating/compare) ·
[Lomadee: API de afiliados](https://docs.lomadee.com.br/api-reference/introduction) ·
[Terabyte na Lomadee](https://www.lomadee.com.br/en/brands/terabyte) ·
[Mercado Livre: afiliados](https://www.mercadolivre.com.br/l/afiliados-home) ·
[Mercado Livre: busca de itens](https://developers.mercadolivre.com.br/pt_br/itens-e-buscas).

## 2. O que isso significa para a primeira versão comercial

1. **Nenhuma loja tem hoje fonte oficial verificada e utilizável.** A única API de preços confirmada por
   documentação oficial é a Creators API da Amazon, que depende de cadastro aprovado e credencial. O feed da KaBuM! na
   Awin é provável, mas só se confirma com conta.
2. **A mídia paga planejada (diretriz de autonomia) colide com os dois programas do catálogo.** A KaBuM! proíbe mídia
   paga em buscador, e a Amazon deixou de comissionar compras vindas de anúncio pago ou impulsionado vinculado a ela.
   Isso reforça C-11: perguntar por escrito aos programas antes de investir, e medir com orçamento pequeno.
3. **Menor conjunto para o lançamento:** as duas lojas que já estão no catálogo.
   - **Amazon Brasil**, pelo Programa de Associados e pela Creators API: é a fonte oficial mais clara, e a regra dela
     (atualizar ao menos de hora em hora, com data ao lado) coincide com RF-01 e RF-08.
   - **KaBuM!**, pela Awin: maior comissão e mais ofertas no catálogo, condicionada à existência do feed. Sem feed, a
     KaBuM! continua só na exceção manual de C-02, que termina com a primeira integração (M8).
   - **Terabyte, pela API da Lomadee**, é a terceira candidata, a confirmar com conta: seria a primeira fonte com
     produto, preço e estoque documentados numa API de rede de afiliados.
4. **Próximo passo do proprietário:** cadastrar o Montaê na Awin (KaBuM!) e no Programa de Associados (Amazon), sem
   aceitar condições incompatíveis com a especificação, e pedir por escrito a posição sobre comparador de preços e mídia
   paga. Com a credencial em mãos, a integração vira um adaptador do worker (`docs/process/WORKER.md`, seção 5).
