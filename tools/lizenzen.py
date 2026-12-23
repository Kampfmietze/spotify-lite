"""Schreibt THIRD_PARTY.md aus den Metadaten von Cargo. Aufruf: python tools/lizenzen.py"""
import json, subprocess, collections
m = json.loads(subprocess.run(["cargo", "metadata", "--format-version", "1", "--filter-platform", "x86_64-pc-windows-msvc"], capture_output=True, check=True).stdout)
deps = {n["id"]: [d["pkg"] for d in n["deps"] if any(k["kind"] != "dev" for k in d["dep_kinds"])] for n in m["resolve"]["nodes"]}
seen, todo = set(), [p["id"] for p in m["packages"] if p["name"] == "spotify-lite"]
while todo:
    i = todo.pop()
    if i not in seen:
        seen.add(i); todo += deps[i]
by = collections.defaultdict(list)
for p in m["packages"]:
    if p["id"] in seen and p["source"]:
        by[(p["license"] or "siehe Paket").replace("/", " OR ")].append(f'{p["name"]} {p["version"]}')
out = open("tools/lizenzen-kopf.md", encoding="utf-8").read() + "\n## Rust-Pakete\n"
for l in sorted(by, key=lambda l: -len(by[l])):
    out += f"\n**{l}:** " + ", ".join(sorted(by[l])) + "\n"
open("THIRD_PARTY.md", "w", encoding="utf-8", newline="\n").write(out)
print(sum(map(len, by.values())), "Pakete,", len(by), "Lizenzangaben")
