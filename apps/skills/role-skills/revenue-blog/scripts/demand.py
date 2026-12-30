#!/usr/bin/env python3
"""나라마다 사람들이 실제로 찾는 말을 모은다. 로그인과 키가 필요 없다.

    python3 demand.py KR=크리스마스 JP=クリスマス US=christmas   # 자동완성
    python3 demand.py KR=캠핑의자 --deep                          # 나온 말마다 한 번 더
    python3 demand.py JP=キャンプ --youtube                       # 유튜브 자동완성
    python3 demand.py --rising KR JP US                          # 지금 뜨는 검색어

낱말은 번역하지 말고 그 나라 사람이 쓰는 말로 적는다. 나온 말은 찾는 사람이 있다는 뜻일 뿐,
몇 명인지는 알려 주지 않는다. 추이와 크기는 Google Trends 나 그 나라 도구에서 본다.
네이버는 여기서 보지 않는다. 데이터랩과 크리에이터 어드바이저를 사용자의 화면에서 연다.
"""
import argparse
import json
import re
import sys
import time
import urllib.parse
import urllib.request
import xml.etree.ElementTree as ET
from datetime import datetime

LANG = {
    "KR": "ko", "JP": "ja", "TW": "zh-TW", "HK": "zh-HK", "US": "en", "GB": "en", "CA": "en", "AU": "en", "IN": "en",
    "SG": "en", "DE": "de", "AT": "de", "FR": "fr", "ES": "es", "MX": "es", "AR": "es", "BR": "pt-BR", "PT": "pt-PT",
    "IT": "it", "NL": "nl", "PL": "pl", "TR": "tr", "ID": "id", "VN": "vi", "TH": "th",
}
SUGGEST = "https://suggestqueries.google.com/complete/search?"
RISING = "https://trends.google.com/trending/rss?"
NS = {"ht": "https://trends.google.com/trending/rss"}


def get(url):
    request = urllib.request.Request(url, headers={"User-Agent": "Mozilla/5.0"})
    with urllib.request.urlopen(request, timeout=20) as reply:
        return reply.read()


def suggest(geo, word, youtube=False):
    query = {"client": "firefox", "hl": LANG[geo], "gl": geo.lower(), "oe": "utf-8", "q": word + " "}
    if youtube:
        query["ds"] = "yt"
    found = json.loads(get(SUGGEST + urllib.parse.urlencode(query)).decode("utf-8"))[1]
    return [text for text in found if text.strip() != word]


def parse_rising(xml):
    rows = []
    for item in ET.fromstring(xml).iter("item"):
        news = item.find("ht:news_item/ht:news_item_title", NS)
        rows.append((item.findtext("title"), item.findtext("ht:approx_traffic", "", NS),
                     news.text if news is not None else ""))
    return rows


def pair(text):
    geo, _, word = text.partition("=")
    return country(geo), word.strip() or sys.exit(f"낱말이 없음: {text} (예: KR=캠핑의자)")


def country(text):
    geo = text.strip().upper()
    return geo if geo in LANG else sys.exit(f"모르는 나라: {text}\n쓸 수 있는 나라: {' '.join(LANG)}")


def main():
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument("words", nargs="*", metavar="나라=낱말")
    parser.add_argument("--deep", action="store_true", help="나온 말마다 한 번 더 묻는다")
    parser.add_argument("--youtube", action="store_true", help="구글 대신 유튜브 자동완성")
    parser.add_argument("--rising", nargs="+", metavar="나라", default=[], help="지금 뜨는 검색어")
    args = parser.parse_args()
    if not args.words and not args.rising:
        parser.error("나라=낱말 이나 --rising 이 있어야 한다")
    words, rising = [pair(text) for text in args.words], [country(text) for text in args.rising]

    print(f"본 때: {datetime.now():%Y-%m-%d %H:%M}")
    broken = 0
    for geo, word in words:
        print(f"\n## {geo} · {word} · {'유튜브' if args.youtube else '구글'} 자동완성")
        try:
            found = suggest(geo, word, args.youtube)
            print("\n".join(f"- {text}" for text in found) or "(없음. 이 나라에서 쓰는 다른 말로 다시 본다)")
            for text in found if args.deep else []:
                time.sleep(0.3)
                more = [each for each in suggest(geo, text, args.youtube) if each not in found]
                if more:
                    print(f"- {text} → {', '.join(more)}")
        except (OSError, ValueError) as error:
            broken += 1
            print(f"못 받음: {error}")
    for geo in rising:
        print(f"\n## {geo} · 지금 뜨는 검색어 (Google Trends)\n\n| 검색어 | 대략 검색량 | 관련 기사 |\n|---|---|---|")
        try:
            for row in parse_rising(get(RISING + urllib.parse.urlencode({"geo": geo}))):
                print("| " + " | ".join(re.sub(r"\s+", " ", cell or "").replace("|", "/") for cell in row) + " |")
        except (OSError, ET.ParseError) as error:
            broken += 1
            print(f"못 받음: {error}")
    return 1 if broken else 0


if __name__ == "__main__":
    sys.exit(main())
