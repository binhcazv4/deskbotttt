import asyncio,socket
from muse_voice import PhoneAudio
from musegadget.voice_call import VoiceCall
async def test():
    a,b=socket.socketpair()
    m=PhoneAudio(a)
    b.sendall(b'\x00\x10'*640)
    data=await m.frames().__anext__()
    assert b.recv(4)==b'J2OK' and len(data)==1920
    m.write(data[:128]);m.write(data[128:])
    out=b.recv(1280)
    assert len(out)==1280 and out[16:]==b'\x00\x10'*632
    b.close();m.close()
asyncio.run(test())
print("audio OK")
