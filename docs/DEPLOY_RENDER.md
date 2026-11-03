# Implantar o Montaê no Render

Produção: um único **Web Service Docker** no plano gratuito, descrito em `render.yaml` e construído por
`Dockerfile.render`. No container, o nginx atende a porta pública: serve o site React e encaminha `/api` e `/health`
para a API Rust, que escuta só em `127.0.0.1:8081`. O site chama a API na própria origem, então não há CORS nem
variável de ambiente a preencher.

Endereço atual: `https://montae.onrender.com/`. O domínio `montae.site` ainda não resolve.

## Antes de publicar

Publicar é decisão do proprietário. Antes de pedir a aprovação:

1. **CI verde** no branch (`.github/workflows/ci.yml`): formatação, clippy e testes do backend, inclusive os do banco;
   lint, tipos, testes e build do frontend; E2E. Mudanças de deploy também passam por `image.yml`.
2. **Imagem validada** com o daemon do Docker ligado:

   ```bash
   tools/smoke-render-image.sh
   ```

   O script constrói a imagem, roda `nginx -t`, confere `/health` e o site pela porta pública e testa o limite de 2
   pedidos/s por cliente (429). Ele termina com `imagem ... aprovada`.
3. **Preços em dia:** siga `docs/process/ATUALIZACAO_PRECOS.md` e rode `make check-prices`. Preço com mais de 7 dias
   não entra em recomendação.

## Criar o serviço

Em New > Blueprint, escolha o repositório. O Render lê o `render.yaml`:

| Campo | Valor |
| --- | --- |
| Tipo | Web Service, runtime Docker, plano Free |
| Região | Virginia (US East) |
| Dockerfile | `./Dockerfile.render`, contexto `.` |
| Health check | `/health` |

Nenhuma variável é necessária: o `Dockerfile.render` define `MONTADOR_CATALOG_PATH`, `MONTADOR_HOST=127.0.0.1`,
`MONTADOR_PORT=8081` e `RUST_LOG=info`. Sem `DATABASE_URL`, a API serve o catálogo do arquivo da imagem, como hoje. Para
ler o banco, veja "Catálogo pelo banco (M3)" abaixo.
`MONTADOR_REFERENCE_TIME` não tem efeito em produção. Ela só existe no binário de teste E2E, compilado com a feature
`e2e-clock`, que as imagens não ativam.

O `render.yaml` não define `autoDeploy`. Confira no painel se o deploy automático por push está ligado. Se estiver,
**um push para `main` publica**.

## O que o health check significa

| Resposta | Significa | Efeito no deploy |
| --- | --- | --- |
| `503`, `"status":"unavailable"` | Catálogo ausente ou vazio | O Render recusa a versão nova e mantém a anterior |
| `200`, `"status":"degraded"` | Algum preço vencido, ou nenhum preço | Publica; o site funciona, mas precisa de coleta |
| `200`, `"status":"ok"` | Catálogo carregado, sem preço vencido | Publica |

Um catálogo inválido impede o processo de iniciar, e o deploy falha. Com os dados de 02/11/2026, `/health` responde
`degraded`: as 11 ofertas da Amazon passaram de 7 dias.

## Catálogo pelo banco (M3)

O binário já sabe ler o PostgreSQL; a produção ainda não usa banco. **Ligar exige aprovação do proprietário** e, antes:

1. provedor escolhido e medido com a sonda (`docs/db/PROVEDOR_BANCO.md`);
2. banco migrado, conferido e com o catálogo importado (`docs/db/OPERACAO_BANCO.md`, seções 2 e 3);
3. backup diário agendado (`docs/db/OPERACAO_BANCO.md`, seção 5).

Depois, no painel do serviço, em Environment, cadastrar `DATABASE_URL` como variável secreta, com `sslmode=require`
(no Supabase, o pooler em modo sessão, porta 5432). Não coloque a URL no `render.yaml`. O deploy que se segue sobe a API
lendo o banco; confira:

```bash
curl https://montae.onrender.com/health
# "source":"database", "catalog_version":<número>, "database":{"state":"ready",...}
```

**Ordem em toda publicação com migração nova:** migrar o banco primeiro (`make db-migrate`), depois publicar o binário.
As migrações só acrescentam, então o binário em produção continua funcionando no esquema novo. Um binário novo num
banco sem as migrações dele não lê o banco (`"state":"schema_outdated"`) e o `/health` responde 503: o Render recusa
essa versão e mantém a anterior.

**Voltar ao arquivo:** apagar `DATABASE_URL` no painel e reiniciar. O catálogo volta a ser o da imagem, que pode estar
mais antigo que o banco; a validade de 7 dias continua tirando das recomendações o que venceu.

Com o banco, atualizar preços não exige deploy (`docs/process/ATUALIZACAO_PRECOS.md`).

## Depois do deploy

```bash
curl https://montae.onrender.com/health
curl -s https://montae.onrender.com/api/v1/catalog/components | head -c 300
```

Sem `DATABASE_URL`, o catálogo faz parte da imagem: atualizar preços exige novo commit e novo deploy.

**Monitoramento:** não aponte um monitor que acesse o site a cada poucos minutos. Isso mantém a instância gratuita
sempre acordada, o que o Render trata como abuso. O alerta automático é M9. Até lá, confira `/health` ao publicar e
rode `make check-prices` na rotina de preços.

## Reverter

No painel do Render, faça o rollback para o deploy anterior. O backend Python está congelado desde M1 e não é mais
caminho de reversão (`docs/MIGRATION_RUST.md`).

## Limites do plano gratuito

- A instância dorme após 15 minutos sem tráfego e leva cerca de um minuto para voltar. Os prazos do frontend são de 15
  s no catálogo e 30 s na recomendação, então o primeiro acesso depois disso pode mostrar erro de tempo esgotado, com o
  botão "Tentar novamente".
- Memória de 512 MB. O limite de buscas simultâneas (`MONTADOR_MAX_CONCURRENT_SEARCHES`, padrão 4) segura o pico: numa
  máquina local, 104 MB com 256 pedidos simultâneos; o excedente recebe 503 `SERVICE_BUSY`. A CPU do plano é bem
  menor, e isso ainda não foi medido no Render.
- O nginx usa `CF-Connecting-IP` para separar clientes. Se todos os visitantes passarem a receber 429 juntos, o Render
  não está enviando o header: ajuste a chave em `frontend/nginx.conf`.

## Alternativa: API e site separados

`Dockerfile` constrói só a API, que é o que o `compose.yaml` usa localmente. Para hospedar API e site em serviços
separados, o site precisa de `VITE_API_BASE` com a URL da API, definida no build e pública. A API precisa de
`MONTADOR_CORS_ORIGINS` com a URL do site, em origens exatas separadas por vírgula. Um valor inválido impede a API de
iniciar. Essa topologia não está em uso.
