import zlib
#!/usr/bin/env python3
import base64, glob, concurrent.futures, html, http.cookiejar, json, os, re, secrets, sys, threading, time, urllib.parse, urllib.request

UA = "Mozilla/5.0 (X11; Linux aarch64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/126.0 Safari/537.36"

def fetch(url, data=None, headers=None, timeout=16):
    hdrs = {"User-Agent": UA, "Accept-Language": "en-US,en;q=0.9"}
    if headers: hdrs.update(headers)
    req = urllib.request.Request(url, data=data, headers=hdrs)
    with urllib.request.urlopen(req, timeout=timeout) as r:
        return r.read()

def _rv(b, i):
    r = s = 0
    while True:
        x = b[i]; i += 1
        r |= (x & 0x7F) << s
        if not (x & 0x80): return r, i
        s += 7

def sync_cookie(data_dir):
    cfgs = glob.glob(os.path.join(data_dir, "IsolatedStorage", "**", "account.config"), recursive=True)
    if not cfgs: return False, "no account.config"
    token, user = "", ""
    for cfg in cfgs:
        try:
            dec = zlib.decompress(open(cfg, "rb").read(), -15)
            i = 0
            while i < len(dec):
                tag, i = _rv(dec, i); fn, wt = tag >> 3, tag & 7
                if wt == 2:
                    ln, i = _rv(dec, i); sub = dec[i:i+ln]; i += ln
                    if fn == 4:
                        j = 0; k = v = ""
                        while j < len(sub):
                            t2, j = _rv(sub, j); f2, w2 = t2 >> 3, t2 & 7
                            if w2 == 2:
                                l2, j = _rv(sub, j); val = sub[j:j+l2].decode("utf-8", "ignore"); j += l2
                                if f2 == 1: k = val
                                elif f2 == 2: v = val
                            elif w2 == 0: _, j = _rv(sub, j)
                        if v.startswith("ey"): user, token = k, v
                elif wt == 0: _, i = _rv(dec, i)
        except Exception:
            pass
        if token: break
    if not token: return False, "no refresh token"
    cj = http.cookiejar.CookieJar()
    op = urllib.request.build_opener(urllib.request.HTTPCookieProcessor(cj))
    fin_data = urllib.parse.urlencode({"nonce": token, "sessionid": secrets.token_hex(12), "redir": "https://steamcommunity.com/my/"}).encode()
    fin = json.loads(op.open(urllib.request.Request("https://login.steampowered.com/jwt/finalizelogin", data=fin_data, headers={"User-Agent": UA}), timeout=15).read().decode())
    sid = str(fin.get("steamID", ""))
    for ti in fin.get("transfer_info", []):
        pr = dict(ti.get("params", {})); pr["steamID"] = sid
        try: op.open(urllib.request.Request(ti["url"], data=urllib.parse.urlencode(pr).encode(), headers={"User-Agent": UA}), timeout=12).read()
        except Exception: pass
    ck_val = ""
    for c in cj:
        if c.name == "steamLoginSecure" and "steamcommunity" in c.domain: ck_val = c.value; break
    if not ck_val:
        for c in cj:
            if c.name == "steamLoginSecure": ck_val = c.value; break
    if not ck_val: return False, "no cookie returned"
    os.makedirs(data_dir, exist_ok=True)
    open(os.path.join(data_dir, "steam_cookie.txt"), "w").write("steamLoginSecure=" + ck_val)
    if user:
        open(os.path.join(data_dir, "steam_user.txt"), "w").write(user)
    return True, user

def _cookie_valid(cookie_str):
    try:
        raw = cookie_str.strip().split("=", 1)[-1]
        jwt = urllib.parse.unquote(raw).split("||")[-1].split(".")[1]
        jwt += "=" * (-len(jwt) % 4)
        exp = json.loads(base64.urlsafe_b64decode(jwt)).get("exp", 0)
        return exp > time.time() + 300
    except Exception:
        return False

def get_auth_opener(data_dir):
    cp = os.path.join(data_dir, "steam_cookie.txt")
    ck_raw = open(cp).read().strip() if os.path.isfile(cp) else ""
    if not ck_raw or not _cookie_valid(ck_raw):
        ok, _ = sync_cookie(data_dir)
        if ok and os.path.isfile(cp):
            ck_raw = open(cp).read().strip()
    cj = http.cookiejar.CookieJar()
    def set_c(name, value, sec=False):
        cj.set_cookie(http.cookiejar.Cookie(0, name, value, None, False, ".steamcommunity.com", True, True, "/", True, sec, None, False, None, None, {}))
    has_login = False
    if ck_raw:
        val = ck_raw.split("=", 1)[1] if "=" in ck_raw else ck_raw
        if val:
            set_c("steamLoginSecure", val, sec=True)
            set_c("sessionid", secrets.token_hex(12), sec=False)
            has_login = True
    set_c("wants_mature_content", "1", sec=False)
    set_c("birthtime", "631152001", sec=False)
    set_c("lastagecheckage", "1-0-1990", sec=False)
    opener = urllib.request.build_opener(urllib.request.HTTPCookieProcessor(cj))
    opener.addheaders = [("User-Agent", UA), ("Accept-Language", "en-US,en;q=0.9")]
    return opener, has_login

def decode_str(s):
    try: return json.loads('"' + s.replace('\n', '\\n').replace('\r', '') + '"')
    except Exception: return html.unescape(s)

def thumb_url(u):
    u = html.unescape(u or "").strip()
    if u and "imw=" not in u and ("steamusercontent.com" in u or "steamuserimages" in u):
        u += ("&" if "?" in u else "?") + "imw=220&imh=165&ima=fit&impolicy=Letterbox&letterbox=true"
    return u

def parse_ssr_or_html(raw):
    txt = raw.replace('\\\\"', '\\"').replace('\\"', '"').replace('\\/', '/')
    items, seen = [], set()
    matches = list(re.finditer(r'"publishedfileid"\s*:\s*"(\d+)"', txt))
    for i, m in enumerate(matches):
        wid = m.group(1)
        if wid in seen: continue
        end = matches[i + 1].start() if i + 1 < len(matches) else m.start() + 4500
        blk = txt[m.start():min(end, m.start() + 4500)]
        tm = re.search(r'"title"\s*:\s*"((?:[^"\\]|\\.)*)"', blk)
        pm = re.search(r'"preview_url"\s*:\s*"(https?://[^"]+)"', blk) or re.search(r'(https://(?:images\.steamusercontent\.com|steamuserimages-a\.akamaihd\.net)/ugc/[^"\s\\]+)', blk)
        if not tm or not pm: continue
        title = decode_str(tm.group(1)).strip()
        if not title: continue
        sm = re.search(r'"file_size"\s*:\s*"?(\d+)"?', blk)
        sz = int(sm.group(1)) if sm else 0
        res_tag = ""; age_tag = ""; kind = ""
        for t in re.findall(r'"tag"\s*:\s*"([^"]+)"', blk):
            if t in ("Video", "Scene", "Web"): kind = t
            if t in ("Mature", "Questionable", "Everyone"):
                age_tag = t
            elif not res_tag and (("x" in t and any(ch.isdigit() for ch in t)) or t in ("Mobile", "Ultrawide", "Dual Monitor", "Other resolution")):
                res_tag = t.replace(" ", "") if "x" in t else t
        tag_lbl = " · ".join([x for x in [kind if "kind" in locals() else "", res_tag, "18+" if age_tag == "Mature" else ""] if x])
        seen.add(wid)
        items.append({"id": wid, "title": title, "thumb": thumb_url(pm.group(1)), "size": sz, "res": tag_lbl})
        if len(items) >= 30: break
    if not items:
        for blk in re.split(r'class="workshopItem\b', raw)[1:]:
            im = re.search(r'sharedfiles/filedetails/\?id=(\d+)', blk) or re.search(r'data-publishedfileid="(\d+)"', blk)
            tm = re.search(r'class="workshopItemTitle[^"]*">([^<]+)</div>', blk)
            pm = re.search(r'<img[^>]*class="workshopItemPreviewImage[^"]*"[^>]*src="([^"]+)"', blk)
            if im and tm:
                wid = im.group(1)
                if wid in seen: continue
                seen.add(wid)
                items.append({"id": wid, "title": html.unescape(tm.group(1)).strip(), "thumb": thumb_url(pm.group(1)) if pm else "", "size": 0, "res": ""})
                if len(items) >= 30: break
    return items

def query_published_details(ids):
    if not ids: return []
    form = [("itemcount", str(len(ids)))] + [(f"publishedfileids[{i}]", wid) for i, wid in enumerate(ids)]
    body = urllib.parse.urlencode(form).encode()
    try:
        raw = fetch("https://api.steampowered.com/ISteamRemoteStorage/GetPublishedFileDetails/v1/", data=body, timeout=15)
        data = json.loads(raw.decode("utf-8", "ignore"))
        out = []
        for d in data.get("response", {}).get("publishedfiledetails", []):
            if d.get("result") != 1: continue
            tags = [t.get("tag", "") for t in d.get("tags", [])]
            if tags and ("Application" in tags or "Web" in tags): continue
            if tags and "Video" not in tags and "Scene" not in tags: continue
            kind = "Video" if "Video" in tags else "Scene"
            res_tag, age_tag = "", ""
            for t in tags:
                if t in ("Mature", "Questionable", "Everyone"): age_tag = t
                elif not res_tag and (("x" in t and any(ch.isdigit() for ch in t)) or t in ("Mobile", "Ultrawide", "Dual Monitor", "Other resolution")):
                    res_tag = t.replace(" ", "") if "x" in t else t
            tag_lbl = " · ".join([x for x in [kind if "kind" in locals() else "", res_tag, "18+" if age_tag == "Mature" else ""] if x])
            out.append({"id": str(d.get("publishedfileid", "")), "title": d.get("title", "").strip(), "thumb": thumb_url(d.get("preview_url", "")), "size": int(d.get("file_size", 0) or 0), "res": tag_lbl})
        return out
    except Exception:
        return []

def _varint(n):
    out = bytearray()
    while True:
        b = n & 0x7F; n >>= 7
        if n: out.append(b | 0x80)
        else: out.append(b); break
    return bytes(out)
def _pb_var(f, n): return _varint((f << 3) | 0) + _varint(n)
def _pb_bytes(f, b): return _varint((f << 3) | 2) + _varint(len(b)) + b

def begin_web_qr():
    dev = _pb_bytes(1, b"LiveWall") + _pb_var(2, 2)
    req_pb = _pb_bytes(1, b"LiveWall") + _pb_var(2, 2) + _pb_bytes(3, dev) + _pb_bytes(4, b"Community")
    form = urllib.parse.urlencode({"input_protobuf_encoded": base64.b64encode(req_pb).decode(), "format": "json"}).encode()
    return json.loads(fetch("https://api.steampowered.com/IAuthenticationService/BeginAuthSessionViaQR/v1/", data=form).decode()).get("response", {})

def cmd_webqr(data_dir):
    r = begin_web_qr()
    cid = int(r["client_id"]); rid = base64.b64decode(r["request_id"]); url = r["challenge_url"]
    iv = max(2.0, float(r.get("interval", 5.0)))
    print("QR_URL " + url, flush=True)
    deadline = time.time() + 180; refresh_token = ""; account_name = ""
    while time.time() < deadline:
        time.sleep(iv)
        poll_pb = _pb_var(1, cid) + _pb_bytes(2, rid)
        form = urllib.parse.urlencode({"input_protobuf_encoded": base64.b64encode(poll_pb).decode(), "format": "json"}).encode()
        pr = json.loads(fetch("https://api.steampowered.com/IAuthenticationService/PollAuthSessionStatus/v1/", data=form).decode()).get("response", {})
        if pr.get("new_challenge_url"):
            if pr.get("new_client_id"): cid = int(pr["new_client_id"])
            print("QR_URL " + pr["new_challenge_url"], flush=True)
        if pr.get("refresh_token"):
            refresh_token = pr["refresh_token"]; account_name = pr.get("account_name", "steam"); break
    if not refresh_token: print("WEB_ERR timeout", flush=True); sys.exit(1)
    cj = http.cookiejar.CookieJar()
    opener = urllib.request.build_opener(urllib.request.HTTPCookieProcessor(cj))
    fin_data = urllib.parse.urlencode({"nonce": refresh_token, "sessionid": secrets.token_hex(12), "redir": "https://steamcommunity.com/my/myworkshopfiles/"}).encode()
    fin = json.loads(opener.open(urllib.request.Request("https://login.steampowered.com/jwt/finalizelogin", data=fin_data, headers={"User-Agent": UA}), timeout=15).read().decode())
    steam_id = str(fin.get("steamID", ""))
    for ti in fin.get("transfer_info", []):
        params = dict(ti.get("params", {})); params["steamID"] = steam_id
        try: opener.open(urllib.request.Request(ti.get("url", ""), data=urllib.parse.urlencode(params).encode(), headers={"User-Agent": UA}), timeout=12).read()
        except Exception: pass
    cookie_val = ""
    for c in cj:
        if c.name == "steamLoginSecure" and "steamcommunity" in c.domain: cookie_val = c.value; break
    if not cookie_val:
        for c in cj:
            if c.name == "steamLoginSecure": cookie_val = c.value; break
    if not cookie_val: print("WEB_ERR no cookie", flush=True); sys.exit(1)
    os.makedirs(data_dir, exist_ok=True)
    with open(os.path.join(data_dir, "steam_cookie.txt"), "w") as f:
        f.write("steamLoginSecure=" + cookie_val)
    print("WEB_OK " + account_name, flush=True)

def cmd_search(data_dir, query, page, sort="trend", days="7", res="", max_mb=0, tags_csv="", excl_csv="", kind="Both"):
    opener, _ = get_auth_opener(data_dir)
    sort_use = "textrelevance" if (query.strip() and sort == "trend") else (sort or "trend")
    params = [("appid", "431960"), ("searchtext", query),
              ("browsesort", sort_use), ("section", "readytouseitems"), ("actualsort", sort_use)]
    if sort_use == "trend" and days and days != "0":
        params.append(("days", str(days)))
    if kind == "Video": params.append(("requiredtags[]", "Video"))
    elif kind == "Scene": params.append(("requiredtags[]", "Scene"))
    if res.strip():
        params.append(("requiredtags[]", res.strip()))
    for tg in tags_csv.split(","):
        tg = tg.strip()
        if tg: params.append(("requiredtags[]", tg))
    params.append(("excludedtags[]", "Application"))
    params.append(("excludedtags[]", "Web"))
    for ex in excl_csv.split(","):
        ex = ex.strip()
        if ex: params.append(("excludedtags[]", ex))

    collected, seen = [], set()
    p_cur = page
    max_bytes = max_mb * 1048576 if max_mb > 0 else 0
    for _ in range(2 if max_bytes > 0 else 1):
        qp = params + [("p", str(p_cur))]
        raw = opener.open("https://steamcommunity.com/workshop/browse/?" + urllib.parse.urlencode(qp), timeout=16).read().decode("utf-8", "ignore")
        batch = parse_ssr_or_html(raw)
        if not batch: break
        for it in batch:
            if it["id"] in seen: continue
            if max_bytes > 0 and it["size"] > 0 and it["size"] > max_bytes: continue
            seen.add(it["id"])
            collected.append(it)
        if len(collected) >= 18: break
        p_cur += 1
    print(json.dumps(collected, ensure_ascii=False))

def cmd_subs(data_dir, page):
    opener, has_login = get_auth_opener(data_dir)
    if not has_login: sys.stderr.write("NEED_WEB_QR\n"); print("[]"); sys.exit(2)
    url = f"https://steamcommunity.com/my/myworkshopfiles/?appid=431960&browsefilter=mysubscriptions&p={page}&numperpage=30"
    raw = opener.open(url, timeout=16).read().decode("utf-8", "ignore")
    if "g_steamID = false" in raw or 'id="loginForm"' in raw or ("Sign In" in raw[:2500] and "global_action_link" in raw[:2500]):
        sys.stderr.write("NEED_WEB_QR\n"); print("[]"); sys.exit(2)
    items = parse_ssr_or_html(raw)
    if items:
        print(json.dumps(items, ensure_ascii=False)); return
    ids, seen = [], set()
    for m in re.finditer(r'sharedfiles/filedetails/\?id=(\d+)', raw):
        wid = m.group(1)
        if wid not in seen: seen.add(wid); ids.append(wid)
    print(json.dumps(query_published_details(ids[:30]) if ids else [], ensure_ascii=False))

def cmd_batch():
    jobs = json.loads(sys.stdin.read() or "[]")
    lk = threading.Lock()
    def work(job):
        wid, url, out_path = job
        try:
            if not os.path.isfile(out_path):
                data = fetch(url, timeout=8)
                os.makedirs(os.path.dirname(out_path), exist_ok=True)
                tmp = out_path + ".part"
                with open(tmp, "wb") as f: f.write(data)
                os.replace(tmp, out_path)
            with lk: print(wid, flush=True)
        except Exception:
            pass
    with concurrent.futures.ThreadPoolExecutor(max_workers=4) as ex:
        list(ex.map(work, jobs))


def parse_motionbgs(raw):
    items, seen = [], set()
    pat_card = re.compile(r'<a[^>]*title=\x22([^\x22]+)\x22[^>]*href=([\x27\x22]?)(/[a-z0-9-]+)/?\2[^>]*>(.*?)</a>', re.S | re.I)
    pat_img = re.compile(r'<img[^>]*src=([\x27\x22]?)(/i/c/[^\s>\x27\x22]+)\1', re.I)
    pat_frm = re.compile(r'class=[\x27\x22]?frm[\x27\x22]?>\s*([^<\s]+)', re.I)
    pat_ttl = re.compile(r'class=[\x27\x22]?ttl[\x27\x22]?>([^<]+)', re.I)
    for m in pat_card.finditer(raw):
        title_raw, slug, inner = m.group(1), m.group(3), m.group(4)
        if slug in seen or slug.startswith(("/tag:", "/page/", "/search", "/static/", "/media/", "/dl/")):
            continue
        if "<img" not in inner or "ttl" not in inner:
            continue
        img_m = pat_img.search(inner)
        if not img_m:
            continue
        thumb = "https://motionbgs.com" + img_m.group(2)
        id_m = re.search(r'/media/(\d+)/', img_m.group(2))
        wid = "mbg_" + (id_m.group(1) if id_m else slug.strip("/"))
        frm_m = pat_frm.search(inner)
        res_lbl = frm_m.group(1).strip() if frm_m else "HD"
        title = html.unescape(re.sub(r'\s+live wallpaper\s*$', '', title_raw, flags=re.I)).strip()
        if not title:
            ttl_m = pat_ttl.search(inner)
            title = html.unescape(ttl_m.group(1)).strip() if ttl_m else slug.strip("/")
        seen.add(slug)
        items.append({
            "id": wid,
            "title": title,
            "thumb": thumb,
            "size": 0,
            "res": "Free · " + res_lbl,
            "page_url": "https://motionbgs.com" + slug,
        })
        if len(items) >= 24:
            break
    return items

def cmd_free_search(query, page):
    q = (query or "").strip()
    if not q:
        url = "https://motionbgs.com/" if page <= 1 else f"https://motionbgs.com/{page}/"
    else:
        slug_q = re.sub(r'[^a-z0-9]+', '-', q.lower()).strip('-')
        url = "https://motionbgs.com/search?q=" + urllib.parse.quote(q) if page <= 1 else f"https://motionbgs.com/tag:{slug_q}/{page}/"
    req = urllib.request.Request(url, headers={"User-Agent": UA, "Accept-Language": "en-US,en;q=0.9"})
    try:
        with urllib.request.urlopen(req, timeout=16) as r:
            raw = r.read().decode("utf-8", "ignore")
    except Exception:
        if q and page > 1:
            print("[]"); return
        raise
    print(json.dumps(parse_motionbgs(raw), ensure_ascii=False))

def cmd_free_dl(page_url, out_path):
    req = urllib.request.Request(page_url, headers={"User-Agent": UA, "Accept-Language": "en-US,en;q=0.9"})
    raw = urllib.request.urlopen(req, timeout=16).read().decode("utf-8", "ignore")
    mp4_url = ""
    m_src = re.search(r'<source[^>]*src=([\x27\x22]?)(/media/[^\s>\x27\x22]+\.mp4)\1', raw, re.I)
    if m_src:
        mp4_url = "https://motionbgs.com" + m_src.group(2)
    if not mp4_url:
        m_abs = re.search(r'(https?://[^\s\x22\x27<>]+\.mp4)', raw, re.I)
        if m_abs: mp4_url = m_abs.group(1)
    if not mp4_url:
        m_dl = re.search(r'(/dl/hd/\d+)', raw, re.I)
        if m_dl: mp4_url = "https://motionbgs.com" + m_dl.group(1)
    if not mp4_url:
        print("ERR:no mp4 link found", flush=True); sys.exit(1)
    os.makedirs(os.path.dirname(out_path) or ".", exist_ok=True)
    tmp = out_path + ".part"
    dreq = urllib.request.Request(mp4_url, headers={"User-Agent": UA, "Referer": page_url})
    with urllib.request.urlopen(dreq, timeout=30) as r:
        total = int(r.headers.get("Content-Length", "0") or 0)
        done = 0; last_pct = -1
        with open(tmp, "wb") as f:
            while True:
                chunk = r.read(65536)
                if not chunk: break
                f.write(chunk); done += len(chunk)
                if total > 0:
                    pct = min(100, int(done * 100 / total))
                    if pct != last_pct and (pct % 2 == 0 or pct == 100):
                        print(f"PCT {pct}", flush=True); last_pct = pct
    os.replace(tmp, out_path)
    print("OK", flush=True)

if __name__ == "__main__":
    if len(sys.argv) < 2: print("[]"); sys.exit(0)
    c = sys.argv[1]
    def _i(v, d=0):
        try: return int(str(v).strip())
        except Exception: return d
    if c == "search":
        try:
            a = sys.argv
            # Auto-detect new signature (data_dir first) vs old signature (query first)
            if len(a) > 2 and (a[2].startswith("/") or os.path.isdir(a[2])):
                dd = a[2]
                q = a[3] if len(a) > 3 else ""
                pg = max(1, _i(a[4] if len(a) > 4 else 1, 1))
                srt = a[5] if len(a) > 5 else "trend"
                dys = a[6] if len(a) > 6 else "7"
                res = a[7] if len(a) > 7 else ""
                mb = _i(a[8] if len(a) > 8 else 0, 0)
                tgs = a[9] if len(a) > 9 else ""
                exc = a[10] if len(a) > 10 else ""
                knd = a[11] if len(a) > 11 else "Both"
            else:
                dd = "/mnt/mmc/MUOS/application/LiveWall/data"
                q = a[2] if len(a) > 2 else ""
                pg = max(1, _i(a[3] if len(a) > 3 else 1, 1))
                srt = a[4] if len(a) > 4 else "trend"
                dys = "7"
                res = a[5] if len(a) > 5 else ""
                mb = _i(a[6] if len(a) > 6 else 0, 0)
                tgs = a[7] if len(a) > 7 else ""
                exc = ""
                knd = "Both"
            cmd_search(dd, q, pg, srt, dys, res, mb, tgs, exc, knd)
        except Exception as e: sys.stderr.write(str(e) + "\n"); print("[]"); sys.exit(1)
    elif c == "subs":
        try: cmd_subs(sys.argv[2], int(sys.argv[3]) if len(sys.argv) > 3 else 1)
        except Exception as e: sys.stderr.write(str(e) + "\n"); print("[]"); sys.exit(1)
    elif c == "webqr":
        try: cmd_webqr(sys.argv[2])
        except Exception as e: print("WEB_ERR " + str(e), flush=True); sys.exit(1)
    elif c == "sync_cookie":
        ok, info = sync_cookie(sys.argv[2])
        print(("OK " if ok else "ERR ") + info, flush=True)
        sys.exit(0 if ok else 1)
    elif c == "free_search":
        try: cmd_free_search(sys.argv[2] if len(sys.argv) > 2 else "", int(sys.argv[3]) if len(sys.argv) > 3 else 1)
        except Exception as e: sys.stderr.write(str(e) + "\n"); print("[]"); sys.exit(1)
    elif c == "free_dl":
        try: cmd_free_dl(sys.argv[2], sys.argv[3])
        except Exception as e: print("ERR:" + str(e), flush=True); sys.exit(1)
    elif c == "batch":
        cmd_batch()
