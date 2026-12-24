"""DeskBot's sessions, with a Claude that plays its part"""
import asyncio
import dataclasses
import sys
import types
from importlib.machinery import SourceFileLoader
from importlib.util import module_from_spec, spec_from_loader

sdk = types.ModuleType("claude_agent_sdk")
for n in ("SystemMessage", "AssistantMessage", "ResultMessage", "TextBlock", "ThinkingBlock", "ToolUseBlock"):
    def init(self, **k):
        self.__dict__.update(k)
    setattr(sdk, n, type(n, (), {"__init__": init}))
OPTIONS = []


@dataclasses.dataclass
class Info:
    session_id: str


def options(**k):
    OPTIONS.append(k)
    return k


class Client:
    def __init__(self, o):
        self.o, self.q = o, asyncio.Queue()

    async def __aenter__(self):
        return self

    async def __aexit__(self, *a):
        pass

    async def query(self, text):
        if self.o["resume"] and not getattr(self, "told", False):
            # a copied conversation has a turn of its own first
            self.told = True
            self.q.put_nowait(sdk.ResultMessage(session_id="r", result="", is_error=False, subtype="success"))
        self.q.put_nowait(sdk.AssistantMessage(parent_tool_use_id=None, content=[sdk.TextBlock(text="xong: " + text)]))
        self.q.put_nowait(sdk.ResultMessage(session_id="r", result="xong: " + text, is_error=False, subtype="success"))

    async def receive_messages(self):
        while True:
            yield await self.q.get()


sdk.ClaudeAgentOptions, sdk.ClaudeSDKClient, sdk.list_sessions = options, Client, lambda directory, limit: [Info("old1")]
sys.modules["claude_agent_sdk"] = sdk
loader = SourceFileLoader("server", "deskbot-claude")
server = module_from_spec(spec_from_loader("server", loader))
loader.exec_module(server)
server.cli = lambda: "claude"
TERMS = [{"sid": "a" * 8, "name": "A", "project": "/"}, {"sid": "b" * 8, "name": "B", "project": "/"}]
server.terminals = lambda *a: TERMS


async def until(f):
    for _ in range(200):
        if f():
            return
        await asyncio.sleep(0.01)
    raise AssertionError("never")


async def main():
    # two are open there: it asks which, it does not guess
    try:
        await server.do({"op": "resume", "project": "/", "text": "x"})
        raise SystemExit("guessed")
    except ValueError as e:
        assert "A, B" in str(e), e
    _, sid = await server.do({"op": "resume", "project": "/", "text": "một", "from": "b" * 8})
    s = server.sessions[sid]
    await until(lambda: s.state == "done")
    assert OPTIONS[-1]["resume"] == "b" * 8 and OPTIONS[-1]["fork_session"] and s.say == "xong: một", (OPTIONS[-1], s.say)
    await server.do({"op": "send", "sid": sid, "text": "hai"})
    await until(lambda: s.say == "xong: hai" and s.state == "done")
    _, sid = await server.do({"op": "start", "project": "/", "text": "ba"})
    await until(lambda: server.sessions[sid].say == "xong: ba")
    assert not OPTIONS[-1]["resume"]
    TERMS.clear()
    _, sid = await server.do({"op": "resume", "project": "/", "text": "x"})
    await until(lambda: server.sessions[sid].state == "done")
    assert OPTIONS[-1]["resume"] == "old1"
    for s in list(server.sessions.values()):
        server.close(s)
    await asyncio.sleep(0.05)


asyncio.run(main())
print("ok")
