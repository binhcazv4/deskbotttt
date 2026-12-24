import json
import os
import tempfile
from pathlib import Path

T = Path(tempfile.mkdtemp())
os.environ["CLAUDE_CONFIG_DIR"] = str(T)
from terminals import terminals  # noqa: E402

(T / "sessions").mkdir()
(T / "projects/-x").mkdir(parents=True)
START = Path("/proc/self/stat").read_text().rsplit(")", 1)[1].split()[19]


def session(sid, lines, **more):
    d = {"pid": os.getpid(), "procStart": START, "sessionId": sid, "cwd": "/x/máy", "name": sid, "entrypoint": "cli", "status": "idle", "updatedAt": 1, **more}
    (T / f"sessions/{sid}.json").write_text(json.dumps(d))
    (T / f"projects/-x/{sid}.jsonl").write_text("".join(json.dumps(x) + "\n" for x in lines) + '{"broken')


def user(t, **k):
    return {"type": "user", "message": {"content": t}, **k}


def claude(*bs, **k):
    return {"type": "assistant", "message": {"content": list(bs)}, **k}


def text(t):
    return {"type": "text", "text": t}


def tool(i, n, **inp):
    return {"type": "tool_use", "id": i, "name": n, "input": inp}


def result(i):
    return user([{"type": "tool_result", "tool_use_id": i}])


first = [user("build đi"), claude(text("Để t xem.")), claude(tool("a", "Bash")), result("a"), claude(text("Build xong, password=hunter22.")), user("nhắc", isMeta=True), user("tóm tắt", isCompactSummary=True),
         claude(text("lời của agent con"), isSidechain=True)]
session("finished", first, updatedAt=5)
session("working1", [*first, user("test nữa"), claude(tool("b", "Bash"))], status="busy", updatedAt=9)
session("asking12", [*first, claude(tool("c", "AskUserQuestion", questions=[{"question": "Chọn kiểu nào?"}]))], status="busy", updatedAt=7)
session("mine1234", first)
session("bysdk123", first, entrypoint="sdk-py")
session("gone1234", first, procStart="1")
got = terminals(skip={"mine1234"}, doing=lambda n, i: "chạy " + n)
assert [s["name"] for s in got] == ["working1", "asking12", "finished"], got
w, a, f = got
assert f["state"] == "done" and f["text"].startswith("Build xong") and "hunter22" not in f["text"] and f["asked"] == "build đi", f
assert w["state"] == "work" and w["detail"] == "chạy Bash" and w["asked"] == "test nữa" and w["text"] == "" and w["before"].startswith("Build xong"), w
assert a["state"] == "wait" and "Chọn kiểu nào" in a["detail"], a
print("ok")
