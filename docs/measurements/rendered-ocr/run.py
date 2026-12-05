#!/usr/bin/env python3
"""Decision #198: how accurately a page is read from its pixels by the two shipped commands
`ethos-parser-assist render PDF PAGE page.png` and `ethos-parser markdown --source page.png --ocr`.

    python3 docs/measurements/rendered-ocr/run.py OUT

Pages whose text is KNOWN: born-digital pages whose own text layer the record does not doubt (no
code below in its limitations). That text layer, `markdown --unstyled --source PDF`, is the truth;
`score.py OUT` compares the recognized Markdown with it, and on opendataloader-bench with the human
ground truth too. A broken-font page has no truth to score against, so this measures the lane on
the pages that have one.

Sets, page 1 of each file, files in a fixed shuffle (seed 7), the first N that pass:
  ft   ParseBench-2 financial_tables   60    dt  ParseBench-2 dense_tables  40
  t1   ParseBench table                40    odl opendataloader-bench       60 (with ground truth)
  fin  every page of the seven made-up financial PDFs (`../financial-en/make_financial.py`)

Environment: `ETHOS_PARSER` (default `target/release/ethos-parser`), `ETHOS_PARSER_ASSIST`
(default `assist/target/release/ethos-parser-assist`), `ETHOS_PARSER_OCR` (the recognizer; required),
`ETHOS_BENCH_DATA` (default `~/ethos-external-benchmarks`, holding `ParseBench-2/data-f0757ac`,
`ParseBench/data/docs` and `opendataloader-bench`), `FINANCIAL_EN` (default
`target/measure-sets/financial-en`). `qpdf` on PATH cuts page N of a longer file. Optional:
`PDFIUM_PYTHON`, a Python with `pypdfium2`, adds pdfium's text of each page as a check on the truth.
Stdlib only; the recognizer runs with four threads, three pages at a time (its output does not
depend on the thread count, `docs/35-OCR-SCOPE.md` §3)."""
import os, sys, json, subprocess, random, time, glob, concurrent.futures as cf

OUT = sys.argv[1]
os.makedirs(OUT + '/f', exist_ok=True)
E = os.environ.get('ETHOS_PARSER', 'target/release/ethos-parser')
A = os.environ.get('ETHOS_PARSER_ASSIST', 'assist/target/release/ethos-parser-assist')
X = os.environ.get('ETHOS_BENCH_DATA', os.path.expanduser('~/ethos-external-benchmarks'))
FIN = os.environ.get('FINANCIAL_EN', 'target/measure-sets/financial-en')
PV = os.environ.get('PDFIUM_PYTHON')
ENV = dict(os.environ, RTEN_NUM_THREADS='4', RAYON_NUM_THREADS='4')
if 'ETHOS_PARSER_OCR' not in ENV:
    sys.exit('set ETHOS_PARSER_OCR to the recognizer binary')
# A code that doubts the text layer, or says some drawn text is not in it.
SUSPECT = {'broken-font-encoding', 'replacement-character-in-text', 'unmapped-codes-read-from-font',
           'symbolic-font-builtin-encoding-assumed', 'control-character-in-text',
           'private-use-character-in-text', 'string-ends-mid-code', 'scanned-page-not-recognized',
           'xobject-name-unresolved', 'form-xobjects-not-descended', 'page-not-read',
           'invisible-render-mode-text', 'off-page-text', 'tiny-text', 'hidden-layer-text',
           'fill-matches-background-text', 'optional-content-membership-not-evaluated'}
PDFIUM = 'import sys,pypdfium2 as P\nd=P.PdfDocument(sys.argv[1])\n' \
         'print("\\n".join(d[i].get_textpage().get_text_range() for i in range(len(d))))'


def sh(cmd):
    return subprocess.run(cmd, capture_output=True, env=ENV)


def pages_of(pdf):
    return int(sh(['qpdf', '--show-npages', pdf]).stdout or 0)


def one_page(pdf, page, key):
    """A single-page PDF of `page`: the file itself when it has one page, else a qpdf cut."""
    if pages_of(pdf) == 1:
        return pdf
    out = f'{OUT}/f/{key}.pdf'
    sh(['qpdf', pdf, '--pages', '.', str(page), '--', out])
    return out


def truth(pdf):
    q = sh([E, 'extract', pdf])
    if q.returncode:
        return None, f'rc {q.returncode}'
    lim = json.loads(q.stdout)['representation']['assurance']['limitations']
    bad = sorted({l['code'] for l in lim} & SUSPECT)
    if bad:
        return None, ','.join(bad)
    q = sh([E, 'markdown', '--unstyled', '--source', pdf])
    if q.returncode:
        return None, f'markdown rc {q.returncode}'
    return json.loads(q.stdout)['markdown'], ''


def run(item):
    s, key, pdf, page, gold = item
    sp = one_page(pdf, page, key)
    md, why = truth(sp)
    if md is None:
        return {'set': s, 'key': key, 'skip': why}
    png = f'{OUT}/f/{key}.png'
    t = time.time(); q = sh([A, 'render', sp, '1', png]); tr = time.time() - t
    if q.returncode:
        return {'set': s, 'key': key, 'skip': 'render: ' + q.stderr.decode()[-200:]}
    dpi, w, h = q.stdout.decode().split()
    t = time.time(); q = sh([E, 'markdown', '--unstyled', '--source', png, '--ocr']); to = time.time() - t
    if q.returncode:
        return {'set': s, 'key': key, 'skip': 'ocr: ' + q.stderr.decode()[-200:]}
    texts = {'truth': md, 'ocr': json.loads(q.stdout)['markdown']}
    if PV:
        texts['pdfium'] = subprocess.run([PV, '-c', PDFIUM, sp], capture_output=True).stdout.decode('utf-8', 'replace')
    if gold:
        texts['gold'] = open(gold, encoding='utf-8').read()
    for ext, txt in texts.items():
        open(f'{OUT}/f/{key}.{ext}.md', 'w', encoding='utf-8').write(txt)
    return {'set': s, 'key': key, 'pdf': os.path.basename(pdf), 'page': page, 'dpi': int(dpi),
            'px': [int(w), int(h)], 'render_s': round(tr, 2), 'ocr_s': round(to, 2)}


def shuffled(s, pattern, gold=lambda p: None):
    files = sorted(glob.glob(pattern))
    if not files:  # before any page is read, rather than after the sets before it
        sys.exit(f'{s}: no PDF matches {pattern}')
    random.Random(7).shuffle(files)
    return [(s, f'{s}-{i:03d}', p, 1, gold(p)) for i, p in enumerate(files)]


ODL = X + '/opendataloader-bench'
SETS = [
    (shuffled('ft', X + '/ParseBench-2/data-f0757ac/financial_tables/*.pdf'), 60),
    (shuffled('dt', X + '/ParseBench-2/data-f0757ac/dense_tables/*.pdf'), 40),
    (shuffled('t1', X + '/ParseBench/data/docs/table/*.pdf'), 40),
    (shuffled('odl', ODL + '/pdfs/*.pdf',
              lambda p: f'{ODL}/ground-truth/markdown/{os.path.basename(p)[:-4]}.md'), 60),
]
fin = [('fin', f'fin-{os.path.basename(p)[:-4]}-p{k}', p, k, None)
       for p in sorted(glob.glob(FIN + '/*.pdf')) for k in range(1, pages_of(p) + 1)]

with open(OUT + '/pages.jsonl', 'w') as out, cf.ThreadPoolExecutor(3) as ex:
    for r in ex.map(run, fin):
        out.write(json.dumps(r) + '\n')
    for items, n in SETS:
        kept = i = 0
        while kept < n and i < len(items):
            batch = items[i:i + n - kept + 3]
            i += len(batch)
            for r in ex.map(run, batch):
                if kept >= n:  # the batch's spares: neither kept nor counted as left out
                    continue
                out.write(json.dumps(r) + '\n')
                kept += 'skip' not in r
        print(items[0][0], 'kept', kept, 'tried', i, flush=True)
