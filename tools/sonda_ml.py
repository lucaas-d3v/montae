import os, time, urllib.parse
import ofertas as o
c=(os.environ["MERCADO_LIVRE_APP_ID"],os.environ["MERCADO_LIVRE_SECRET"])
h={"authorization":f"Bearer {o.mercado_livre_token(c)}"}
def g(p):
    time.sleep(1.5)
    try: return o.fetch(o.MERCADO_LIVRE_URL+p,headers=h)
    except o.SourceError as e: print("  erro",e.detail); return None
for q in ("ryzen 5 5500","kingston KVR32N22S8/8","placa mae gigabyte a520m k v2"):
    r=g("/products/search?"+urllib.parse.urlencode({"site_id":"MLB","status":"active","q":q,"limit":4}))
    for p in (r or {}).get("results",[])[:3]:
        d=g("/products/"+p["id"]) or {}
        b=d.get("buy_box_winner") or {}
        print(p["id"],p["name"][:60],"| buybox:",{k:b.get(k) for k in ("item_id","price","currency_id","seller_id","official_store_id")})
        i=g("/products/"+p["id"]+"/items")
        if i: print("   itens",len(i.get("results",[])),[x.get("price") for x in i.get("results",[])][:5])
g("/highlights/MLB/category/MLB1693")
g("/sites/MLB/search?q=ryzen")
