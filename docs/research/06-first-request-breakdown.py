#!/usr/bin/env python3
"""Break the FIRST request of Claude Code sessions into parts, from the transcript's own
`api-request-shape` (system blocks + tool schemas) and `api-request-blob` (messages) records.
Usage: 06-first-request-breakdown.py TRANSCRIPT.jsonl [REQUEST_INDEX]
Characters are exact; tokens = chars * (real first-request total / total chars), so the parts
add up to the real usage number. Only the split INSIDE the request assumes one chars/token ratio."""
import json, re, sys, collections

NAMES = set()  # server names from mcp_instructions_delta attachments (exact)

def load(path):
    shapes, blobs, reqs = {}, {}, []
    for l in open(path):
        if 'mcp_instructions_delta' in l:
            try:
                NAMES.update(json.loads(l)['attachment'].get('addedNames', []))
            except Exception:
                pass
        if '"api-request' not in l and '"assistant"' not in l:
            continue
        try:
            d = json.loads(l)
        except Exception:
            continue
        t = d.get('type')
        if t == 'api-request-shape': shapes[d['shapeHash']] = d['shape']
        elif t == 'api-request-blob': blobs[d['hash']] = d['message']
        elif t == 'api-request': reqs.append(d)
        elif t == 'assistant' and reqs and 'u' not in reqs[-1]:
            reqs[-1]['u'] = d['message'].get('usage')
    return shapes, blobs, reqs

MARKERS = [
    (r'^# MCP Server Instructions', 'mcp'),
    (r'^The following skills are available', 'system: skills listing'),
    (r'^Available agent types for the Agent tool', 'system: agent list'),
    (r'^The following deferred tools', 'system: deferred tool names'),
]

def norm(n):
    return re.sub(r'[^A-Za-z0-9_-]', '_', n)

def split_system(tx, known=()):
    known = set(known) | {norm(m) for m in re.findall(r'mcp__([^_\s,]+(?:_[^_\s,]+)*?)__', tx)}
    """Cut the system message at its known headers. The MCP part holds one `## server` section each,
    and ends where the next known header starts (the skills listing follows the last server)."""
    cuts = []
    for rx, label in MARKERS:
        for m in re.finditer(rx, tx, re.M):
            cuts.append((m.start(), label))
    cuts.sort()
    out = collections.OrderedDict()
    out['system: environment'] = cuts[0][0] if cuts else len(tx)
    for i, (pos, label) in enumerate(cuts):
        end = cuts[i + 1][0] if i + 1 < len(cuts) else len(tx)
        seg = tx[pos:end]
        if label == 'mcp':
            cur = None  # a `## ` line starts a server only if it names a known server or looks like an id
            for sec in re.split(r'\n(?=## )', seg)[1:]:
                h = sec.split('\n', 1)[0][3:].strip()
                idlike = (':' in h or '.' in h) and not re.search(r'\s', h)
                if cur is None or norm(h) in known or idlike:
                    cur = 'instructions: MCP ' + h
                out[cur] = out.get(cur, 0) + len(sec)
        else:
            out[label] = out.get(label, 0) + len(seg)
    return out

def parts(shapes, blobs, r):
    sh = shapes[r['shapeHash']]
    p = collections.OrderedDict()
    p['system: Claude Code + desktop-app prompt'] = sum(len(s.get('text', '')) for s in sh['system'])
    for t in sh['tools']:
        n = t['name']
        k = ('tools: MCP ' + n.split('__')[1]) if n.startswith('mcp__') else 'tools: built-in'
        p[k] = p.get(k, 0) + len(json.dumps(t, ensure_ascii=False))
    known = {norm(t['name'].split('__')[1]) for t in sh['tools'] if t['name'].startswith('mcp__')} | {norm(n) for n in NAMES}
    for h in r['tail']:
        m = blobs.get(h)
        if not m:
            continue
        for b in m['content']:
            tx = b.get('text', '') if isinstance(b, dict) else str(b)
            if m['role'] == 'system':
                for k, c in split_system(tx, known).items():
                    p[k] = p.get(k, 0) + c
            else:
                p['messages: first user turn + reminders'] = p.get('messages: first user turn + reminders', 0) + len(tx)
    return p

if __name__ == '__main__':
    shapes, blobs, reqs = load(sys.argv[1])
    r = reqs[int(sys.argv[2]) if len(sys.argv) > 2 else 0]
    u = r['u']
    total = u['input_tokens'] + u['cache_creation_input_tokens'] + u['cache_read_input_tokens']
    p = parts(shapes, blobs, r)
    chars = sum(p.values())
    ratio = chars / total
    print(f'first request: {total} tokens, {chars} chars ({ratio:.2f} chars/token)')
    for k, c in sorted(p.items(), key=lambda x: -x[1]):
        print(f'{round(c / ratio):>7} tokens {c:>7} chars  {k}')
