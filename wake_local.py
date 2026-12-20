"""DeskBot opt-in offline detector. Exit 0 only after a positive match."""
import os
from pathlib import Path
import signal
import subprocess
import sys
import time

from musegadget.wakeword import WakeWordDetector

def powered():
    for name in ('usb', 'ac', 'wireless'):
        try:
            if (Path('/sys/class/power_supply') / name / 'online').read_text().strip() == '1':
                return True
        except OSError:
            pass
    return False

def enabled():
    return Path('wake-on-charge').is_file() and (os.getenv('WAKE_ANY_POWER')=='1' or powered())

def main():
    if not enabled():
        return 2
    signal.signal(signal.SIGTERM,lambda *_:sys.exit(2))
    with WakeWordDetector(model_path=None, sensitivity='default') as detector:
        mic=subprocess.Popen(['bin/arecord','-q','-D',os.getenv('MIC','hw:0,1'),
                              '-t','raw','-f','S16_LE','-c','2','-r','16000'],
                             stdout=subprocess.PIPE)
        try:
            deadline=time.monotonic()+3
            for i in range(1_000_000_000):
                data=mic.stdout.read(6400)
                if len(data)!=6400:
                    return 3
                if time.monotonic()>=deadline:
                    if not enabled():
                        return 2
                    deadline=time.monotonic()+3
                if i<4:
                    continue
                # Stereo MTK input, retain left channel only.
                from array import array
                if detector.feed(array('h',data)[::2].tobytes()) and enabled():
                    return 0
        finally:
            mic.terminate()
            try:mic.wait(timeout=1)
            except subprocess.TimeoutExpired:
                mic.kill()
                mic.wait()

if __name__=='__main__':
    sys.exit(main())
