"""On-device Muse Gadget SDK live audio for DeskBot (ARMv7 little endian)."""
from array import array
import asyncio
import socket
from pathlib import Path
from musegadget import cli, config, voice_audio


def upsample(pcm, previous):
    # 640 samples on J2 -> one 960-sample SDK frame. One sample of history.
    samples = array("h", pcm)
    out = array("h")
    for a, b in zip(samples[::2], samples[1::2]):
        out.extend((previous, (previous + 2*a)//3, (2*a + b)//3))
        previous = b
    return out.tobytes(), previous


class PhoneAudio:
    def __init__(self, conn):
        self.conn = conn
        self.conn.setblocking(False)
        self.tail = b""
        self.previous = 0

    async def frames(self):
        loop = asyncio.get_running_loop()
        await loop.sock_sendall(self.conn, b"J2OK")
        state = 0
        pending = bytearray()
        while True:
            data = await loop.sock_recv(self.conn, 1280 - len(pending))
            if not data:
                raise ConnectionAbortedError("DeskBot disconnected")
            pending.extend(data)
            if len(pending) == 1280:
                pcm, state = upsample(pending, state)
                pending.clear()
                yield pcm

    def write(self, pcm):
        # Low-pass before reducing 24 kHz to the J2-safe 16 kHz.
        raw = self.tail + pcm
        n = len(raw) // 6 * 6
        self.tail = raw[n:]
        samples = array("h", raw[:n])
        data = array("h")
        for a, b, c in zip(samples[::3], samples[1::3], samples[2::3]):
            data.extend(((self.previous + 2*a + b)//4, (b+c)//2))
            self.previous = c
        self.conn.sendall(data.tobytes())

    def flush(self):
        self.tail = b""
        self.previous = 0

    def close(self):
        self.conn.close()



def main():
    if not config.load_json(config.PAIRING_FILE):
        raise SystemExit("Muse pairing required")
    vm = Path("muse-vm").read_text().strip()
    if not vm:
        raise SystemExit("Missing Muse VM ID")
    with socket.socket(fileno=0) as conn:
        # Replace only PortAudio. SDK handles authentication and voice traffic.
        voice_audio.LiveAudio = lambda: PhoneAudio(conn)
        return cli.main(["voice-call", "--vm-id", vm, "--live"])


if __name__ == "__main__":
    raise SystemExit(main())
