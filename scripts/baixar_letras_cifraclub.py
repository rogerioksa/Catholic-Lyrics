#!/usr/bin/env python3
"""
Baixa letras do Cifra Club (categoria/artista) e salva como JSONs individuais.

Exemplo (Músicas Católicas, artist=64818):
  python scripts/baixar_letras_cifraclub.py \
    --artist 64818 \
    --out "dist/biblioteca/musicas"

Requisitos:
  pip install playwright
  python -m playwright install chromium

Observações:
- O site pode bloquear requests simples (Akamai). Este script usa Playwright.
- Limite padrão: 100 letras por dia (para evitar bloqueio). Use --daily-limit para ajustar.
- O progresso é salvo em download_state.json na pasta de saída; ao rodar novamente,
  ele continua de onde parou e respeita o limite diário.
- Use com moderação e respeite os termos do site.
"""
from __future__ import annotations

import argparse
import json
import re
import sys
import time
import unicodedata
from datetime import date
from pathlib import Path

# Garante saída UTF-8 no console do Windows (acentos)
try:
    sys.stdout.reconfigure(encoding="utf-8", errors="replace")
    sys.stderr.reconfigure(encoding="utf-8", errors="replace")
except Exception:
    pass

from playwright.sync_api import sync_playwright

BASE = "https://www.cifraclub.com.br"
EXPLORE = BASE + "/explorar/musicas/"


def slugify(text: str) -> str:
    norm = unicodedata.normalize("NFKD", text)
    norm = norm.encode("ascii", "ignore").decode("ascii")
    norm = norm.lower()
    norm = re.sub(r"[^a-z0-9]+", "-", norm).strip("-")
    return norm or "item"


def unique_path(dir_path: Path, title: str) -> Path:
    base = slugify(title)
    candidate = dir_path / f"{base}.json"
    n = 2
    while candidate.exists():
        candidate = dir_path / f"{base}-{n}.json"
        n += 1
    return candidate


def clean_text(text: str) -> str:
    # remove zero-width chars and normalize line endings
    text = text.replace("\u200b", "").replace("\ufeff", "")
    text = text.replace("\r\n", "\n").replace("\r", "\n")
    # trim trailing spaces per line
    lines = [ln.rstrip() for ln in text.split("\n")]
    # collapse 3+ blank lines to 2
    out: list[str] = []
    blank = 0
    for ln in lines:
        if ln.strip() == "":
            blank += 1
            if blank <= 2:
                out.append("")
        else:
            blank = 0
            out.append(ln)
    return "\n".join(out).strip()


def load_state(state_path: Path) -> dict:
    if state_path.exists():
        try:
            return json.loads(state_path.read_text(encoding="utf-8"))
        except Exception:
            return {}
    return {}


def save_state(state_path: Path, state: dict) -> None:
    state_path.write_text(json.dumps(state, ensure_ascii=False, indent=2), encoding="utf-8")


def collect_letra_links(page, artist: int, transcription: int = 11) -> list[str]:
    links: list[str] = []
    seen: set[str] = set()
    page_num = 1
    while True:
        url = f"{EXPLORE}?artist={artist}&order=alphabetical&transcription={transcription}&page={page_num}"
        page.goto(url, wait_until="domcontentloaded", timeout=60000)
        page.wait_for_timeout(1200)
        hrefs = page.eval_on_selector_all(
            "main a[href*='/letra/']",
            "els => els.map(a => a.getAttribute('href'))",
        )
        new = 0
        for href in hrefs:
            if not href:
                continue
            if href.startswith("/"):
                href = BASE + href
            href = href.split("?")[0]
            if "/letra/" not in href:
                continue
            if href not in seen:
                seen.add(href)
                links.append(href)
                new += 1
        print(f"[lista] pagina {page_num}: +{new} (total {len(links)})")
        if new == 0:
            break
        page_num += 1
        time.sleep(0.5)
    return links


def extract_lyrics(page, url: str) -> dict:
    page.goto(url, wait_until="domcontentloaded", timeout=60000)
    page.wait_for_timeout(800)
    data = page.evaluate(
        """() => {
            const h1 = document.querySelector('h1');
            const title = h1 ? h1.innerText.trim() : '';
            const selectors = ['.letra-container', '.lyric-original', '.g-fix', 'article .lyric', 'article'];
            let text = '';
            for (const sel of selectors) {
                const el = document.querySelector(sel);
                if (el) {
                    const t = el.innerText.trim();
                    if (t.length > text.length) text = t;
                }
            }
            return {title, text, url: location.href};
        }"""
    )
    title = (data.get("title") or "").strip()
    text = clean_text(data.get("text") or "")
    for marker in ["\nLetra adicionada por", "\nEnviada por", "\nRevisão por", "\nPlaylists relacionadas"]:
        pos = text.find(marker)
        if pos > 0:
            text = text[:pos].strip()
    return {"title": title, "content": text, "url": data.get("url") or url}


def main() -> int:
    ap = argparse.ArgumentParser()
    ap.add_argument("--artist", type=int, default=64818, help="ID do artista (default: 64818 Músicas Católicas)")
    ap.add_argument("--out", default="biblioteca/musicas", help="Pasta de saída dos JSONs")
    ap.add_argument("--daily-limit", type=int, default=100, help="Máximo de letras por dia (default: 100)")
    ap.add_argument("--delay", type=float, default=1.5, help="Delay entre músicas em segundos (default: 1.5)")
    ap.add_argument("--reset-today", action="store_true", help="Zera o contador do dia (mantém baixadas)")
    ap.add_argument("--headless", action="store_true", help="Roda sem abrir janela (pode ser bloqueado pelo site)")
    args = ap.parse_args()

    out_dir = Path(args.out)
    out_dir.mkdir(parents=True, exist_ok=True)
    state_path = out_dir / "download_state.json"
    state = load_state(state_path)

    today = date.today().isoformat()
    if state.get("date") != today or args.reset_today:
        state["date"] = today
        state["downloaded_today"] = 0
    state.setdefault("downloaded_urls", [])
    state.setdefault("downloaded_today", 0)

    downloaded_urls = set(state.get("downloaded_urls", []))
    remaining_today = max(0, args.daily_limit - int(state.get("downloaded_today", 0)))

    if remaining_today == 0:
        print(f"Limite diário atingido ({args.daily_limit}/dia). Rode novamente amanhã.")
        print(f"Já baixadas no total: {len(downloaded_urls)}")
        return 0

    print(f"Limite diário: {args.daily_limit} | já baixadas hoje: {state.get('downloaded_today', 0)} | restantes hoje: {remaining_today}")

    with sync_playwright() as p:
        browser = p.chromium.launch(headless=args.headless)
        context = browser.new_context(
            locale="pt-BR",
            user_agent="Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/131.0.0.0 Safari/537.36",
        )
        page = context.new_page()

        links = collect_letra_links(page, artist=args.artist)
        pending = [u for u in links if u not in downloaded_urls]
        to_download = pending[:remaining_today]
        print(f"Total encontradas: {len(links)} | já baixadas: {len(downloaded_urls)} | pendentes: {len(pending)} | baixando agora: {len(to_download)}")

        ok = 0
        errors = 0
        for i, url in enumerate(to_download, 1):
            try:
                data = extract_lyrics(page, url)
                title = data["title"] or url.rstrip("/").split("/")[-2]
                item = {
                    "id": 1,
                    "title": title,
                    "kind": "musica",
                    "content": data["content"],
                    "source": data["url"],
                    "tags": "",
                    "suggested_section": "",
                }
                dest = unique_path(out_dir, title)
                dest.write_text(json.dumps(item, ensure_ascii=False, indent=2), encoding="utf-8")

                downloaded_urls.add(url)
                state["downloaded_urls"] = sorted(downloaded_urls)
                state["downloaded_today"] = int(state.get("downloaded_today", 0)) + 1
                save_state(state_path, state)

                ok += 1
                print(f"[{i}/{len(to_download)}] OK  {title}")
            except Exception as e:
                errors += 1
                print(f"[{i}/{len(to_download)}] ERRO {url}: {e}")

            if i < len(to_download):
                time.sleep(args.delay)

        context.close()
        browser.close()

    print(f"Concluído hoje: {ok} ok, {errors} erro(s). Total acumulado: {len(downloaded_urls)}. Saída: {out_dir}")
    print(f"Estado salvo em: {state_path}")
    return 0 if errors == 0 else 1


if __name__ == "__main__":
    raise SystemExit(main())
