#!/usr/bin/env python3
"""Decision #199, stage 3: the pages `run.py` read with two commands, read again with the one,
`ethos-parser markdown --source PDF --ocr-undecoded`, and scored by `score.py` beside the two.

    python3 docs/measurements/rendered-ocr/one_command.py RUN OUT
    python3 docs/measurements/rendered-ocr/score.py OUT/one
    python3 docs/measurements/rendered-ocr/score.py OUT/two

RUN is a directory `run.py` wrote. Its pages have good fonts, and `--ocr-undecoded` reads only a
page whose fonts left text undecoded. So `ETHOS_PARSER_FORCED` is a build with
[`every-page.patch`](every-page.patch) applied, which reads every page so under
`ETHOS_MEASURE_RENDER_EVERY_PAGE`; nothing else in it differs. The truth is the text layer again,
`markdown --unstyled --source PDF` from `ETHOS_PARSER` (the same commit, unpatched). OUT/two holds
`run.py`'s recognized Markdown against that same truth, so both are scored alike.

Environment: `ETHOS_PARSER` (default `target/release/ethos-parser`), `ETHOS_PARSER_FORCED`
(required), `ETHOS_PARSER_ASSIST` and `ETHOS_PARSER_OCR` (required, as the one command finds
them), `ETHOS_BENCH_DATA` and `FINANCIAL_EN` as for `run.py`. Three pages at a time, the
recognizer on four threads, as `run.py` reads them."""
import os, sys, json, time, shutil, subprocess, concurrent.futures as cf

RUN, OUT = sys.argv[1], sys.argv[2]
E = os.environ.get('ETHOS_PARSER', 'target/release/ethos-parser')
F = os.environ['ETHOS_PARSER_FORCED']
X = os.environ.get('ETHOS_BENCH_DATA', os.path.expanduser('~/ethos-external-benchmarks'))
FIN = os.environ.get('FINANCIAL_EN', 'target/measure-sets/financial-en')
ENV = dict(os.environ, RTEN_NUM_THREADS='4', RAYON_NUM_THREADS='4')
for k in ('ETHOS_PARSER_ASSIST', 'ETHOS_PARSER_OCR'):
    if k not in ENV:
        sys.exit(f'set {k}')
FORCED = dict(ENV, ETHOS_MEASURE_RENDER_EVERY_PAGE='1')
DIRS = {'ft': X + '/ParseBench-2/data-f0757ac/financial_tables',
        'dt': X + '/ParseBench-2/data-f0757ac/dense_tables',
        't1': X + '/ParseBench/data/docs/table', 'odl': X + '/opendataloader-bench/pdfs', 'fin': FIN}
for side in ('one', 'two'):
    os.makedirs(f'{OUT}/{side}/f', exist_ok=True)


def source(r):
    """The single-page PDF `run.py` read: its cut where it made one, else the file itself."""
    cut = f"{RUN}/f/{r['key']}.pdf"
    return cut if os.path.exists(cut) else f"{DIRS[r['set']]}/{r['pdf']}"


def one(r):
    pdf, key = source(r), r['key']
    q = subprocess.run([E, 'markdown', '--unstyled', '--source', pdf], capture_output=True, env=ENV)
    if q.returncode:
        return r, None, f'truth rc {q.returncode}'
    truth = json.loads(q.stdout)['markdown']
    t = time.time()
    q = subprocess.run([F, 'markdown', '--unstyled', '--source', pdf, '--ocr-undecoded'],
                       capture_output=True, env=FORCED)
    took = time.time() - t
    said = q.stderr.decode('utf-8', 'replace')
    if q.returncode or 'broken-font-page-recognized' not in said:
        return r, None, 'not read: ' + said.strip()[-200:]
    read = json.loads(q.stdout)['markdown']
    for side, ocr, row in (('one', read, dict(r, ocr_s=round(took, 2), render_s=0.0)), ('two', None, r)):
        d = f'{OUT}/{side}/f/{key}'
        open(d + '.truth.md', 'w', encoding='utf-8').write(truth)
        if ocr is None:
            shutil.copy(f'{RUN}/f/{key}.ocr.md', d + '.ocr.md')
        else:
            open(d + '.ocr.md', 'w', encoding='utf-8').write(ocr)
        for ext in ('gold', 'pdfium'):
            if os.path.exists(f'{RUN}/f/{key}.{ext}.md'):
                shutil.copy(f'{RUN}/f/{key}.{ext}.md', f'{d}.{ext}.md')
    return r, took, ''


rows = [json.loads(line) for line in open(RUN + '/pages.jsonl')]
rows = [r for r in rows if 'skip' not in r]
with cf.ThreadPoolExecutor(3) as ex:
    done = list(ex.map(one, rows))
with open(f'{OUT}/one/pages.jsonl', 'w') as a, open(f'{OUT}/two/pages.jsonl', 'w') as b:
    for r, took, why in done:
        if why:
            a.write(json.dumps({'set': r['set'], 'key': r['key'], 'skip': why}) + '\n')
            b.write(json.dumps({'set': r['set'], 'key': r['key'], 'skip': why}) + '\n')
            continue
        a.write(json.dumps(dict(r, ocr_s=round(took, 2), render_s=0.0)) + '\n')
        b.write(json.dumps(r) + '\n')
print('pages', len(rows), 'read', sum(1 for _, _, w in done if not w))
