"""Verify uncropped frames and report preview cadence in the development worker."""
import json
import os
from pathlib import Path
import subprocess
import tempfile
import threading
import time

root = Path(__file__).resolve().parents[1]
ffmpeg = os.getenv('LUMINA_FFMPEG') or next((root/'target/lumina-tools/imageio_ffmpeg/binaries').glob('ffmpeg-win*' if os.name=='nt' else 'ffmpeg-macos*'), 'ffmpeg')
worker = root / 'target/debug' / ('adora.exe' if os.name == 'nt' else 'adora')


def pattern(path, width, height):
    # White border on every edge, including the top and bottom of a portrait.
    source = f'testsrc2=s={width}x{height}:r=30,drawbox=x=0:y=0:w=iw:h=ih:color=white:t=24'
    subprocess.run([ffmpeg, '-v','error','-f','lavfi','-i', source, '-t','3','-an','-c:v','libx264','-f','mp4',str(path)],check=True,timeout=30)


def verify(pixels, width, height):
    def bright(x,y):
        index = 4 * (y*320+x)
        return min(pixels[index:index+3]) > 205
    scale = min(320/width,180/height)
    x,y = round((320-width*scale)/2)+1,round((180-height*scale)/2)+1
    for point in [(x,90),(319-x,90),(160,y),(160,179-y)]:
        assert bright(*point), (width,height,point)
    if x>2:
        assert not bright(0,90)
    if y>2:
        assert not bright(160,0)


def check():
    route = dict(role='House',preview=True,hd=False,display=None)
    with tempfile.TemporaryDirectory() as folder:
        clips = [(Path(folder)/f'{w}x{h}.video',w,h) for w,h in [(640,360),(360,640),(800,336)]]
        for clip,w,h in clips:
            pattern(clip,w,h)
        child = subprocess.Popen([worker,'--output',json.dumps(route)], stdin=subprocess.PIPE,stdout=subprocess.PIPE)
        deadline=threading.Timer(50,child.kill)
        deadline.start()
        try:
            for seq,(clip,w,h) in enumerate(clips,1):
                scene=dict(text='',hidden=False,black=False,volume=0,paused=False,background=None,photo=str(clip),audio=False,token=seq)
                child.stdin.write((json.dumps(dict(seq=seq,scene=scene))+'\n').encode())
                child.stdin.flush()
                times=[]
                last=0
                while True:
                    data=json.loads(child.stdout.readline())
                    height=data['preview_height']
                    pixels=child.stdout.read(320*height*4)
                    if data['seq']!=seq:
                        continue
                    assert not data['missing']
                    if pixels:
                        assert height==180 and len(pixels)==320*180*4
                        assert data['video_frames']>last
                        last=data['video_frames']
                        verify(pixels,w,h)
                        times.append(time.monotonic())
                    if data['ended']:
                        break
                assert len(times)>1 and data['video_frames']==90
                gaps=sorted((b-a)*1000 for a,b in zip(times,times[1:]))
                rate=(len(times)-1)/(times[-1]-times[0])
                print(f'{w}x{h} · bordes OK · {len(times)}/90 vistas · {rate:.1f} fps recibidos · p95 {gaps[int(len(gaps)*0.95)]:.1f} ms',flush=True)
        finally:
            child.stdin.close()
            try:
                child.wait(timeout=10)
            finally:
                deadline.cancel()


if __name__ == '__main__':
    check()
