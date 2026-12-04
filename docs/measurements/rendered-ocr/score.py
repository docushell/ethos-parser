#!/usr/bin/env python3
"""Decision #198: the scores of `run.py OUT`.

    python3 docs/measurements/rendered-ocr/score.py OUT        # prints; writes OUT/score.json

**Words**: the bag-of-words scorer behind `docs/35-OCR-SCOPE.md` §3's word F1 (NFKC, lower case,
curly quotes and dashes folded, a line-end hyphen joined, edge punctuation off; multiset matches).

**Numbers keep their signs.** A token holding a digit is a number. A lone `(` before one joins it,
and a lone `)` or `%` after one joins it, so spacing alone is no error. A lone `-` does not: in a
table it is an empty cell far more often than a sign set apart. Three keys, each a multiset match
per page, summed per set:
  L1 digits only, so `(1,234.5)` is `12345`: a digit wrong, missing or extra;
  L2 digits and separators, `1,234.5`: also a separator read wrong;
  L3 L2 plus the sign: negative (a leading `-` or brackets) and `%`.
`1 - precision` at L3 is the share of the numbers the recognizer wrote that the page does not hold
as written. **Currency signs are counted per page, not per number**: a table often sets `$` in a
column of its own, and which number it then stands beside differs between a text layer and a
reading of the pixels, so matching it to a number measures the layout. Each sign the truth holds
more often than the recognized text is `lost`, and each it holds less often is `invented`. An
unmatched L1 number is classed `sub1` (one digit replaced: same length, one place
differs from an unmatched truth number), `indel1` (one digit added or lost) or `other` (a split, a
join, or nothing like it in the truth). A sign is `lost` where the same L2 number is read without
it, and `invented` where it is read with one the truth does not give it.

A Markdown heading that is a number and nothing else is counted on both sides."""
import sys, re, json, unicodedata, collections

D = sys.argv[1]
_MAP = str.maketrans({c: "'" for c in "‘’‚‛′´`"} | {c: '"' for c in "“”„‟″"}
                     | {c: "-" for c in "‐‑‒–—−­"})
DASH = str.maketrans({c: '-' for c in '‐‑‒–—−'})
CUR = '$€£¥₹'


def tokens(text):
    pieces = unicodedata.normalize('NFKC', text).lower().translate(_MAP).split()
    joined, i = [], 0
    while i < len(pieces):
        t = pieces[i]
        while len(t) > 1 and t.endswith('-') and t[-2].isalpha() and i + 1 < len(pieces) and pieces[i + 1][:1].islower():
            i += 1
            t = t[:-1] + pieces[i]
        joined.append(t)
        i += 1
    edge = lambda c: unicodedata.category(c)[0] in 'PS'
    out = []
    for t in joined:
        a, b = 0, len(t)
        while a < b and edge(t[a]):
            a += 1
        while b > a and edge(t[b - 1]):
            b -= 1
        if a < b:
            out.append(t[a:b])
    return out


def plain(md):
    """Markdown and HTML marks off, so both sides are compared as text."""
    t = re.sub(r'\\(.)', r'\1', re.sub(r'<[^>]+>', ' ', md))
    out = []
    for line in t.split('\n'):
        if re.fullmatch(r'\s*\|?(\s*:?-{3,}:?\s*\|)+\s*:?-*:?\s*', line):
            continue
        out.append(re.sub(r'^\s*#{1,6}\s+', '', line).replace('|', ' '))
    return '\n'.join(out)


def heads(md):
    n = 0
    for line in md.split('\n'):
        m = re.match(r'^\s*#{1,6}\s+(.*)$', line)
        if m and re.search(r'\d', m.group(1)) and not re.search(r'[^\W\d_]', m.group(1)):
            n += 1
    return n


def nums(text):
    p = unicodedata.normalize('NFKC', text).translate(DASH).split()
    m, i = [], 0
    while i < len(p):
        t = p[i]
        while t == '(' and i + 1 < len(p):
            i += 1
            t += p[i]
        if m and t in {')', '%', ')%', '%)'} and re.search(r'\d', m[-1]):
            m[-1] += t
        else:
            m.append(t)
        i += 1
    out = []
    for t in m:
        t = t.strip('"\'*_`“”‘’')
        while len(t) > 1 and t[-1] in '.,;:':
            t = t[:-1]
        if not re.search(r'\d', t):
            continue
        s = ''.join(c for c in t if c.isdigit() or c in '.,')
        neg = bool(re.match(r'^[^\w(]*-', t) or re.match(r'^[^\d]*\(.*\d.*\)', t))
        out.append((''.join(c for c in t if c.isdigit()), s, (s, neg, '%' in t)))
    return out


def match(a, b):
    ca, cb = collections.Counter(a), collections.Counter(b)
    return sum((ca & cb).values()), sum(ca.values()), sum(cb.values()), ca - cb, cb - ca


def classify(uo, ut):
    ut = collections.Counter(ut)
    cls, ex = collections.Counter(), []
    for k in sorted(uo.elements()):
        hit = None
        for j in ut:
            if ut[j] and len(j) == len(k) and sum(x != y for x, y in zip(j, k)) == 1:
                hit = ('sub1', j)
                break
        if not hit:
            for j in ut:
                if ut[j] and abs(len(j) - len(k)) == 1:
                    s, l = (j, k) if len(j) < len(k) else (k, j)
                    if any(l[:x] + l[x + 1:] == s for x in range(len(l))):
                        hit = ('indel1', j)
                        break
        if hit:
            ut[hit[1]] -= 1
            cls[hit[0]] += 1
            ex.append((hit[0], k, hit[1]))
        else:
            cls['other'] += 1
            ex.append(('other', k, None))
    return cls, ex


def f(h, a, b):
    p, r = (h / a if a else 1), (h / b if b else 1)
    return p, r, 2 * p * r / (p + r) if p + r else 0


S = collections.defaultdict(lambda: collections.defaultdict(float))
PER, EX, SIGN, SKIP = [], [], [], collections.Counter()
for line in open(D + '/pages.jsonl'):
    r = json.loads(line)
    if 'skip' in r:
        SKIP[(r['set'], r['skip'][:60])] += 1
        continue
    md = {}
    for e in ('truth', 'ocr', 'pdfium', 'gold'):
        try:
            md[e] = open(f"{D}/f/{r['key']}.{e}.md", encoding='utf-8').read()
        except FileNotFoundError:
            pass
    pt = {e: plain(v) for e, v in md.items()}
    n = {e: nums(v) for e, v in pt.items()}
    s = S[r['set']]
    row = {'key': r['key'], 'pdf': r['pdf'], 'ocr_s': r['ocr_s'], 'dpi': r['dpi']}
    s['pages'] += 1; s['ocr_s'] += r['ocr_s']; s['render_s'] += r['render_s']
    wo, wt = collections.Counter(tokens(pt['ocr'])), collections.Counter(tokens(pt['truth']))
    s['w_hit'] += sum((wo & wt).values()); s['w_ocr'] += sum(wo.values()); s['w_truth'] += sum(wt.values())
    for L, idx in (('L1', 0), ('L2', 1), ('L3', 2)):
        h, a, b, uo, ut = match([x[idx] for x in n['ocr']], [x[idx] for x in n['truth']])
        s[L + '_hit'] += h; s[L + '_ocr'] += a; s[L + '_truth'] += b
        row[L] = [h, a, b]
        if L == 'L1':
            cls, ex = classify(uo, ut)
            for c, v in cls.items():
                s['err_' + c] += v
            EX += [[r['key']] + list(e) for e in ex]
    so, st = collections.Counter(x[2] for x in n['ocr']), collections.Counter(x[2] for x in n['truth'])
    uo, ut = so - st, st - so
    # A sign lost or invented: the same digits on the other side without that sign, whatever the
    # other sign did, "(10%)" read as "10" losing both. One with the other sign kept is matched
    # first; each number on the other side is matched once.
    for name, i in (('neg', 1), ('pct', 2)):
        s[name + '_truth'] += sum(c for t, c in st.items() if t[i])
        for src, dst, kind in ((ut, uo, 'lost'), (uo, ut, 'invented')):
            left = collections.Counter(dst)
            for t, c in src.items():
                if not t[i]:
                    continue
                for u in sorted((u for u in left if u[0] == t[0] and not u[i]),
                                key=lambda u: u[3 - i] != t[3 - i]):
                    k = min(c, left[u])
                    if k:
                        left[u] -= k; c -= k
                        s[f'{name}_{kind}'] += k
                        SIGN.append([r['key'], name, kind, t[0]])
    for c in CUR:
        a, b = pt['ocr'].count(c), pt['truth'].count(c)
        s['cur_truth'] += b; s['cur_lost'] += max(0, b - a); s['cur_invented'] += max(0, a - b)
        if a != b:
            SIGN.append([r['key'], 'cur', c, b, a])
    s['numhead_ocr'] += heads(md['ocr']); s['numhead_truth'] += heads(md['truth'])
    if 'pdfium' in n:
        h, a, b, _, _ = match([x[1] for x in n['pdfium']], [x[1] for x in n['truth']])
        s['pf_hit'] += h; s['pf_n'] += a; s['pf_truth'] += b
    if 'gold' in md:
        wg = collections.Counter(tokens(pt['gold']))
        s['g_gold'] += sum(wg.values()); s['gn_gold'] += len(n['gold'])
        for src in ('ocr', 'truth'):
            w = collections.Counter(tokens(pt[src]))
            s[f'g_{src}_hit'] += sum((w & wg).values()); s[f'g_{src}_n'] += sum(w.values())
            h, a, _, _, _ = match([x[1] for x in n[src]], [x[1] for x in n['gold']])
            s[f'gn_{src}_hit'] += h; s[f'gn_{src}_n'] += a
    PER.append(row)

tot = collections.defaultdict(float)
for s in S.values():
    for k, v in s.items():
        tot[k] += v
S['all'] = tot
for name, s in S.items():
    pg = max(s['pages'], 1)
    print(f"== {name}: {int(s['pages'])} pages; OCR {s['ocr_s'] / pg:.2f} s a page, render {s['render_s'] / pg:.2f} s")
    print('  words       P %.4f R %.4f F1 %.4f' % f(s['w_hit'], s['w_ocr'], s['w_truth']),
          f"(ocr {int(s['w_ocr'])}, truth {int(s['w_truth'])})")
    for L in ('L1', 'L2', 'L3'):
        print(f'  numbers {L}  P %.4f R %.4f F1 %.4f' % f(s[L + '_hit'], s[L + '_ocr'], s[L + '_truth']),
              f"(ocr {int(s[L + '_ocr'])}, truth {int(s[L + '_truth'])})")
    print(f"  per 1,000 numbers written, not on the page as written: "
          f"{1000 * (1 - f(s['L3_hit'], s['L3_ocr'], s['L3_truth'])[0]):.1f} "
          f"(digits {1000 * (1 - f(s['L1_hit'], s['L1_ocr'], 1)[0]):.1f})")
    print('  unmatched L1 numbers: sub1 %d, indel1 %d, other %d' % (s['err_sub1'], s['err_indel1'], s['err_other']))
    for nm in ('neg', 'cur', 'pct'):
        print(f"  {nm}: truth {int(s[nm + '_truth'])}, lost {int(s[nm + '_lost'])}, invented {int(s[nm + '_invented'])}")
    print('  number-only headings: ocr %d, truth %d' % (s['numhead_ocr'], s['numhead_truth']))
    if s['pf_n']:
        print('  truth check, pdfium numbers (L2) against it: P %.4f R %.4f' % f(s['pf_hit'], s['pf_n'], s['pf_truth'])[:2])
    if s['g_gold']:
        for src in ('ocr', 'truth'):
            print(f'  against the human ground truth, {src:5s}: words F1 %.4f, numbers (L2) F1 %.4f' % (
                f(s[f'g_{src}_hit'], s[f'g_{src}_n'], s['g_gold'])[2], f(s[f'gn_{src}_hit'], s[f'gn_{src}_n'], s['gn_gold'])[2]))
print('skipped:', sum(SKIP.values()), dict(SKIP))
json.dump({'per_page': PER, 'unmatched_numbers': EX, 'signs': SIGN}, open(D + '/score.json', 'w'), indent=0)
