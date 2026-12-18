import ctypes as c, json, os, sys, uuid, time, queue, threading, struct, signal
import subprocess as sp
from pathlib import Path
from urllib.request import Request, urlopen
import websocket

env=os.getenv
# tên tiến trình 'deskbot' để launcher/shell tìm (pgrep -x)
c.CDLL(None).prctl(15,b'deskbot',0,0,0)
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
                    r=view['rot']
                    lx,ly,w=(959-y,x,960) if r==90 else (y,539-x,960) if r==270 else (x,y,540)
                    events.put('exit' if pressed and lx>=w-100 and ly<100 else 'down' if pressed else 'up')
                    old=pressed
    except Exception:
        events.put('exit')

view={'rot':0}
ACCEL='/sys/class/sensors/accelerometer_sensor/raw_data'

def accel(on):
    for p in Path('/sys/class/input').glob('input*'):
        try:
            if (p/'name').read_text().strip()=='accelerometer_sensor': (p/'enable').write_text('1' if on else '0')
        except OSError: pass

def rotate(show):
    # tự xoay theo gia tốc kế (~512 = 1 g): 0 dọc, 90/270 ngang; nằm phẳng thì giữ nguyên
    flip=env('DESKBOT_ROT_FLIP')=='1'
    seen=None
    while True:
        time.sleep(0.4)
        try: x,y,z=(int(v) for v in open(ACCEL).read().split(',')[:3])
        except (OSError,ValueError): continue
        if abs(y)>abs(x)+120 and abs(y)>250: r=0
        elif abs(x)>abs(y)+120 and abs(x)>250: r=(90 if x>0 else 270) if not flip else (270 if x>0 else 90)
        else: continue
        if r==seen and r!=view['rot']:
            view['rot']=r
            show('@ROT %d'%r)
        seen=r

def keys():
    # Home (gpio_keys) -> chạy nền (SIGSTOP), Back (j2-touchkeys) -> thoát
    def watch(dev):
        try:
            with open('/dev/input/'+dev,'rb',buffering=0) as f:
                while True:
                    _,_,kind,key,val=struct.unpack('<llHHi',f.read(16))
                    if kind==1 and val==1:
                        if key in (102,172): events.put('home')
                        elif key==158: events.put('exit')
        except Exception: pass
    for p in Path('/sys/class/input').glob('event*'):
        try: name=(p/'device/name').read_text().strip()
        except OSError: continue
        if name in ('gpio_keys','j2-touchkeys','mtk-kpd'):
            threading.Thread(target=watch,args=(p.name,),daemon=True).start()

def suspend():
    accel(False)
    os.kill(os.getpid(),signal.SIGSTOP)
    accel(True)
    # tiếp tục: bỏ các chạm/phím cũ trong lúc shell dùng màn hình
    time.sleep(0.3)
    while not events.empty(): events.get()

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
            if e=='home': return 'home'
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
    face=sp.Popen([str(Path(__file__).resolve().parent/'face')],stdin=sp.PIPE,text=True)
    lock=threading.Lock()
    def show(s):
        with lock:
            if not s.startswith('@'): print(s,flush=True)
            try: print(s,file=face.stdin,flush=True)
            except (BrokenPipeError,ValueError): pass
    threading.Thread(target=touch,daemon=True).start()
    keys()
    if env('DESKBOT_ROTATE','1')=='1' and Path(ACCEL).exists():
        accel(True)
        threading.Thread(target=rotate,args=(show,),daemon=True).start()
    try:
        while True:
            show('DANG KET NOI')
            try:
                link=connect(show)
                if link:
                    try: r=session(*link,show)
                    finally: link[0].close(timeout=1)
                    if r is True: break
                    if r=='home': suspend(); continue
            except Exception as exc:
                show('ERROR '+type(exc).__name__)
                time.sleep(3)
            while not events.empty():
                e=events.get()
                if e=='exit': return
                if e=='home': suspend()
    finally:
        accel(False)
        face.stdin.close()
        face.wait()
if __name__=='__main__':
    # TERM (j2-deskbot --quit, Recent) chạy qua finally: tắt cảm biến, đóng face
    signal.signal(signal.SIGTERM,lambda *a: sys.exit(0))
    main()
