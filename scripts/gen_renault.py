#!/usr/bin/env python3
"""Turns CanZE's per-car definitions (GPL-3.0-or-later, The CanZE Team) into
OpenDiag's Renault whole-car definitions: every control unit, its fault code
descriptions, and every read-only data value (requests 21xx / 22xx only).

Usage: python3 scripts/gen_renault.py /path/to/CanZE/app/src/main/assets
Writes crates/opendiag-knowledge/data/renault/zoe-ph1.json.gz and zoe-ph2.json.gz
(gzip without a time stamp, so the same input gives the same bytes).
"""
import gzip, json, os, re, sys

COMMIT = "e9554a6081187b034ff79d032e2eaeb94c1206b1"
CARS = [
    ("zoe-ph1", "ZOE", "Renault Zoe (phase 1, 2012-2019)", "7E4", "7EC", "222006"),
    ("zoe-ph2", "ZOE_Ph2", "Renault Zoe (phase 2, 2019 on)", "18DADAF1", "18DAF1DA", "222006"),
]
IDENT = re.compile(r"^(2180|2181|2184|21F[0-9A-F]|22F1[89A-F][0-9A-F])$")
IDENT_NAME = re.compile(r"serial|identification number|\bvin\b|v\.i\.n|date of programming|traceability", re.I)
OUT = os.path.join(os.path.dirname(__file__), "..", "crates", "opendiag-knowledge", "data", "renault")


def rows(path):
    if not os.path.exists(path):
        return []
    out = []
    with open(path, encoding="utf-8", errors="replace") as f:
        for line in f:
            line = line.rstrip("\n\r")
            if not line.strip() or line.lstrip().startswith("#"):
                continue
            out.append(line.split(","))
    return out


def hexmap(path):
    m = {}
    for r in rows(path):
        if len(r) >= 2 and r[0].strip():
            m[r[0].strip().upper()] = ",".join(r[1:]).strip()
    return m


def kind_of(opt):
    try:
        o = int(opt, 16)
    except ValueError:
        return "num"
    t = o & 0x700
    return {0x100: "signed", 0x200: "text", 0x400: "hex"}.get(t, "num")


def parse_list(s):
    out = []
    for part in s.split(";"):
        if ":" in part:
            k, v = part.split(":", 1)
            try:
                out.append([int(k.strip()), v.strip()])
            except ValueError:
                pass
    return out


def fields_of(path):
    raw = []
    for r in rows(path):
        if len(r) < 12:
            continue
        req = r[8].strip().upper()
        if not re.fullmatch(r"(21[0-9A-F]{2}|22[0-9A-F]{4})", req):
            continue
        name = r[11].strip()
        if not name or name.startswith("DIDs supported"):
            continue
        try:
            start, end = int(r[2]), int(r[3])
            res = float(r[4])
            off = int(r[5])
            dec = int(r[6])
        except ValueError:
            continue
        if end < start or start < 8:
            continue
        kind = kind_of(r[10].strip())
        f = {"n": name, "r": req, "s": start, "e": end}
        if kind in ("text", "hex"):
            f["k"] = kind
        else:
            if kind == "signed":
                f["k"] = "signed"
            if res != 1:
                f["m"] = res
            if off:
                f["o"] = off
            if dec:
                f["d"] = dec
            if r[7].strip():
                f["u"] = r[7].strip()
            lst = parse_list(",".join(r[12:])) if len(r) > 12 else []
            if lst:
                f["l"] = lst
        if IDENT.match(req) or IDENT_NAME.search(name):
            f["i"] = 1
        raw.append(f)
    # One text field per request and name: CanZE splits some texts per byte
    # ("Battery Identification Number (BIN).25" ... ".01").
    merged, seen = [], {}
    for f in raw:
        if f.get("k") in ("text", "hex"):
            base = re.sub(r"\.\d+$", "", f["n"])
            key = (f["r"], base, f["k"])
            if key in seen:
                g = seen[key]
                if f["s"] == g["e"] + 1:
                    g["e"] = f["e"]
                    continue
                if f["e"] == g["s"] - 1:
                    g["s"] = f["s"]
                    continue
            g = dict(f, n=base)
            seen[key] = g
            merged.append(g)
        else:
            merged.append(f)
    # Drop exact duplicates (same request, bits and name).
    out, keys = [], set()
    for f in merged:
        k = (f["r"], f["s"], f["e"], f["n"])
        if k not in keys:
            keys.add(k)
            out.append(f)
    return out


def main(assets):
    os.makedirs(OUT, exist_ok=True)
    for cid, folder, name, ptx, prx, preq in CARS:
        d = os.path.join(assets, folder)
        common_tests = hexmap(os.path.join(d, "_Tests.csv"))
        ecus = []
        for r in rows(os.path.join(d, "_Ecus.csv")):
            if len(r) < 9:
                continue
            ename, frm, to, mn = r[0].strip(), r[3].strip(), r[4].strip(), r[5].strip()
            if to in ("0", "") or frm in ("800", "801") or mn in ("VFC", "FFC"):
                continue
            dtc_resp = r[7].strip().split(";")[0].upper()
            sess = r[8].strip().upper()
            fields = fields_of(os.path.join(d, f"{mn}_Fields.csv"))
            reqs = {f["r"] for f in fields}
            ecu = {
                "id": mn,
                "name": ename,
                "tx": to.upper(),
                "rx": frm.upper(),
                "session": ("10" + sess[2:]) if sess in ("50C0", "5003") else None,
                "default_session": "1081" if os.path.exists(os.path.join(d, f"{mn}_Fields.csv")) and ",1081," in open(os.path.join(d, f"{mn}_Fields.csv"), errors="replace").read() else "1001",
                "dtc_request": ("19" + dtc_resp[2:]) if re.fullmatch(r"5902[0-9A-F]{2}", dtc_resp) else None,
                "dtcs": hexmap(os.path.join(d, f"{mn}_Dtcs.csv")),
                "tests": {**common_tests, **hexmap(os.path.join(d, f"{mn}_Tests.csv"))},
                "fields": fields,
            }
            ecus.append(ecu)
            print(f"{cid} {mn}: {len(fields)} values, {len(reqs)} requests, {len(ecu['dtcs'])} fault codes")
        doc = {
            "schema": 1,
            "id": cid,
            "name": name,
            "status": "not_hardware_verified",
            "probe": {"tx": ptx, "rx": prx, "request": preq},
            "provenance": {
                "kind": "community_research",
                "source": f"CanZE (The CanZE Team): app/src/main/assets/{folder}/ _Ecus.csv, <unit>_Fields.csv, <unit>_Dtcs.csv, <unit>_Tests.csv, converted by scripts/gen_renault.py (read requests 21xx/22xx only)",
                "license": "GPL-3.0-or-later",
                "url": f"https://github.com/fesch/CanZE/tree/{COMMIT}/app/src/main/assets/{folder}",
            },
            "ecus": ecus,
        }
        data = (json.dumps(doc, ensure_ascii=False, separators=(",", ":")) + "\n").encode("utf-8")
        with open(os.path.join(OUT, f"{cid}.json.gz"), "wb") as raw:
            with gzip.GzipFile(filename="", mode="wb", fileobj=raw, mtime=0, compresslevel=9) as f:
                f.write(data)


if __name__ == "__main__":
    main(sys.argv[1])
