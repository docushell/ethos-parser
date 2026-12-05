#!/usr/bin/env python3
"""Decision #199, stage 3: how much of a page's reading order the recognized text keeps.

    python3 docs/measurements/rendered-ocr/order.py DIR [DIR ...]

For each page of each DIR (as `run.py` or `one_command.py` writes one), the recognized words and
the truth's, tokenized by `score.py`, compared **in order**: twice their longest common
subsequence over the two lengths. That is one minus the normalized indel distance, the measure
behind NID, taken over words rather than characters. Beside it, the same pages' bag-of-words F1:
a page whose words are all read but out of order scores high on F1 and low here. Summed per set,
weighted by words; the pages that lose most to order are listed. On the pages with a human
ground truth (`.gold.md`), the recognized words and the text layer's are each compared in order
with it too."""
import sys, os, json, collections

src = open(os.path.join(os.path.dirname(os.path.abspath(__file__)), 'score.py')).read()
ns = {}
exec(src.split('\nS = collections.defaultdict')[0].replace('D = sys.argv[1]', 'D = None'), ns)
tokens, plain = ns['tokens'], ns['plain']


def lcs(a, b):
    """The longest common subsequence's length, bit-parallel (Hyyrö 2004)."""
    if not a or not b:
        return 0
    pos, mask = {}, (1 << len(a)) - 1
    for i, x in enumerate(a):
        pos[x] = pos.get(x, 0) | (1 << i)
    v = mask
    for y in b:
        u = v & pos.get(y, 0)
        v = ((v + u) | (v - u)) & mask
    return len(a) - bin(v).count('1')


for d in sys.argv[1:]:
    per, sets = [], collections.defaultdict(lambda: [0, 0, 0, 0])
    gold = [0, 0, 0, 0, 0]  # pages; ocr: 2*LCS, length; text layer: 2*LCS, length
    for line in open(d + '/pages.jsonl'):
        r = json.loads(line)
        if 'skip' in r:
            continue
        t = tokens(plain(open(f"{d}/f/{r['key']}.truth.md", encoding='utf-8').read()))
        o = tokens(plain(open(f"{d}/f/{r['key']}.ocr.md", encoding='utf-8').read()))
        common = lcs(t, o)
        bag = sum((collections.Counter(t) & collections.Counter(o)).values())
        s = sets[r['set']]
        s[0] += common; s[1] += bag; s[2] += len(t); s[3] += len(o)
        n = len(t) + len(o)
        per.append((2 * bag / n - 2 * common / n if n else 0, r['key'], 2 * common / n if n else 1))
        if os.path.exists(f"{d}/f/{r['key']}.gold.md"):
            g = tokens(plain(open(f"{d}/f/{r['key']}.gold.md", encoding='utf-8').read()))
            gold[0] += 1
            gold[1] += 2 * lcs(g, o); gold[2] += len(g) + len(o)
            gold[3] += 2 * lcs(g, t); gold[4] += len(g) + len(t)
    print(f'== {d}')
    for name, (common, bag, nt, no) in sorted(sets.items()):
        print(f'  {name:4s} in order {2 * common / (nt + no):.4f}   as a bag {2 * bag / (nt + no):.4f}')
    if gold[0]:
        print(f'  against the human ground truth, {gold[0]} pages: in order {gold[1] / gold[2]:.4f}'
              f' (text layer {gold[3] / gold[4]:.4f})')
    print('  most lost to order:', ', '.join(f'{k} {o:.2f} (-{g:.2f})' for g, k, o in sorted(per)[::-1][:8]))
