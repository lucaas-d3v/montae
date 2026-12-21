# Regras do motor

## Regras financeiras

- Dinheiro é representado por `Money` em **centavos inteiros** com moeda
  explícita. Não há ponto flutuante como representação monetária.
- Preço ausente não vira zero; o custo total fica **indeterminado**.
- `known_subtotal_cents` mostra a soma apenas dos componentes com preço na moeda
  solicitada; ele não é apresentado como total.
- Preços em moedas diferentes não são somados nem convertidos.
- O orçamento é inclusivo: `total == budget` está dentro do orçamento.
- Uma montagem com custo indeterminado nunca é declarada dentro do orçamento.
- O ranking nunca trata preço desconhecido como o menor preço.
- Uma configuração com preço desatualizado não é recomendada.

Estados financeiros: `within_budget`, `over_budget` e `indeterminate`.

## Estados independentes e critérios de recomendação

O resultado não reduz tudo a "compatível/incompatível". Cada configuração expõe
estados separados:

- `compatibility`: compatibilidade dos componentes (CPU × placa-mãe,
  RAM × placa-mãe, cooler × CPU, gabinete × placa-mãe e GPU);
- `psu_adequacy` e `psu_assessment`: adequação da fonte, independente da
  compatibilidade dos componentes. Quando a suficiência é estabelecida apenas pelo modelo de estimativa (valores publicados e allowances com margem de 30%), o estado é `adequate_by_model`; não é representado como `confirmed`. `unknown` indica dados essenciais ausentes e `insufficient` indica evidências que sustentam insuficiência.
- `financial_status`: orçamento e preços;
- `recommendation_status`: `recommended` ou `review`.

Toda configuração gerada é um PC completo: CPU, placa-mãe, RAM, armazenamento,
cooler, gabinete, fonte e, quando a CPU não comprova gráficos integrados, uma GPU
discreta com interface PCI Express documentada. Um caminho de vídeo desconhecido
não é aceito: sem GPU utilizável no catálogo, a geração é rejeitada com
`missing_required:gpu`. O `id` da configuração concatena os IDs de todos os
componentes selecionados, na ordem CPU, placa-mãe, RAM, armazenamento, GPU (quando
presente), cooler, gabinete e fonte.

Uma configuração entra em `configs` somente quando **todos** os critérios são
verdadeiros: compatibilidade confirmada, adequação da fonte classificada como
`adequate_by_model` ou `confirmed`, preço conhecido e atual na moeda solicitada,
total dentro do orçamento, nenhum preço incomparável e nenhum conflito de
especificação. Caso contrário, ela aparece em `review_candidates` com motivos
específicos. Uma fonte `unknown` ou `insufficient` nunca é promovida a
recomendada por omissão de dados.

Ausência de consumo publicado para placa-mãe, RAM ou SSD **não apaga** uma
compatibilidade de socket/memória já confirmada. Ela apenas torna a adequação da
PSU `unknown`, com a lista exata dos componentes sem dados. Uma incompatibilidade
comprovada é rejeitada internamente; uma fonte comprovadamente insuficiente é
rejeitada como `psu_insufficient`, distinta de `incompatible`.

`configs` e `review_candidates` são paginados de forma independente por
`config_page`, `config_page_size`, `review_page` e `review_page_size`. O padrão é
20 itens por página e o máximo é 100; cada lista traz `page`, `page_size`,
`total`, `total_pages`, `has_next` e `next_page`.

## Metodologia de potência (`psu-v1`)

A adequação da fonte usa uma regra documentada, não uma medição:

1. CPU e GPU contribuem com o valor publicado em
   `power_draw_watts`/`tdp_watts`/`consumption_watts`. Para os Xeons do catálogo,
   o TDP vem da ficha oficial da Intel ARK.
2. Placa-mãe, RAM, armazenamento, cooler, gabinete/ventoinhas e outros usam
   allowances fixas de **30 W**, **5 W por módulo**, **5 W por unidade**,
   **5 W**, **5 W** e **5 W**, respectivamente. São estimativas de modelo
   explicitamente rotuladas como `model_estimate`, não especificações do
   produto. `cooling_capacity_watts` do cooler é capacidade de dissipação
   térmica e não é interpretada como consumo elétrico.
3. Soma-se a estimativa e aplica-se **30% de margem de segurança**, arredondada
   para cima. O valor é comparado com a potência **nominal** da fonte; não há
   conversão de eficiência nem invenção de picos transitórios.
4. Se faltar potência publicada de CPU ou GPU, a adequação fica `unknown`, a
   menos que o limite inferior já conhecido, com margem, exceda a fonte — nesse
   caso é `insufficient`.
5. A resposta separa `published_watts`, `allowance_watts`, `subtotal_watts`,
   `safety_margin_watts` e `required_watts`, e cada componente traz `basis` e
   `source` em `psu_assessment.estimates`.
6. Um resultado positivo do modelo é `adequate_by_model`, nunca `confirmed`.
   `confirmed` fica reservado para evidência direta do consumo ou do
   comportamento elétrico da fonte, que a versão atual do `psu-v1` não coleta.

## Resultado com o catálogo real

Com o catálogo ativo e o instante da observação (todos os preços `fresh`), o
produto completo tem **107.760 combinações** compatíveis. Cada consulta avalia
até 50.000, começando pelas peças que podem ser recomendadas e que cabem no
orçamento (ver "Busca e limite de combinações" em `docs/API_CONTRACT.md`):

- **Até R$ 3.500,00: nenhuma recomendação.** A montagem mais barata custa
  R$ 2.693,90, mas usa peças indisponíveis quando o preço foi observado. Com
  todas as peças em estoque, a mais barata custa **R$ 3.513,46**. Memória e
  placas de vídeo estão caras no snapshot de dezembro de 2026, e várias das
  opções mais baratas (RX 550, memórias e SSDs SGMAX, fontes MSI A600DN e
  Gigabyte P650G) estavam esgotadas.
- **R$ 4.000,00: 208 configurações recomendadas.**
- **R$ 5.000,00: 1.278 configurações recomendadas.**
- **R$ 10.000,00: 3.960 configurações recomendadas.**

Em todos esses orçamentos a busca atinge o limite (`limit_reached: true`), mas
as recomendadas são as mesmas de uma busca sem limite: a primeira passada só tem
peças recomendáveis e termina antes dele. Todas as seis CPUs aparecem no
resultado.

Essas contagens são determinísticas para este snapshot e esta data de
observação. Elas diminuem quando os preços envelhecem além da janela de
freshness, e não devem ser tratadas como promessa permanente.

## Regras de compatibilidade

- CPU × motherboard: socket exato quando ambos existem; plataforma como
  fallback quando ambas são conhecidas; caso contrário, `unknown`.
- RAM × motherboard: tipo de memória; slots quando a motherboard informa
  `ram_slots`/`memory_slots`; ECC registrada só é confirmada quando a placa
  documenta suporte explícito. Sem esse dado, a compatibilidade é `unknown`.
- GPU: exigida quando a CPU não documenta gráficos integrados (`yes` é a única
  confirmação aceita). A placa precisa documentar interface PCI Express; sem
  esse dado a verificação fica `unknown`, e uma interface não PCI Express é
  `incompatible`.
- Cooler: compara tokens normalizados de socket do cooler com o socket da CPU;
  dados ausentes ficam `unknown`. Quando CPU e cooler publicam TDP/capacidade,
  uma capacidade térmica abaixo do TDP da CPU é `incompatible`.
- Gabinete × placa-mãe: compara form factors normalizados com uma hierarquia de
  tamanho (ATX > Micro-ATX > Mini-ITX); um gabinete ATX aceita placas menores,
  o inverso não é presumido. Dados ausentes ficam `unknown`.
- PSU: avaliada separadamente pela metodologia `psu-v1` acima.
- `incompatible` nunca aparece em `configs` nem em `review_candidates`; gera uma
  rejeição interna. Dados ausentes não viram incompatibilidade: rebaixam a
  configuração para revisão.
