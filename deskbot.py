import ctypes as c, json, os, sys, uuid, time, queue, threading, struct
import subprocess as sp
from pathlib import Path
from urllib.request import Request, urlopen
import websocket

env=os.getenv
events=queue.Queue()
opus=c.CDLL('libopus.so.0')
ptr=c.c_void_p
num=c.c_int
def bind(name,res,*args):
    fn=getattr(opus,'opus_'+name)
    fn.restype=res
    fn.argtypes=args
    return fn
encoder=bind('encoder_create',ptr,num,num,num,ptr)
decoder=bind('decoder_create',ptr,num,num,ptr)
encode=bind('encode',num,ptr,ptr,num,ptr,num)
decode=bind('decode',num,ptr,ptr,num,ptr,num,num)
free_enc=bind('encoder_destroy',None,ptr)
free_dec=bind('decoder_destroy',None,ptr)
params=dict(format='opus',sample_rate=16000,channels=1,frame_duration=60)

def connect(show):
    path=Path(env('DESKBOT_ID','./identity'))
    if not path.exists():
        path.write_text(str(uuid.uuid4()))
    uid=str(uuid.UUID(path.read_text().strip()))
    mac='02:'+':'.join(uid.replace('-','')[i:i+2] for i in range(0,10,2))
    headers={'Device-Id':mac,'Client-Id':uid,'Protocol-Version':'1'}
    url=env('XIAOZHI_WS')
    token=env('XIAOZHI_TOKEN','')
    if not url:
        body=dict(version=2,mac_address=mac,uuid=uid,chip_model_name='esp32s3',
                  application=dict(name='deskbot',version='1.9.0'),
                  board=dict(type='bread-compact-wifi',mac=mac))
        req=Request('https://api.tenclass.net/xiaozhi/ota/',json.dumps(body).encode(),
                    dict(headers,**{'Content-Type':'application/json','User-Agent':'bread-compact-wifi/1.9.0','Activation-Version':'1'}))
        with urlopen(req,timeout=12) as r:
            data=json.load(r)
        if data.get('activation'):
            show('MA '+str(data['activation'].get('code','?')))
            time.sleep(10)
            return
        url=data['websocket']['url']
        token=data['websocket'].get('token','')
        if not url.startswith('wss://'): raise ValueError('TLS required')
    if token: headers['Authorization']='Bearer '+token.removeprefix('Bearer ')
    ws=websocket.create_connection(url,header=headers,timeout=12)
    try:
        ws.send(json.dumps(dict(type='hello',version=1,transport='websocket',audio_params=params)))
        hello=json.loads(ws.recv())
        if hello['type']!='hello': raise ValueError('hello')
        rate=hello.get('audio_params',{}).get('sample_rate',24000)
        if rate not in (8000,12000,16000,24000,48000): raise ValueError('rate')
        ws.settimeout(90)
        return ws,hello.get('session_id',''),rate
    except Exception:
        ws.close()
        raise

def touch():
    try:
        dev=next(p for p in Path('/sys/class/input').glob('event*') if (p/'device/name').read_text().strip()=='j2-touch')
        with open('/dev/input/'+dev.name,'rb',buffering=0) as f:
            x=y=0
            pressed=old=False
            while True:
                _,_,kind,key,val=struct.unpack('<llHHi',f.read(16))
                if kind==3 and key==0: x=val
                if kind==3 and key==1: y=val
                if kind==1 and key==330: pressed=bool(val)
                if kind==0 and key==0 and pressed!=old:
                    events.put('exit' if pressed and x>=440 and y<100 else 'down' if pressed else 'up')
                    old=pressed
    except Exception:
        events.put('exit')

def audio(cmd,rate):
    return sp.Popen([cmd,'-q','-D',env('MIC' if cmd=='arecord' else 'SPEAKER','default'),
                     '-t','raw','-f','S16_LE','-c','1','-r',str(rate)],
                    stdout=sp.PIPE if cmd=='arecord' else None,stdin=sp.PIPE if cmd=='aplay' else None)

def session(ws,sid,rate,show):
    tag=object()
    def reader():
        try:
            while True:
                packet=ws.recv()
                if not packet: break
                events.put((tag,packet))
        except Exception: pass
        events.put((tag,None))
    threading.Thread(target=reader,daemon=True).start()
    enc=encoder(16000,1,2048,None)
    dec=decoder(rate,1,None)
    buf=c.create_string_buffer(12000)
    mic=out=None
    def listen(state):
        ws.send(json.dumps(dict(type='listen',session_id=sid,state=state,mode='manual')))
    try:
        if not enc or not dec: raise RuntimeError('opus')
        show('READY')
        while True:
            if mic:
                pcm=mic.stdout.read(1920)
                if len(pcm)!=1920: raise OSError('mic')
                n=encode(enc,pcm,960,buf,1500)
                if n<=0: raise ValueError('encode')
                ws.send_binary(buf.raw[:n])
            try: e=events.get(block=mic is None)
            except queue.Empty: continue
            if e=='exit': return True
            if e=='down' and not mic and not out:
                mic=audio('arecord',16000)
                listen('start')
                show('LISTENING')
            elif e=='up' and mic:
                mic.terminate()
                mic.wait(timeout=2)
                mic=None
                listen('stop')
                show('DANG NGHI')
            elif isinstance(e,tuple) and e[0] is tag:
                p=e[1]
                if p is None: return False
                if isinstance(p,bytes):
                    n=decode(dec,p,len(p),buf,rate*120//1000,0)
                    if n<0: raise ValueError('decode')
                    if not out:
                        out=audio('aplay',rate)
                        show('SPEAKING')
                    out.stdin.write(buf.raw[:2*n])
                else:
                    msg=json.loads(p)
                    if msg.get('type')=='tts' and msg.get('state')=='stop':
                        if out:
                            out.stdin.close()
                            if out.wait(timeout=10): raise OSError('speaker')
                            out=None
                        show('READY')
                    elif msg.get('type')=='goodbye': return False
    finally:
        for proc in (mic,out):
            if proc and proc.poll() is None:
                proc.kill()
                proc.wait()
        if enc: free_enc(enc)
        if dec: free_dec(dec)

def main():
    face=sp.Popen(['./face'],stdin=sp.PIPE,text=True)
    def show(s):
        print(s,flush=True)
        print(s,file=face.stdin,flush=True)
    threading.Thread(target=touch,daemon=True).start()
    try:
        while True:
            show('DANG KET NOI')
            try:
                link=connect(show)
                if link:
                    try:
                        if session(*link,show): break
                    finally: link[0].close(timeout=1)
            except Exception as exc:
                show('ERROR '+type(exc).__name__)
                time.sleep(3)
            while not events.empty():
                if events.get()=='exit': return
    finally:
        face.stdin.close()
        face.wait()
if __name__=='__main__': main()
