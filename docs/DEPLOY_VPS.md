# Implantar em uma VPS

Caminho para sair do plano gratuito do Render sem mudar a aplicação. Nada aqui foi executado em um servidor real; a
hospedagem atual continua a de `docs/DEPLOY_RENDER.md` até o dono decidir trocar.

```text
internet ──:80/:443──▶ caddy (HTTPS) ──▶ montae-frontend (Nginx) ──rede interna──▶ montae-api
```

O `compose.yaml` da raiz continua igual ao uso local. `deploy/compose.vps.yaml` acrescenta o Caddy, o reinício
automático e a pasta `data/` montada; `deploy/Caddyfile` tem o domínio e o HTTPS.

## Antes de começar

- VPS Linux com Docker Engine e Compose 2.24 ou mais novo (o arquivo usa `!reset`).
- Memória: o build em Rust pesa mais que a execução. Em máquina pequena, crie swap ou construa as imagens fora dela.
- DNS: registros `A` (e `AAAA`, se houver IPv6) do domínio **e** de `www` apontando para a VPS.
- Portas 80 e 443 abertas no firewall. A 80 é usada na emissão do certificado.

## Subir

```bash
git clone <repositório> montae && cd montae
echo 'MONTAE_DOMAIN=montae.site' > .env
docker compose -f compose.yaml -f deploy/compose.vps.yaml up -d --build --wait
```

Para não repetir os dois arquivos, acrescente ao `.env`:

```bash
COMPOSE_FILE=compose.yaml:deploy/compose.vps.yaml
```

Os comandos abaixo supõem essa linha. Confira depois de subir:

```bash
docker compose ps                                   # tudo "healthy" ou "running"
curl -sI https://montae.site/ | head -5
curl -s https://montae.site/health
curl -s https://montae.site/api/v1/catalog/components | head -c 200
curl -sI -H 'Accept-Encoding: gzip' https://montae.site/api/v1/catalog/components | grep -i content-encoding
```

## O que já vem pronto

| Necessidade | Onde |
| --- | --- |
| HTTPS e renovação | Caddy, automático enquanto o DNS e as portas estiverem certos |
| Redirecionar HTTP e `www` | Caddy |
| Compressão | Nginx (gzip) e Caddy (zstd e gzip). Brotli exigiria uma imagem própria do Caddy; não vale o custo aqui |
| Healthcheck | `compose.yaml`: `/health` na API e a página inicial no Nginx |
| Reinício automático | `restart: unless-stopped`: volta após falha do processo e após reiniciar a VPS |

O Docker não reinicia um container que está de pé e apenas `unhealthy`. Um monitor externo em
`https://<domínio>/health` cobre esse caso e a queda da própria VPS.

## Trocar o catálogo sem rebuild

A API lê o arquivo ao iniciar, e um catálogo inválido impede a inicialização. Valide antes de trocar:

```bash
# 1. Envie o novo arquivo como data/catalog.novo.json e teste em um container à parte.
docker run --rm -d --name montae-valida -e MONTADOR_CATALOG_PATH=/app/data/catalog.novo.json \
  -v "$PWD/data:/app/data:ro" montae-api:latest
sleep 2; docker logs montae-valida     # precisa mostrar "catálogo carregado" com state="loaded"
docker rm -f montae-valida

# 2. Troque o arquivo e reinicie só a API.
cp data/catalog.json data/catalog.anterior.json
mv data/catalog.novo.json data/catalog.json
docker compose restart montae-api
```

O usuário do container (uid 10001) precisa ler o arquivo: `chmod 644`. Para voltar atrás, copie `catalog.anterior.json`
de volta e reinicie. A API fica fora do ar por alguns segundos.

**As páginas de busca (`/pc-ate-…`, `/pc-com-xeon`) não mudam com essa troca.** Elas são geradas no build do frontend a
partir de `frontend/guides/guides.json`. Depois de trocar preços, rode `bash frontend/scripts/capture-guides.sh` na máquina
de desenvolvimento, faça o commit e reconstrua só o frontend:

```bash
docker compose up -d --build --wait montae-frontend
```

## Analytics (opcional)

Sem as variáveis abaixo, nenhum script de medição entra no site. Com um Umami próprio, sirva-o pela mesma origem: a
política de segurança do Nginx (`default-src 'self'`) bloqueia scripts de outros domínios. No `deploy/Caddyfile`, antes de
`reverse_proxy montae-frontend:8080`:

```caddy
	handle_path /stats/* {
		reverse_proxy <endereço do Umami>
	}
```

E no `.env`, seguido de rebuild do frontend, porque são variáveis de build:

```bash
VITE_ANALYTICS_SRC=/stats/script.js
VITE_ANALYTICS_WEBSITE_ID=<id gerado pelo Umami>
```

O Umami não usa cookie. A query da página não é enviada; os eventos levam só a faixa de orçamento (`recomendacao`) ou a
loja e a categoria (`oferta`).

## Cliques de afiliado

`docker compose logs montae-api` guarda uma linha por clique em oferta (formato em `docs/AFFILIATES.md`). Recriar o
container apaga os logs dele: exporte o que quiser guardar antes de atualizar.

## Atualizar a aplicação

```bash
git pull
docker compose up -d --build --wait
```
