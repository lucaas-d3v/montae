# Catálogo

O catálogo real fica em `data/catalog.json` e é carregado no startup. Ele é um
snapshot versionável, não um banco de dados e não é atualizado automaticamente.

O catálogo ativo contém **49 componentes e 50 preços**, observados em
**2026-12-20T15:37–15:47Z**. Só entra no catálogo ativo a peça que tem preço; CPU
e placa-mãe precisam ainda de plataforma conhecida.

| Categoria | Componentes | Plataformas |
| --- | --- | --- |
| Processadores | 6 | 3 Xeon LGA2011-3, 1 AM4, 2 AM5 |
| Placas-mãe | 11 | 8 X99, 2 AM4, 1 AM5 |
| Módulos de memória | 9 | 8 DDR4, 1 DDR5 |
| SSDs | 8 | — |
| Fontes | 5 | — |
| Placas de vídeo | 4 | — |
| Coolers | 3 | — |
| Gabinetes | 3 | — |

Todos os preços são do mercado brasileiro, em BRL: 40 registros do KaBuM! e 10 da
Amazon Brasil; 41 estavam em estoque na observação. O preço regular/principal
exibido é o valor usado no total; valor à vista/PIX, vendedor, campanha
promocional e disponibilidade ficam na nota do registro de preço. Cada registro
tem `id` estável, URL exata, loja, `observed_at` e fonte. Não há links de afiliado
preenchidos; a saída para a loja passa por `GET /r/{price_id}`, que conta o clique
sem dado pessoal e redireciona (ver `docs/AFFILIATES.md`).

Os outros 127 componentes (sem preço, ou com plataforma desconhecida) estão em
`data/catalog-archive.json`, no mesmo formato e validado pelo mesmo loader nos
testes, mas **nunca carregado em produção**. Para reativar uma peça, mova o
componente para `data/catalog.json` junto com um preço verificado. O que falta
para ampliar o catálogo está em `docs/CATALOG_TODO.md`.

As especificações técnicas vêm da página de produto observada. Para os
processadores, TDP, socket, suporte a memória e gráficos integrados vêm da ficha
oficial da Intel (ARK) ou da AMD; o consumo das GPUs novas vem da AMD ou da
NVIDIA. A URL da fonte técnica está em `notes`. O cooler registra os
sockets suportados e a capacidade térmica em `cooling_capacity_watts`; o
gabinete registra os form factors aceitos; a GPU registra a interface PCI Express.
Quando uma página diverge entre título, especificações
e FAQ, a divergência é registrada em `spec_conflicts` e a configuração não é
recomendada; o motor não escolhe silenciosamente a versão mais conveniente.

O caminho pode ser substituído por variável de ambiente:

```bash
MONTADOR_CATALOG_PATH=/caminho/para/catalog.json make run-b
```

Comportamento de carregamento:

- arquivo ausente: a aplicação inicia com `catalog.state = "unavailable"` e uma
  explicação; o endpoint de catálogo não falha;
- arquivo vazio válido: `catalog.state = "empty"`;
- arquivo existente mas inválido: o processo encerra com `CatalogLoadError` e código 1, em vez
  de substituir dados corrompidos por dados vazios.

## Formato do arquivo

O formato atual é o `format_version: 2`; a versão 1, sem `id` nos preços, ainda é aceita. O carregador é estrito: chaves
desconhecidas, IDs duplicados, preços órfãos, valores monetários fracionários e
datas sem timezone são rejeitados.

```json
{
  "format_version": 2,
  "updated_at": "2026-10-25T20:00:00Z",
  "components": [
    {
      "id": "cpu-exemplo",
      "component_type": "cpu",
      "name": "Processador de exemplo",
      "brand": "Fabricante",
      "platform": "intel_xeon_lga2011_3",
      "socket": "LGA2011-3",
      "specs": { "tdp_watts": "105" },
      "notes": "Informação conforme a página do produto.",
      "spec_conflicts": []
    }
  ],
  "prices": [
    {
      "id": "cpu-exemplo-loja",
      "component_id": "cpu-exemplo",
      "store": "Loja",
      "price_cents": 69999,
      "currency": "BRL",
      "url": "https://loja.example/produto",
      "in_stock": true,
      "observed_at": "2026-10-25T16:47:22Z",
      "source": "página do produto",
      "note": "Preço regular; valor à vista/PIX: R$ 594,99."
    }
  ]
}
```

Regras para adicionar ou atualizar dados:

- use `price_cents` inteiro, nunca float;
- use a URL exata do anúncio, não uma página de busca;
- registre `observed_at` com timezone e `source` verificável;
- omita uma especificação quando ela não estiver documentada; não preencha por
  suposição;
- registre em `spec_conflicts` qualquer divergência entre título, descrição,
  especificações e FAQ da mesma página, sem escolher uma versão silenciosamente;
- para ECC registrada, use `ecc_type: "registered"` no módulo e só marque
  `ecc_support` na placa quando o suporte estiver explícito;
- para consumo, use `power_draw_watts`, `tdp_watts` ou `consumption_watts`;
  quando a página não publicar consumo, não invente um valor — deixe o campo
  ausente;
- para gráficos integrados, registre `integrated_graphics` como `"yes"` ou
  `"no"` somente quando a especificação for explícita; nome ou marketing do
  produto não são usados como prova;
- no cooler, use `cooling_capacity_watts` para a capacidade térmica (não é
  consumo elétrico) e liste os sockets documentados;
- no gabinete, registre `form_factor` com os form factors de placa aceitos;
  na GPU, registre a interface PCI Express documentada;
- indique em `notes` a origem técnica verificável (por exemplo, URL da ficha da
  Intel ARK ou página do produto);
- atualize `updated_at` após uma coleta e execute os testes.

O carregador valida `format_version`, datas, URLs, moedas, inteiros, IDs e
referências. O teste do catálogo real também confere contagens e a presença de
todos os preços.

## Frescor dos preços

O motor compara a data de observação do preço com o **tempo atual**, não com o
`updated_at` do arquivo:

- até 30 dias: `fresh`;
- de 31 a 90 dias: `aging` — a configuração pode ser recomendada, mas a resposta e a
  interface mostram "Preço visto em DD/MM/AAAA — confira na loja";
- acima de 90 dias: `stale` — a configuração vai para `review_candidates` com o
  motivo `stale_price`.

As janelas são configuráveis por `MONTADOR_PRICE_FRESH_DAYS` e
`MONTADOR_PRICE_MAX_AGE_DAYS`. Um arquivo antigo não transforma preço antigo em
preço atual.
