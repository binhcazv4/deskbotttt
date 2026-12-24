"""The Claude Code sessions that the user has open in terminals on this
computer. What they do is read from what Claude Code itself writes down about
them (~/.claude). A message for one of them is put into its window, as the user
would do it; the phone has asked for a touch before."""
import json
import os
import re
import subprocess
import time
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
                    "at": d.get("updatedAt") or 0, "pid": int(d["pid"])})
    return sorted(out, key=lambda s: -s["at"])


def run(*a, **k):
    return subprocess.run(a, capture_output=True, text=True, timeout=5, **k)


def umbriel(*a):
    r = run("umbriel", *a)
    if r.returncode:
        raise ValueError((r.stderr or r.stdout).strip()[:200] or "umbriel?")
    return r.stdout


def window(s):
    """its window: a parent of the process has it, and it bears the name (with
    several tabs only the one in front does)"""
    pids, p = set(), s["pid"]
    while p > 1:
        pids.add(p)
        p = int(Path(f"/proc/{p}/stat").read_text().rsplit(")", 1)[1].split()[1])
    mine = [w for w in json.loads(umbriel("windows", "--json")) if w.get("pid") in pids]
    named = [w for w in mine if s["name"] in (w.get("title") or "")]
    if len(named) != 1:
        raise ValueError(f"không chắc cửa sổ nào là phiên {s['name']}" if mine else f"không thấy cửa sổ của phiên {s['name']}")
    return named[0]["id"]


def focused():
    try:
        return json.loads(umbriel("focused-window", "--json")).get("id")
    except ValueError:
        return None


def send(sid, text):
    s = next((x for x in terminals() if x["sid"] == sid), None)
    if not s:
        raise ValueError("phiên đó đã đóng")
    # one line, and only words: "!" would be a command of the shell, "/" one of Claude Code
    text = " ".join("".join(c if c.isprintable() else " " for c in text).split())
    if not text or text[0] in "!/#":
        raise ValueError("chỉ gửi được lời nhắn, không gửi lệnh bắt đầu bằng ! / #")
    if s["state"] == "wait":
        raise ValueError(f"phiên {s['name']} đang hỏi, phải trả lời trên máy tính")
    if "yes" in run("loginctl", "show-session", os.environ.get("XDG_SESSION_ID") or "auto", "-p", "LockedHint").stdout:
        raise ValueError("máy tính đang khoá màn hình")
    w, before = window(s), focused()

    def there():
        if focused() != w:
            raise ValueError("cửa sổ đó không nhận được bàn phím, chưa gửi")

    if before != w:
        umbriel("msg", "window-focus", w)
        end = time.time() + 1.5
        while focused() != w and time.time() < end:
            time.sleep(0.05)
        time.sleep(0.25)
    there()
    # pasted (the middle button's clipboard, not the user's): keys would go
    # through the Vietnamese input method
    subprocess.run(["wl-copy", "--primary"], input=text, text=True, timeout=5, stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
    run("wtype", "-M", "shift", "-k", "Insert", "-m", "shift")
    time.sleep(0.5)
    there()
    run("wtype", "-k", "Return")
    run("wl-copy", "--primary", "--clear")
    seen = s["state"] == "work"
    end = time.time() + 4
    while not seen and time.time() < end:
        time.sleep(0.3)
        n = next((x for x in terminals() if x["sid"] == sid), s)
        seen = n["state"] == "work" or n["asked"] != s["asked"]
    if before and before != w:
        umbriel("msg", "window-focus", before)
    if not seen:
        return f"đã gõ vào {s['name']}, nhưng chưa thấy Claude nhận: xem lại trên máy tính"
    return f"đã gửi vào {s['name']}" + (", Claude đọc khi xong việc đang làm" if s["state"] == "work" else "")
