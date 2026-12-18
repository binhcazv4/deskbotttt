import deskbot as d, threading, json, subprocess as sp, tempfile, os
from websockets.sync.server import serve
def server(ws):
    assert ws.request.headers['Protocol-Version']=='1'
    assert json.loads(ws.recv())['audio_params']==d.params
    ws.send('{"type":"hello","session_id":"abc","audio_params":{"sample_rate":24000}}')
    assert json.loads(ws.recv())['state']=='start'
    p=ws.recv()
    assert isinstance(p,bytes)
    assert json.loads(ws.recv())['state']=='stop'
    ws.send('{"type":"tts","state":"start"}')
    ws.send(p)
    ws.send('{"type":"tts","state":"stop"}')
    ws.send('{"type":"goodbye"}')
with tempfile.TemporaryDirectory() as tmp,serve(server,'127.0.0.1',0) as srv:
    threading.Thread(target=srv.serve_forever,daemon=True).start()
    os.environ.update(XIAOZHI_WS='ws://127.0.0.1:'+str(srv.socket.getsockname()[1]),DESKBOT_ID=tmp+'/id',NO_PROXY='127.0.0.1')
    def audio(cmd,rate):
        if cmd=='arecord': return sp.Popen(['yes'],stdout=sp.PIPE)
        return sp.Popen(['cat'],stdin=sp.PIPE,stdout=open(tmp+'/pcm','wb'))
    d.audio=audio
    link=d.connect(print)
    d.events.put('down')
    d.events.put('up')
    d.session(*link,print)
    link[0].close()
    srv.shutdown()
    assert os.stat(tmp+'/pcm').st_size==2880
    print('PASS')
