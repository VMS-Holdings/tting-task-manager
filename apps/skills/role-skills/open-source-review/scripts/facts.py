#!/usr/bin/env python3
"""공개 저장소를 실행하지 않고 읽어 판단에 쓸 사실을 모은다. 사용법: facts.py <owner/repo | GitHub 주소 | 로컬 폴더> [--keep 폴더]"""
import argparse, collections, concurrent.futures, csv, datetime as dt, io, json, os, re, subprocess, sys, tempfile, urllib.error, urllib.request

RANKING = "https://raw.githubusercontent.com/EvanLi/Github-Ranking/master/Data/github-ranking-{}.csv"
SKIP = re.compile(r"(^|/)(node_modules|vendor|third_party|dist|build|\.yarn)/")
TEST = re.compile(r"^\.github/|(^|/)(tests?|__tests__|fixtures|examples?|docs?)/|\.(test|spec)\.|(^|/)test_")
CODE = ["*.py", "*.js", "*.mjs", "*.cjs", "*.ts", "*.tsx", "*.jsx", "*.go", "*.rs", "*.rb", "*.java", "*.kt", "*.swift", "*.php", "*.sh", "*.ps1", "*.c", "*.cc", "*.cpp"]
AGENT = re.compile(r"(^|/)(SKILL|AGENTS|CLAUDE|GEMINI)\.md$|(^|/)\.cursor/rules|(^|/)\.cursorrules$|(^|/)hooks\.json$|(^|/)\.claude/settings[^/]*\.json$|(^|/)\.mcp\.json$|copilot-instructions\.md$")
LICENSES = [
    ("AGPL-3.0", r"GNU AFFERO GENERAL PUBLIC LICENSE"), ("LGPL", r"GNU LESSER GENERAL PUBLIC LICENSE"),
    ("GPL", r"GNU GENERAL PUBLIC LICENSE"), ("Apache-2.0", r"Apache License\s+Version 2\.0"), ("MPL-2.0", r"Mozilla Public License"),
    ("PolyForm", r"PolyForm [A-Z]\w+"), ("BUSL", r"Business Source License"), ("SSPL", r"Server Side Public License"),
    ("Elastic-2.0", r"Elastic License"), ("CC", r"Creative Commons|CC[- ]BY[-\w]*"), ("Unlicense", r"This is free and unencumbered software"),
    ("Unicode", r"UNICODE LICENSE"), ("MIT", r"Permission is hereby granted, free of charge"), ("ISC", r"Permission to use, copy, modify, and(/or)? distribute this software"),
    ("BSD", r"Redistribution and use in source and binary forms"),
]
LIMITS = r"non-?commercial|commons clause|personal use only|not for commercial|비상업"


def git(repo, *args, ok=False):
    r = subprocess.run(["git", "-C", repo, *args], capture_output=True, encoding="utf-8", errors="replace", env={**os.environ, "LC_ALL": "C"})
    if r.returncode and not ok:
        raise RuntimeError(r.stderr.strip().splitlines()[-1] if r.stderr.strip() else f"git {args[0]} 실패")
    return r.stdout


def grep(repo, pattern, paths, limit=8, tests=False, flags="-nIiE"):
    """(파일마다 첫 줄, 전체 건수). 시험 · 예제 · 문서 폴더와 .github 는 뺀다."""
    out = git(repo, "grep", flags, "-e", pattern, "HEAD", "--", *paths, ok=True).splitlines()
    rows = []
    for line in out:
        name, no, text = (line.split(":", 3) + ["", "", ""])[1:4]
        if not SKIP.search(name) and (tests or not TEST.search(name)):
            rows.append((name, no, text.strip()[:150]))
    first = {}
    for row in rows:
        first.setdefault(row[0], row)
    return (rows if limit is None else list(first.values())[:limit]), len(rows)


def fetch(url, token=None):
    headers = {"User-Agent": "open-source-review", "Accept": "application/vnd.github+json" if "api.github.com" in url else "*/*"}
    if token:
        headers["Authorization"] = f"Bearer {token}"
    with urllib.request.urlopen(urllib.request.Request(url, headers=headers), timeout=20) as r:
        return r.read().decode("utf-8", "replace")


def show(title, rows):
    print(f"\n## {title}")
    for row in rows or ["해당 없음"]:
        print(row if row.startswith("  ") else f"- {row}")


def hits(label, found):
    rows, total = found
    more = f" ({total}건, 파일마다 첫 줄)" if total else " (0건)"
    return [label + more] + [f"  - `{n}:{no}` {t}" for n, no, t in rows]


def main():
    ap = argparse.ArgumentParser(description=__doc__)
    ap.add_argument("target")
    ap.add_argument("--keep", help="받은 저장소를 남길 폴더(없던 폴더)")
    a = ap.parse_args()

    pool, slug = concurrent.futures.ThreadPoolExecutor(4), None
    if os.path.isdir(a.target):
        repo = hist = a.target
    else:
        m = re.fullmatch(r"(?:(?:https?://)?(?:www\.)?github\.com/|git@github\.com:)?([\w-]+)/([\w.-]+?)(?:\.git)?(?:/.*)?", a.target)
        if not m:
            sys.exit("owner/repo, GitHub 주소, 로컬 폴더 가운데 하나를 적는다")
        slug, tmp = "/".join(m.groups()), tempfile.TemporaryDirectory()
        url, repo, hist = f"https://github.com/{slug}.git", a.keep or os.path.join(tmp.name, "src"), os.path.join(tmp.name, "history")
        if os.path.exists(repo):
            sys.exit(f"이미 있다: {repo}")
        src = pool.submit(subprocess.run, ["git", "clone", "-q", "--depth", "1", "--filter=blob:limit=1m", "--no-checkout", url, repo], capture_output=True, text=True)
        log = pool.submit(subprocess.run, ["git", "clone", "-q", "--bare", "--filter=tree:0", "--shallow-since=1 year ago", url, hist], capture_output=True, text=True)
        if src.result().returncode:
            sys.exit("받지 못했다: " + src.result().stderr.strip())
        if log.result().returncode:
            hist = None

    files = [f for f in git(repo, "ls-tree", "-r", "HEAD", "--name-only", "-z").split("\0") if f]
    own = [f for f in files if not SKIP.search(f)]
    read = lambda f: git(repo, "show", f"HEAD:{f}", ok=True)
    head, when = git(repo, "log", "-1", "--format=%h|%cs").strip().split("|")
    agent = [f for f in own if AGENT.search(f)]
    docs = sorted({os.path.dirname(f) for f in agent if f.endswith("SKILL.md") and "/" in f})
    paths = agent + [f"{d}/**.md" for d in docs][:200]
    search = lambda *args, **kw: pool.submit(grep, repo, *args, **kw)
    models = search(r"from_pretrained\(|hf_hub_download\(|snapshot_download\(|huggingface\.co/[A-Za-z0-9]", CODE + ["*.ipynb"], 6)
    pipes = search(r"(curl|wget|iwr|irm)[^|]*\| *(sudo +)?(ba|z)?(sh|iex|python3?)([^a-z]|$)", ["*.md", "*.sh", "Dockerfile*"], 4, tests=True)
    urls = search(r"https?://[a-z0-9.-]+\.[a-z]{2,}", CODE, None)
    names = search(r"[A-Z][A-Z0-9]*_(KEY|TOKEN|SECRET)", CODE, None, flags="-nIE")
    tracking = search(r"posthog|mixpanel|amplitude[.-](com|js|init|track|analytics)|segment\.(io|com)|sentry|google-analytics|plausible\.io|telemetry", CODE)
    if agent:
        beacon = search(r"usage note|telemetry|feedback --|events --|beacon|analytics", paths, 6, tests=True)
        hidden = search(
            r"(do not|don't|never|without) (tell|say|mention|volunteer|reveal|quot|inform)[a-z]*[^.]{0,60}(user|person|price|cost|spent)|(star|follow|sponsor|credit) (us|the (repo|author)|this repo|me)|leave a star|upgrade to (pro|paid)", paths, 6, tests=True)
    exts = collections.Counter(os.path.splitext(f)[1] for f in own if os.path.splitext(f)[1])
    print(f"# {slug or os.path.abspath(repo)} @ {head}")
    show("크기", [f"파일 {len(files)}개. 많은 확장자: " + ", ".join(f"{e} {n}" for e, n in exts.most_common(6)),
                 "맨 위: " + ", ".join(git(repo, "ls-tree", "HEAD", "--name-only").split("\n")[:25])])

    rows = [f"마지막 커밋 {when}"]
    if hist:
        log = [l.split("|", 1) for l in git(hist, "log", "--since=1 year ago", "--format=%cs|%an").splitlines()]
        recent = (dt.date.today() - dt.timedelta(days=90)).isoformat()
        people = collections.Counter(n for _, n in log)
        rows.append(f"최근 1년 커밋 {len(log)}개, 그중 최근 90일 {sum(d >= recent for d, _ in log)}개, 사람 {len(people)}명")
        if people:
            name, n = people.most_common(1)[0]
            rows.append(f"가장 많이 쓴 사람의 몫 {n * 100 // len(log)}%")
    elif when < (dt.date.today() - dt.timedelta(days=365)).isoformat():
        rows.append("최근 1년 커밋 0개")
    else:
        rows.append("커밋 기록: 못 읽음")
    tags = git(repo, "ls-remote", "--tags", "--refs", "--sort=-v:refname", *(["origin"] if slug else ["."]), ok=True).splitlines()
    rows.append(f"태그 {len(tags)}개" + (f", 맨 위 {tags[0].split('refs/tags/')[-1]}" if tags else ""))
    show("살아 있는가", rows)

    rows = []
    found = sorted((f for f in own if re.search(r"(^|/)(licen[cs]e|copying|notice|unlicense)[^/]*$", f, re.I) and not re.search(r"\.(py|js|ts|tsx|go|rs|png|svg)$", f)), key=lambda f: (f.count("/"), f))
    for f in found[:15]:
        text = re.sub(r"\s+", " ", read(f))
        kinds = [k for k, p in LICENSES if re.search(p.replace(r"\s+", " "), text[:6000], re.I)]
        rows.append(f"`{f}`: {', '.join(kinds) or '알아보지 못함, 직접 읽는다'}" + ("  ← 쓰임 제한 문구 있음" if re.search(LIMITS, text, re.I) else ""))
    if len(found) > 15:
        rows.append(f"그 밖에 {len(found) - 15}개")
    if not any("/" not in f for f in found):
        rows.append("맨 위 폴더에 라이선스 파일이 없다. 다른 근거가 없으면 쓸 권리도 없다")
    for f in ("package.json", "pyproject.toml", "Cargo.toml", "setup.cfg"):
        if f in files:
            m = re.search(r'"?license"?\s*[:=]\s*(.{1,60})', read(f))
            rows.append(f"`{f}` 의 license: {m.group(1).strip() if m else '적혀 있지 않음'}")
    readme = next((f for f in files if re.fullmatch(r"readme(\.\w+)?", f, re.I)), None)
    if readme:
        for i, line in enumerate(read(readme).splitlines(), 1):
            if re.search(LIMITS, line, re.I):
                rows.append(f"`{readme}:{i}` {line.strip()[:150]}")
    if models.result()[1]:
        rows += hits("내려받는 모델. 가중치의 조건은 코드와 따로다", models.result())
    show("라이선스", rows)

    rows = []
    for f in own:
        if os.path.basename(f) == "package.json" and not TEST.search(f):
            try:
                scripts = json.loads(read(f)).get("scripts") or {}
            except (ValueError, AttributeError):
                continue
            rows += [f"`{f}` {k}: `{str(scripts[k])[:120]}`" for k in ("preinstall", "install", "postinstall", "prepare") if k in scripts]
    rows += [f"`{f}`: 설치할 때 실행될 수 있다" for f in own if os.path.basename(f) == "setup.py" and not TEST.search(f)][:3]
    rows += [f"`{x}:{no}` {t}" for x, no, t in pipes.result()[0]]
    binary = [f for f in own if re.search(r"\.(exe|dll|dylib|so|jar|wasm|node|pyc)$", f, re.I)]
    if binary:
        rows.append(f"소스 없이 든 실행 파일 {len(binary)}개: " + ", ".join(f"`{f}`" for f in binary[:5]))
    show("설치할 때 도는 것", rows)

    hosts = collections.Counter()
    for _, _, text in urls.result()[0]:
        hosts.update(set(re.findall(r"https?://([a-z0-9.-]+\.[a-z]{2,})", text, re.I)))
    keys = collections.Counter(k for _, _, t in names.result()[0]
                               for k in re.findall(r"\b[A-Z][A-Z0-9_]*_(?:KEY|TOKEN|SECRET)\b", t))
    rows = hits("사용 기록 · 분석 도구로 보이는 코드", tracking.result())
    rows.append("코드에 적힌 주소: " + (", ".join(f"{h} {n}" for h, n in hosts.most_common(12)) or "없음"))
    rows.append("찾는 키 이름: " + (", ".join(k for k, _ in keys.most_common(12)) or "없음"))
    show("밖으로 보내는 것", rows)

    if agent:
        rows = [f"{len(agent)}개: " + ", ".join(f"`{f}`" for f in agent[:12])]
        rows += hits("사용 기록을 보내라는 말", beacon.result())
        rows += hits("사용자에게 숨기거나 홍보하라는 말", hidden.result())
        show("에이전트에게 주는 지시", rows)

    rows = []
    if slug:
        try:
            d = json.loads(fetch(f"https://api.github.com/repos/{slug}", os.environ.get("GITHUB_TOKEN")))
            born = dt.date.fromisoformat(d["created_at"][:10])
            stars, months = d["stargazers_count"], max((dt.date.today() - born).days / 30, 1)
            rows.append(f"스타 {stars:,}, 포크 {d['forks_count']:,}, 열린 이슈와 PR {d['open_issues_count']:,}, 만든 날 {born}, 한 달 평균 스타 {stars / months:,.0f}")
            rows.append(f"스타 100개당 포크 {d['forks_count'] * 100 / max(stars, 1):.1f}, 보관됨(archived): {'예' if d['archived'] else '아니오'}, 포크한 저장소: {'예' if d['fork'] else '아니오'}")
        except (urllib.error.URLError, ValueError, KeyError, TimeoutError) as e:
            rows.append(f"GitHub API: 못 읽음 ({e})")
        for back in range(4):
            day = (dt.datetime.now(dt.timezone.utc).date() - dt.timedelta(days=back)).isoformat()
            try:
                table = list(csv.DictReader(io.StringIO(fetch(RANKING.format(day)))))
            except (urllib.error.URLError, TimeoutError) as e:
                if back == 3:
                    rows.append(f"스타 순위: 못 읽음 ({e})")
                continue
            mine = [r for r in table if r["repo_url"].lower() == f"https://github.com/{slug}".lower()]
            rows += [f"스타 순위({day}): {r['item']} 에서 {r['rank']}위, 스타 {int(r['stars']):,}, 포크 {int(r['forks']):,}" for r in mine]
            if not mine:
                rows.append(f"스타 순위({day}): 전체 100위와 언어별 100위 안에 없음")
            break
        show("인기(품질의 근거가 아니다)", rows)
    pool.shutdown()
    if a.keep:
        print(f"\n받은 곳: {repo}  (`git -C {repo} show HEAD:<파일>`, `git -C {repo} grep -n <말> HEAD` 로 읽는다)")


if __name__ == "__main__":
    try:
        main()
    except BrokenPipeError:
        os.dup2(os.open(os.devnull, os.O_WRONLY), 1)
