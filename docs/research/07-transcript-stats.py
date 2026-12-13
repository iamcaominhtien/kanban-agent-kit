#!/usr/bin/env python3
"""Read-only statistics from Claude Code transcripts (~/.claude/projects/**.jsonl).

Usage: 07-transcript-stats.py kanban|subagents|delegation [ROOT]
  kanban      size in characters of every `mcp__kanban__*` tool RESULT, grouped by tool+action
  subagents   first-request tokens (input + cache_creation + cache_read) of every subagent
              transcript (subagents/agent-*.jsonl), grouped by agent type when known
  delegation  per main session: Agent calls vs all tool calls, and how often `model` was given
ROOT defaults to ~/.claude/projects. Nothing is written. Characters are exact; tokens are the
API's own usage numbers, never estimated."""
import collections, glob, json, os, statistics, sys

ROOT = os.path.expanduser('~/.claude/projects')


def records(path):
    with open(path, errors='replace') as f:
        for line in f:
            try:
                yield json.loads(line)
            except Exception:
                continue


def blocks(d, role=None):
    """Content blocks of a conversation record. Only `assistant` and `user` records are the
    conversation itself: `api-request-blob` records repeat earlier messages and would count
    every call again (found by cross-check against an independent recount)."""
    if d.get('type') not in ('assistant', 'user') or (role and d.get('type') != role):
        return []
    c = (d.get('message') or {}).get('content')
    return c if isinstance(c, list) else []


def result_chars(b):
    c = b.get('content')
    if isinstance(c, str):
        return len(c)
    if isinstance(c, list):
        return sum(len(x.get('text', '')) for x in c if isinstance(x, dict))
    return 0


def pct(v, p):
    v = sorted(v)
    return v[min(len(v) - 1, int(len(v) * p))]


def row(name, v):
    return f'{name:44} n={len(v):5} median={int(statistics.median(v)):7} p90={pct(v, .9):7} max={max(v):7} total={sum(v):9}'


def kanban(files):
    sizes, calls = collections.defaultdict(list), 0
    done_ids = set()  # forked/resumed sessions copy history: count each tool_use id once
    for f in files:
        uses = {}
        for d in records(f):
            for b in blocks(d):
                if d['type'] == 'assistant' and b.get('type') == 'tool_use' and str(b.get('name', '')).startswith('mcp__kanban__'):
                    if b['id'] in done_ids:
                        continue
                    done_ids.add(b['id'])
                    i = b.get('input') or {}
                    key = b['name'][len('mcp__kanban__'):]
                    for part in ('item', 'action'):
                        if i.get(part):
                            key += ' ' + str(i[part])
                    uses[b['id']] = key
                elif d['type'] == 'user' and b.get('type') == 'tool_result' and b.get('tool_use_id') in uses:
                    sizes[uses.pop(b['tool_use_id'])].append(result_chars(b))
                    calls += 1
    print(f'kanban results: {calls} calls, {sum(map(sum, sizes.values()))} chars in total')
    for k in sorted(sizes, key=lambda k: -sum(sizes[k])):
        print(row(k, sizes[k]))
    allv = [x for v in sizes.values() for x in v]
    if allv:
        print(row('ALL', allv))


def first_usage(path):
    for d in records(path):
        if d.get('type') == 'assistant':
            u = (d.get('message') or {}).get('usage') or {}
            return (u.get('input_tokens', 0) + u.get('cache_creation_input_tokens', 0)
                    + u.get('cache_read_input_tokens', 0))
    return None


def subagents(root):
    # agent type comes from the parent's Agent tool_use that carries the agent's id in its result
    by_type = collections.defaultdict(list)
    for sub in glob.glob(root + '/*/*/subagents/agent-*.jsonl'):
        tot = first_usage(sub)
        if not tot:
            continue
        meta = sub[:-len('.jsonl')] + '.meta.json'
        kind = 'unknown'
        if os.path.exists(meta):
            try:
                kind = json.load(open(meta)).get('agentType') or 'unknown'
            except Exception:
                pass
        by_type[kind].append(tot)
    print('first-request tokens of subagents (input + cache_creation + cache_read)')
    for k in sorted(by_type, key=lambda k: -len(by_type[k])):
        print(row(k, by_type[k]))
    allv = [x for v in by_type.values() for x in v]
    if allv:
        print(row('ALL', allv))


def delegation(files):
    agent = tools = with_model = bg = 0
    sessions = 0
    seen = set()
    for f in files:
        a = t = 0
        for d in records(f):
            for b in blocks(d, 'assistant'):
                if b.get('type') != 'tool_use' or b.get('id') in seen:
                    continue
                seen.add(b.get('id'))
                t += 1
                if b.get('name') in ('Agent', 'Task'):
                    a += 1
                    i = b.get('input') or {}
                    with_model += 1 if i.get('model') else 0
                    bg += 1 if i.get('run_in_background') in (True, 'true') else 0  # stored as bool or string
        sessions += 1
        agent, tools = agent + a, tools + t
    print(f'main sessions={sessions} tool calls={tools} Agent calls={agent} '
          f'({100 * agent / max(tools, 1):.2f}% of tool calls) with explicit model={with_model} background={bg}')


if __name__ == '__main__':
    if len(sys.argv) < 2 or sys.argv[1] not in ('kanban', 'subagents', 'delegation'):
        sys.exit(__doc__)
    root = os.path.expanduser(sys.argv[2]) if len(sys.argv) > 2 else ROOT
    mains = glob.glob(root + '/*/*.jsonl')  # main sessions only, not subagents/
    if sys.argv[1] == 'kanban':
        kanban(mains + glob.glob(root + '/*/*/subagents/agent-*.jsonl'))
    elif sys.argv[1] == 'subagents':
        subagents(root)
    else:
        delegation(mains)
