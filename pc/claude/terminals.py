"""The Claude Code sessions that the user has open in terminals on this
computer. They are only looked at: what Claude Code itself writes down about
them (~/.claude), never their windows, and nothing is sent to them."""
import json
import os
import re
from pathlib import Path

from prose import redact, split

HOME = Path(os.environ.get("CLAUDE_CONFIG_DIR") or Path.home() / ".claude")
# (a long conversation has tens of megabytes; its end is enough)
TAIL = 4 << 20


def alive(d):
    """the same process still, not another one with its number"""
    try:
        stat = Path(f"/proc/{int(d['pid'])}/stat").read_text()
        return not d.get("procStart") or stat.rsplit(")", 1)[1].split()[19] == str(d["procStart"])
    except (OSError, KeyError, ValueError, IndexError):
        return False


def tail(path):
    with open(path, "rb") as f:
        size = f.seek(0, 2)
        f.seek(max(0, size - TAIL))
        lines = f.read().split(b"\n")
    for line in lines[1:] if size > TAIL else lines:
        try:
            d = json.loads(line)
        except ValueError:
            continue
        if isinstance(d, dict) and not d.get("isSidechain") and d.get("type") in ("user", "assistant"):
            yield d


def blocks(d):
    c = (d.get("message") or {}).get("content")
    return [{"type": "text", "text": c}] if isinstance(c, str) else [b for b in c or [] if isinstance(b, dict)]


def conversation(entries):
    """(what the user asked last, Claude's words since, its answer before that,
    the last tool and whether it still runs)"""
    ask, now, before, tool, results = "", [], "", None, set()
    for d in entries:
        bs = blocks(d)
        if d["type"] == "user":
            results |= {b.get("tool_use_id") for b in bs if b.get("type") == "tool_result"}
            text = "\n".join(b.get("text") or "" for b in bs if b.get("type") == "text").strip()
            kind = (d.get("origin") or {}).get("kind", "human")
            if not text or d.get("isMeta") or d.get("isCompactSummary") or kind != "human" or text.startswith(("<local-command", "<command-", "<bash-", "[Request interrupted")):
                continue
            text = re.sub(r"</?pasted_content[^>]*>", "", text).strip()
            before = now[-1] if now else before
            ask, now, tool = text, [], None
        else:
            for b in bs:
                if b.get("type") == "text" and (b.get("text") or "").strip():
                    now.append(b["text"])
                elif b.get("type") == "tool_use":
                    tool = b
    return ask, now, before, tool, bool(tool) and tool.get("id") not in results


def terminals(skip=(), doing=lambda tool, i: tool):
    """newest first, like Session.public()"""
    out = []
    for f in (HOME / "sessions").glob("*.json"):
        try:
            d = json.loads(f.read_text())
        except (OSError, ValueError):
            continue
        sid = str(d.get("sessionId") or "")
        if not re.fullmatch(r"[\w-]{8,64}", sid) or sid in skip or not str(d.get("entrypoint") or "cli").startswith("cli") or not alive(d):
            continue
        ask, now, before, tool, runs = "", [], "", None, False
        logs = sorted((HOME / "projects").glob(f"*/{sid}.jsonl"), key=lambda p: p.stat().st_mtime)
        if logs:
            try:
                ask, now, before, tool, runs = conversation(tail(logs[-1]))
            except OSError:
                pass
        status = str(d.get("status") or "")
        state = "work" if status == "busy" else "wait" if "wait" in status else "done"
        detail = ""
        if runs and tool.get("name") == "AskUserQuestion":
            qs = [q.get("question") or "" for q in (tool.get("input") or {}).get("questions") or []]
            state, detail = "wait", redact("hỏi: " + " / ".join(qs))[:400]
        elif state == "work":
            detail = redact(doing(tool.get("name") or "", tool.get("input") or {}))[:120] if tool else "đang nghĩ"
        say, text = split(now[-1] if now else "")
        old, _ = split(before)
        out.append({"sid": sid, "term": True, "name": d.get("name") or os.path.basename(d.get("cwd") or "") or sid[:8], "project": d.get("cwd") or "",
                    "state": state, "detail": detail, "asked": redact(ask)[:300], "say": say, "text": text[:6000], "before": old,
                    "at": d.get("updatedAt") or 0})
    return sorted(out, key=lambda s: -s["at"])
