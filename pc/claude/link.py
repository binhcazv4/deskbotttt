"""stdin/stdout <-> the deskbot-claude socket (the phone's end of the wire)"""
import json
import os
import socket
import sys
import threading
import time

p = os.environ.get("DESKBOT_CLAUDE_SOCK") or os.environ["XDG_RUNTIME_DIR"] + "/deskbot-claude.sock"
for _ in range(100):
    s = socket.socket(socket.AF_UNIX)
    try:
        s.connect(p)
        break
    except OSError:
        time.sleep(0.1)
else:
    sys.exit("deskbot-claude is not running")


if os.environ.get("DESKBOT_PHONE"):
    s.sendall(json.dumps({"op": "hello", "phone": os.environ["DESKBOT_PHONE"]}).encode() + b"\n")


def up():
    while b := os.read(0, 65536):
        s.sendall(b)
    os._exit(0)


threading.Thread(target=up, daemon=True).start()
while b := s.recv(65536):
    os.write(1, b)
