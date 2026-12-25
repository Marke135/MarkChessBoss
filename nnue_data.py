# Берёт из базы оценок Lichess первые 20 миллионов позиций и пишет nnue_data.txt.gz.
# Запуск: pip install zstandard   затем   python nnue_data.py
# Весь файл Lichess не скачивается: скрипт останавливается, как только наберёт нужное.
import gzip, io, json, urllib.request
import zstandard

URL = "https://database.lichess.org/lichess_db_eval.jsonl.zst"
COUNT = 20_000_000

def convert(lines, out, count=COUNT):
    n = 0
    for line in lines:
        pos = json.loads(line)
        best = max(pos["evals"], key=lambda e: e["depth"])
        pv = best["pvs"][0]
        if "cp" not in pv:  # позиции с матом не нужны
            continue
        out.write(f'{pos["fen"]}\t{pv["cp"]}\t{pv["line"].split()[0]}\n')
        n += 1
        if n % 100_000 == 0:
            print(n, "позиций", flush=True)
        if n >= count:
            break
    return n

if __name__ == "__main__":
    request = urllib.request.Request(URL, headers={"User-Agent": "nnue-data/1.0"})
    with urllib.request.urlopen(request) as web, gzip.open("nnue_data.txt.gz", "wt") as out:
        text = io.TextIOWrapper(zstandard.ZstdDecompressor().stream_reader(web), encoding="utf-8")
        print("Готово:", convert(text, out), "позиций в nnue_data.txt.gz")
