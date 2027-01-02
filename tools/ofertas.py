#!/usr/bin/env python3
"""Pesquisa ofertas nas APIs oficiais de afiliados e as grava no catálogo depois de aprovadas.

    python3 tools/ofertas.py buscar                        # grava ofertas-candidatas.json
    python3 tools/ofertas.py aprovar 1 4 --importado 4 --dolar 5.40  # grava as escolhidas no catálogo
    python3 tools/ofertas.py adicionar --peca ID --loja Shopee --preco 52,81 --link URL --importado --dolar 5.40

Nada entra no catálogo sem aprovação: título de anúncio não prova o modelo. Guia: docs/process/OFERTAS.md.
"""

import argparse
import datetime as dt
import hashlib
import hmac
import json
import os
import re
import sys
import time
import urllib.error
import urllib.parse
import urllib.request
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
CATALOG = ROOT / "data" / "catalog.json"
SEARCHES = ROOT / "data" / "offer_searches.json"
CANDIDATES = ROOT / "ofertas-candidatas.json"

ALIEXPRESS_URL = "https://api-sg.aliexpress.com/sync"
SHOPEE_URL = "https://open-api.affiliate.shopee.com.br/graphql"
MERCADO_LIVRE_URL = "https://api.mercadolibre.com"

CREDENTIALS = {
    "AliExpress": ("ALIEXPRESS_APP_KEY", "ALIEXPRESS_APP_SECRET", "ALIEXPRESS_TRACKING_ID"),
    "Shopee": ("SHOPEE_APP_ID", "SHOPEE_APP_SECRET"),
    "Mercado Livre": ("MERCADO_LIVRE_APP_ID", "MERCADO_LIVRE_SECRET"),
}
HOSTS = {"AliExpress": "aliexpress.com", "Shopee": "shopee.com.br", "Mercado Livre": "mercadolivre.com.br"}

# Remessa Conforme desde 12/05/2026. O ICMS varia de 17% a 20% por estado: vale o maior, para não prometer
# um total menor que o cobrado.
ICMS = 0.20
LIMIT_USD = 50
RATE_ABOVE_LIMIT = 0.60
DISCOUNT_USD = 30


class SourceError(Exception):
    """`str()` traz só o resumo; `detail` traz a etapa e o motivo que a loja informou."""

    def __init__(self, summary, reason="", step=""):
        super().__init__(summary)
        self.detail = " ".join(part for part in (summary, step and f"em {step}", reason and f"({reason})") if part)


def error_reason(error):
    try:
        body = json.load(error)
    except (ValueError, OSError):
        return ""
    if not isinstance(body, dict):
        return ""
    return " / ".join(str(body[key])[:120] for key in ("code", "error", "message", "blocked_by") if body.get(key))


def import_total(base_cents, usd_brl):
    """Total estimado, em centavos, de uma compra internacional com só este item."""
    dollar = usd_brl * 100
    duty = 0.0
    if base_cents > LIMIT_USD * dollar:
        duty = max(0.0, base_cents * RATE_ABOVE_LIMIT - DISCOUNT_USD * dollar)
    return round((base_cents + duty) / (1 - ICMS))


def to_cents(value):
    """Aceita número, "52.81", "52,81" e "1.294,11"."""
    text = str(value).replace("R$", "").strip()
    if "," in text:
        text = text.replace(".", "").replace(",", ".")
    cents = round(float(text) * 100)
    if cents <= 0:
        raise ValueError(f"preço inválido: {value!r}")
    return cents


def fetch(url, data=None, headers=None):
    request = urllib.request.Request(url, data=data, headers=headers or {})
    try:
        with urllib.request.urlopen(request, timeout=20) as response:
            return json.load(response)
    except urllib.error.HTTPError as error:
        # Sem URL nem corpo inteiro: podem levar assinatura. Etapa e código bastam para achar a causa.
        raise SourceError(f"HTTP {error.code}", error_reason(error), urllib.parse.urlsplit(url).path) from None
    except (urllib.error.URLError, TimeoutError, json.JSONDecodeError) as error:
        raise SourceError(type(error).__name__) from None


def aliexpress_sign(params, secret):
    text = "".join(f"{key}{params[key]}" for key in sorted(params))
    return hmac.new(secret.encode(), text.encode(), hashlib.sha256).hexdigest().upper()


def search_aliexpress(query, creds):
    key, secret, tracking = creds
    params = {
        "method": "aliexpress.affiliate.product.query",
        "app_key": key,
        "sign_method": "sha256",
        "timestamp": str(int(time.time() * 1000)),
        "keywords": query,
        "page_size": "50",
        "ship_to_country": "BR",
        "target_currency": "BRL",
        "target_language": "PT",
        "tracking_id": tracking,
    }
    params["sign"] = aliexpress_sign(params, secret)
    body = urllib.parse.urlencode(params).encode()
    data = fetch(ALIEXPRESS_URL, body, {"content-type": "application/x-www-form-urlencoded"})
    if "error_response" in data:
        raise SourceError(str(data["error_response"].get("msg", "erro da API")))
    result = data.get("aliexpress_affiliate_product_query_response", {}).get("resp_result", {})
    products = (result.get("result") or {}).get("products", {}).get("product", [])
    return [
        {
            "title": item["product_title"],
            "price_cents": to_cents(item["target_sale_price"]),
            "url": item["product_detail_url"],
            "affiliate_url": item.get("promotion_link"),
            "imported": None,
        }
        for item in products
    ]


def shopee_headers(app_id, secret, payload, timestamp):
    signature = hashlib.sha256(f"{app_id}{timestamp}{payload}{secret}".encode()).hexdigest()
    return {
        "content-type": "application/json",
        "authorization": f"SHA256 Credential={app_id}, Timestamp={timestamp}, Signature={signature}",
    }


def search_shopee(query, creds):
    return shopee_offers(f"keyword:{json.dumps(query)},sortType:1,page:1,limit:50", creds)


def shopee_item(url, creds):
    """O anúncio já aprovado, pelo número dele. `None` quando saiu do ar ou do programa de afiliados."""
    shop_id, item_id = re.fullmatch(r"https://shopee\.com\.br/product/(\d+)/(\d+)", url).groups()
    offers = shopee_offers(f"shopId:{shop_id},itemId:{item_id},page:1,limit:1", creds)
    return next((offer for offer in offers if offer["url"] == url), None)


def shopee_offers(arguments, creds):
    app_id, secret = creds
    graphql = (
        "{productOfferV2(%s){nodes{productName priceMin priceMax productLink offerLink shopName shopType ratingStar sales"
        " commissionRate}}}" % arguments
    )
    payload = json.dumps({"query": graphql}, separators=(",", ":"))
    headers = shopee_headers(app_id, secret, payload, int(time.time()))
    data = fetch(SHOPEE_URL, payload.encode(), headers)
    if data.get("errors"):
        raise SourceError(str(data["errors"][0].get("message", "erro da API")))
    return [
        {
            "title": item["productName"],
            "price_cents": to_cents(item["priceMin"]),
            "url": item["productLink"],
            "affiliate_url": item.get("offerLink"),
            "imported": None,
            # Anúncio com variações: o preço mínimo pode ser de outra peça.
            "single_price": item.get("priceMax") is None or to_cents(item["priceMax"]) == to_cents(item["priceMin"]),
            "shop": item.get("shopName"),
            "shop_type": item.get("shopType") or [],
            "rating": float(item.get("ratingStar") or 0),
            "sales": int(item.get("sales") or 0),
            "commission": float(item.get("commissionRate") or 0),
        }
        for item in data["data"]["productOfferV2"]["nodes"]
    ]


_mercado_livre_tokens = {}


def mercado_livre_token(creds):
    """Token de aplicação (Client Credentials), pedido uma vez por execução. Não fica salvo em arquivo."""
    if creds[0] not in _mercado_livre_tokens:
        app_id, secret = creds
        body = urllib.parse.urlencode(
            {"grant_type": "client_credentials", "client_id": app_id, "client_secret": secret}
        ).encode()
        data = fetch(f"{MERCADO_LIVRE_URL}/oauth/token", body, {"content-type": "application/x-www-form-urlencoded"})
        _mercado_livre_tokens[app_id] = data["access_token"]
    return _mercado_livre_tokens[creds[0]]


def search_mercado_livre(query, creds):
    """Busca no catálogo de produtos: `/sites/MLB/search` responde 403 mesmo com token."""
    headers = {"authorization": f"Bearer {mercado_livre_token(creds)}"}
    args = urllib.parse.urlencode({"site_id": "MLB", "status": "active", "q": query, "limit": 10})
    found, denied = [], None
    for product in fetch(f"{MERCADO_LIVRE_URL}/products/search?{args}", headers=headers).get("results", []):
        try:
            items = fetch(f"{MERCADO_LIVRE_URL}/products/{product['id']}/items", headers=headers).get("results", [])
        except SourceError as error:
            if str(error) == "HTTP 404":  # produto do catálogo sem anúncio ativo
                continue
            if str(error) == "HTTP 403":  # a loja nega os anúncios de alguns produtos
                denied = error
                continue
            raise
        items = [item for item in items if item.get("currency_id") == "BRL" and item.get("price")]
        if not items:
            continue
        best = min(items, key=lambda item: item["price"])
        found.append(
            {
                "title": product["name"],
                "price_cents": to_cents(best["price"]),
                "url": f"https://www.mercadolivre.com.br/p/{product['id']}",
                "affiliate_url": None,
                "imported": None,
            }
        )
    if denied and not found:
        raise denied
    return found


SOURCES = {"AliExpress": search_aliexpress, "Shopee": search_shopee, "Mercado Livre": search_mercado_livre}


# Acessório ou peça usada que leva o nome da peça certa no título.
NOT_THE_PART = (
    r"\b(espelho|backplate|capa|cover|tampa|defletor|adesivo|suporte|cabo|ventoinha|usad[oa]|recondicionad[oa]|defeito|sucata"
    r"|somente a? ?caixa|caixa vazia|dissipador|parafusos?|reembalad[oa]|pc gamer|pc completo)\b"
)


def matches(title, search):
    text = title.lower()
    if re.search(NOT_THE_PART, text):
        return False
    return all(re.search(p, text, re.I) for p in search["require"]) and not any(
        re.search(p, text, re.I) for p in search.get("reject", [])
    )


def sold_by(offer):
    """Selo de loja oficial da Shopee (tipo 1), que o modo Seguro aceita. O resto é parceiro."""
    return "official" if 1 in offer.get("shop_type", []) and offer.get("shop") else "partner"


def trusted(offer, reference):
    """Preço de uma variação só, loja bem avaliada e com vendas (ou loja oficial), e valor que não é bom demais."""
    official = sold_by(offer) == "official"
    return (
        offer.get("single_price", False)
        and (offer["rating"] >= 4.7 and (official or offer["sales"] >= 3))
        and (reference is None or offer["price_cents"] >= reference * 0.6)
    )


def now_iso():
    return dt.datetime.now(dt.timezone.utc).strftime("%Y-%m-%dT%H:%M:%SZ")


def brl(cents):
    return f"R$ {cents / 100:,.2f}".replace(",", "_").replace(".", ",").replace("_", ".")


def host_ok(url, domain):
    host = urllib.parse.urlsplit(url).hostname or ""
    return url.startswith("https://") and (host == domain or host.endswith("." + domain))


def load(path):
    return json.loads(path.read_text(encoding="utf-8"))


def save_offer(component_id, store, price_cents, url, affiliate_url, imported, usd_brl, origin, title, observed_at, seller=None, who="partner"):
    catalog = load(CATALOG)
    if component_id not in {component["id"] for component in catalog["components"]}:
        sys.exit(f"A peça {component_id} não está em data/catalog.json. Cadastre a ficha dela antes.")
    if not host_ok(url, HOSTS[store]):
        sys.exit(f"O link precisa ser https e do site {HOSTS[store]}.")
    if imported and not usd_brl:
        sys.exit("Oferta importada precisa de --dolar para estimar o imposto.")
    total = import_total(price_cents, usd_brl) if imported else price_cents
    slug = re.sub(r"[^a-z0-9]+", "-", store.lower()).strip("-")
    price_id = f"{component_id}-{slug}"
    note = f"Anúncio: {title}." if title else ""
    if imported:
        note += (
            f" Preço na loja: {brl(price_cents)}. Total com imposto estimado a US$ 1 = {brl(round(usd_brl * 100))}"
            " e ICMS de 20%; o valor final aparece no pagamento."
        )
    record = {
        "id": price_id,
        "component_id": component_id,
        "store": store,
        "price_cents": total,
        "currency": "BRL",
        "url": url,
        "in_stock": True,
        "observed_at": observed_at,
        "origin": origin,
        # Nestas três lojas quem vende é sempre um lojista de dentro do site, com selo de oficial ou sem.
        "sold_by": who,
        "source": f"{store} - " + ("API oficial de afiliados" if origin == "api" else "página do produto"),
    }
    if imported:
        record["import_tax_cents"] = total - price_cents
    if affiliate_url and affiliate_url != url:
        record["affiliate_url"] = affiliate_url
    if note:
        record["note"] = note.strip()
    if seller:
        record["seller"] = seller
    prices = catalog["prices"]
    position = next((i for i, price in enumerate(prices) if price["id"] == price_id), None)
    if position is None:
        prices.append(record)
    else:
        prices[position] = record
    catalog["updated_at"] = max(catalog["updated_at"], observed_at)
    CATALOG.write_text(json.dumps(catalog, ensure_ascii=False, indent=2) + "\n", encoding="utf-8")
    print(f"{price_id}: {brl(total)}" + (f" (inclui {brl(total - price_cents)} de imposto estimado)" if imported else ""))


def current_prices():
    """Menor preço em estoque de cada peça, para mostrar o que melhora o catálogo."""
    best = {}
    for price in load(CATALOG)["prices"]:
        if price["in_stock"]:
            best[price["component_id"]] = min(price["price_cents"], best.get(price["component_id"], price["price_cents"]))
    return best


def shop_line(offer):
    if not offer.get("shop"):
        return ""
    price = "preço único" if offer["single_price"] else "PREÇO VARIA"
    return f"     {offer['shop']} · nota {offer['rating']:.1f} · {offer['sales']} vendas · tipo {offer['shop_type']} · {price}\n"


def with_retry(search_store, query, creds, pause):
    """A Shopee responde "System Error" de vez em quando: vale uma segunda e uma terceira tentativa."""
    for wait in (3, 8, None):
        try:
            return search_store(query, creds)
        except SourceError as error:
            if wait is None or str(error).startswith("HTTP 4"):
                raise
            time.sleep(wait * pause)


def command_search(args):
    searches = [s for s in load(SEARCHES)["searches"] if not args.peca or s["component_id"] in args.peca]
    found, ran = [], 0
    for store, search_store in SOURCES.items():
        creds = [os.environ.get(name, "") for name in CREDENTIALS[store]]
        if not all(creds):
            print(f"{store}: pulado, falta " + ", ".join(n for n, v in zip(CREDENTIALS[store], creds) if not v))
            continue
        ran += 1
        failures = 0
        for search in searches:
            try:
                offers = with_retry(search_store, search["query"], creds, args.pausa)
                failures = 0
            except (SourceError, KeyError, TypeError, ValueError) as error:
                detail = error.detail if isinstance(error, SourceError) else "resposta em formato inesperado"
                print(f"{store}: falhou em {search['component_id']} ({detail})")
                failures += 1
                if failures == 3:
                    print(f"{store}: três falhas seguidas, parei nela")
                    break
                continue
            good = sorted((o for o in offers if matches(o["title"], search)), key=lambda o: o["price_cents"])
            found += [{"component_id": search["component_id"], "store": store, **o} for o in good[: None if args.confiaveis else args.limite]]
            time.sleep(args.pausa)
    if not ran:
        sys.exit("Nenhuma loja configurada. Veja docs/process/OFERTAS.md.")
    best = current_prices()
    if args.confiaveis:
        found = [offer for offer in found if "shop" not in offer or trusted(offer, best.get(offer["component_id"]))]
    if args.mais_baratas:
        found = [offer for offer in found if offer["price_cents"] < best.get(offer["component_id"], float("inf"))]
    observed_at = now_iso()
    for number, offer in enumerate(found, 1):
        offer.update(number=number, observed_at=observed_at)
        print(f"{number:>3}. {brl(offer['price_cents']):>12}  {offer['store']:<14} {offer['component_id']}"
              f" (hoje: {brl(best[offer['component_id']]) if offer['component_id'] in best else 'sem oferta'})\n"
              f"     {offer['title'][:110]}\n{shop_line(offer)}     {offer['url']}")
    args.arquivo.write_text(json.dumps(found, ensure_ascii=False, indent=2) + "\n", encoding="utf-8")
    print(f"{len(found)} candidatas. Confira cada link e rode: aprovar NÚMEROS [--importado NÚMEROS]")


def command_approve(args):
    offers = {offer["number"]: offer for offer in load(args.arquivo)}
    unknown = [n for n in args.numeros + args.importado if n not in offers]
    if unknown or not set(args.importado) <= set(args.numeros):
        sys.exit("Os números precisam estar na lista de candidatas, e --importado só aceita números aprovados.")
    for number in args.numeros:
        offer = offers[number]
        save_offer(offer["component_id"], offer["store"], offer["price_cents"], offer["url"], offer["affiliate_url"],
                   number in args.importado, args.dolar, "api", offer["title"], offer["observed_at"], offer.get("shop"), sold_by(offer))


# Mudança maior que esta não entra sozinha: o anúncio pode ter trocado de produto.
BIG_CHANGE = 0.30


def refresh(price, offer, search, usd_brl, observed_at):
    """Confere de novo um anúncio aprovado. Devolve o que mudou; levanta ValueError se uma pessoa precisa olhar."""
    if offer is None:
        price.update(in_stock=False, observed_at=observed_at)
        return "saiu do ar"
    if not matches(offer["title"], search):
        raise ValueError(f"o título mudou: {offer['title'][:80]}")
    if not offer["single_price"]:
        raise ValueError("o anúncio passou a ter preços diferentes por variação")
    imported = price.get("import_tax_cents") is not None
    if imported and not usd_brl:
        raise ValueError("oferta importada precisa da cotação do dólar")
    total = import_total(offer["price_cents"], usd_brl) if imported else offer["price_cents"]
    old = price["price_cents"]
    if abs(total - old) > old * BIG_CHANGE:
        raise ValueError(f"mudou mais de {BIG_CHANGE:.0%}: {brl(old)} -> {brl(total)}")
    price.update(price_cents=total, in_stock=True, observed_at=observed_at)
    if imported:
        price["import_tax_cents"] = total - offer["price_cents"]
    if offer.get("affiliate_url"):
        price["affiliate_url"] = offer["affiliate_url"]
    changes = [f"{brl(old)} -> {brl(total)}"] if total != old else []
    # A loja pode ganhar ou perder o selo de oficial, e com ele a entrada no modo Seguro.
    if offer.get("shop"):
        price["seller"] = offer["shop"]
        if sold_by(offer) != price["sold_by"]:
            price["sold_by"] = sold_by(offer)
            changes.append("virou loja oficial" if price["sold_by"] == "official" else "deixou de ser loja oficial")
    return ", ".join(changes) or "igual"


def dollar():
    """Cotação de venda do Banco Central no último dia útil, com 2% de folga. `None` se não der para ler."""
    today = dt.date.today()
    query = urllib.parse.urlencode({
        "@i": f"'{today - dt.timedelta(days=10):%m-%d-%Y}'", "@f": f"'{today:%m-%d-%Y}'", "$format": "json",
    }, safe="@'$")
    try:
        rows = fetch("https://olinda.bcb.gov.br/olinda/servico/PTAX/versao/v1/odata/"
                     f"CotacaoDolarPeriodo(dataInicial=@i,dataFinalCotacao=@f)?{query}")["value"]
        return round(max(rows, key=lambda row: row["dataHoraCotacao"])["cotacaoVenda"] * 1.02, 4)
    except (SourceError, KeyError, ValueError):
        return None


def command_refresh(args):
    creds = [os.environ.get(name, "") for name in CREDENTIALS["Shopee"]]
    if not all(creds):
        print("Shopee: pulada, falta a chave.")
        return
    catalog = load(CATALOG)
    searches = {search["component_id"]: search for search in load(SEARCHES)["searches"]}
    usd_brl = args.dolar or dollar()
    for price in catalog["prices"]:
        if price["store"] != "Shopee" or price["origin"] != "api":
            continue
        try:
            offer = with_retry(shopee_item, price["url"], creds, args.pausa)
            result = refresh(price, offer, searches[price["component_id"]], usd_brl, now_iso())
            catalog["updated_at"] = max(catalog["updated_at"], price["observed_at"])
            print(f"{price['id']}: {result}")
        except (SourceError, KeyError, TypeError, ValueError, AttributeError) as error:
            # Fica com a data antiga: se ninguém olhar, a oferta vence em 30 dias e sai das recomendações.
            print(f"{price['id']}: NÃO ATUALIZADO, {error}")
        time.sleep(args.pausa)
    CATALOG.write_text(json.dumps(catalog, ensure_ascii=False, indent=2) + "\n", encoding="utf-8")


def command_add(args):
    save_offer(args.peca, args.loja, to_cents(args.preco), args.link, args.afiliado, args.importado, args.dolar,
               "manual", args.titulo, now_iso())


def main(argv=None):
    parser = argparse.ArgumentParser(description="Pesquisa e cadastra ofertas de AliExpress, Shopee e Mercado Livre.")
    commands = parser.add_subparsers(dest="command", required=True)
    search = commands.add_parser("buscar", help="pesquisa nas APIs configuradas")
    search.add_argument("--peca", action="append", help="só esta peça (pode repetir)")
    search.add_argument("--limite", type=int, default=3, help="ofertas por peça e loja")
    search.add_argument("--pausa", type=float, default=1.0, help="segundos entre consultas")
    search.add_argument("--mais-baratas", action="store_true", help="só o que custa menos que o catálogo, sem contar imposto")
    search.add_argument("--confiaveis", action="store_true", help="só loja bem avaliada, com vendas e um preço só")
    search.set_defaults(run=command_search)
    approve = commands.add_parser("aprovar", help="grava as escolhidas no catálogo")
    approve.add_argument("numeros", type=int, nargs="+")
    approve.add_argument("--importado", type=int, nargs="*", default=[], help="números enviados do exterior")
    approve.set_defaults(run=command_approve)
    for command in (search, approve):
        command.add_argument("--arquivo", type=Path, default=CANDIDATES)
    update = commands.add_parser("atualizar", help="lê de novo, pela API, os anúncios da Shopee já aprovados")
    update.add_argument("--pausa", type=float, default=1.0, help="segundos entre consultas")
    update.set_defaults(run=command_refresh)
    add = commands.add_parser("adicionar", help="cadastra uma oferta vista na página da loja")
    add.add_argument("--peca", required=True)
    add.add_argument("--loja", required=True, choices=list(HOSTS))
    add.add_argument("--preco", required=True)
    add.add_argument("--link", required=True)
    add.add_argument("--afiliado")
    add.add_argument("--titulo", default="")
    add.add_argument("--importado", action="store_true")
    add.set_defaults(run=command_add)
    for command in (approve, add, update):
        command.add_argument("--dolar", type=float, help="cotação do dólar em reais, para o imposto")
    args = parser.parse_args(argv)
    args.run(args)


if __name__ == "__main__":
    main()
