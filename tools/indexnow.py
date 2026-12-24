#!/usr/bin/env python3
"""Avisa os buscadores do IndexNow (Bing, entre outros; o Google não participa) das páginas do sitemap.

    python3 tools/indexnow.py            # mostra o que seria enviado
    python3 tools/indexnow.py --enviar   # envia

Rode depois de publicar páginas novas ou mudadas. A chave é pública: o arquivo dela, na raiz do site, prova que o aviso é nosso.
"""
import argparse
import json
import pathlib
import re
import sys
import urllib.parse
import urllib.request

ROOT = pathlib.Path(__file__).resolve().parent.parent
SITE = "https://montae-site.onrender.com"
ENDPOINT = "https://api.indexnow.org/indexnow"


def key():
    keys = [path.stem for path in (ROOT / "frontend" / "public").glob("*.txt") if re.fullmatch(r"[0-9a-f]{32}", path.stem)]
    if len(keys) != 1:
        sys.exit("Era para haver um arquivo de chave em frontend/public.")
    return keys[0]


def payload(site, sitemap, secret):
    urls = re.findall(r"<loc>([^<]+)</loc>", sitemap)
    if not urls or any(not url.startswith(site) for url in urls):
        sys.exit("O sitemap está vazio ou tem endereço de outro site.")
    return {"host": urllib.parse.urlsplit(site).hostname, "key": secret, "keyLocation": f"{site}/{secret}.txt", "urlList": urls}


def fetch(url):
    with urllib.request.urlopen(url, timeout=60) as response:
        return response.read().decode("utf-8")


def main(argv=None):
    parser = argparse.ArgumentParser(description="Avisa o Bing das páginas do sitemap.")
    parser.add_argument("--site", default=SITE)
    parser.add_argument("--enviar", action="store_true")
    args = parser.parse_args(argv)
    site, secret = args.site.rstrip("/"), key()
    if fetch(f"{site}/{secret}.txt").strip() != secret:
        sys.exit("O arquivo da chave ainda não está no ar.")
    body = payload(site, fetch(f"{site}/sitemap.xml"), secret)
    print(f"{len(body['urlList'])} endereços de {body['host']}")
    if not args.enviar:
        return
    request = urllib.request.Request(ENDPOINT, json.dumps(body).encode(), {"Content-Type": "application/json; charset=utf-8"})
    with urllib.request.urlopen(request, timeout=60) as response:
        print(f"Resposta: {response.status} (200 ou 202 quer dizer recebido)")


if __name__ == "__main__":
    main()
