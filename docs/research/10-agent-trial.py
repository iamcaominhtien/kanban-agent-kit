#!/usr/bin/env python3
"""Run one `claude -p` prompt in a throwaway project and say what the model did with the
agents and skills: which tools the main agent called, which subagents it started (and with
what model), which skills were loaded, tokens and cost.

Usage: 10-agent-trial.py PROJECT_DIR MODEL "prompt" [--max-turns N]

PROJECT_DIR must be a throwaway copy (install the bundle there first with
`kanban-kit install lean-agents --scope project --shared`); the real ~/.claude* is not
touched by this script, but `claude -p` still reads it for login and user-level skills.
Reads the stream-json output only; prints a short table, then the final answer.
"""
import json
import subprocess
import sys


def main():
    if len(sys.argv) < 4:
        sys.exit(__doc__)
    proj, model, prompt = sys.argv[1:4]
    extra = sys.argv[4:]
    cmd = ["claude", "-p", "--model", model, "--output-format", "stream-json", "--verbose"] + extra + [prompt]
    p = subprocess.run(cmd, cwd=proj, stdin=subprocess.DEVNULL, capture_output=True, text=True)
    main_calls, sub_calls, answer, result = [], [], "", {}
    for line in p.stdout.splitlines():
        try:
            e = json.loads(line)
        except ValueError:
            continue
        sub = bool(e.get("parent_tool_use_id"))
        if e.get("type") == "assistant":
            for b in e["message"].get("content", []):
                if b.get("type") != "tool_use":
                    continue
                i = b.get("input", {})
                if b["name"] in ("Agent", "Task"):
                    desc = f'{i.get("subagent_type")} model={i.get("model")} effort={i.get("effort")}'
                elif b["name"] == "Skill":
                    desc = str(i.get("skill"))
                else:
                    desc = (i.get("command") or i.get("pattern") or i.get("file_path")
                            or i.get("query") or i.get("url") or "")
                (sub_calls if sub else main_calls).append((b["name"], str(desc)[:90]))
        elif e.get("type") == "result":
            result = e
            answer = e.get("result", "")
    print("MAIN agent tool calls:")
    for n, d in main_calls:
        print(f"  {n:8} {d}")
    print(f"SUBAGENT tool calls: {len(sub_calls)}")
    for n, d in sub_calls[:25]:
        print(f"  {n:8} {d}")
    u = result.get("usage", {})
    print("session_id", result.get("session_id"))
    print("turns", result.get("num_turns"), "cost_usd", result.get("total_cost_usd"),
          "in/cc/cr/out", u.get("input_tokens"), u.get("cache_creation_input_tokens"),
          u.get("cache_read_input_tokens"), u.get("output_tokens"))
    print("--- answer\n" + answer)


main()
