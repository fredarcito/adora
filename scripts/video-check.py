"""Exercise the real wgpu worker with a local, silent color chart."""
import json, pathlib, subprocess, time, tempfile, os, threading
root=pathlib.Path(__file__).resolve().parents[1]
ffmpeg=os.environ.get('LUMINA_FFMPEG') or next((root/'target/lumina-tools/imageio_ffmpeg/binaries').glob('ffmpeg-win*' if os.name=='nt' else 'ffmpeg-macos*'), 'ffmpeg')
with tempfile.TemporaryDirectory() as d:
    clip=pathlib.Path(d)/'pattern.video'
    subprocess.run([ffmpeg,'-v','error','-f','lavfi','-i','testsrc2=size=640x360:rate=30','-f','lavfi','-i','anullsrc=r=48000:cl=stereo','-t','2','-c:v','libx264','-c:a','aac','-f','mp4',clip],check=True,timeout=30)
    child=subprocess.Popen([os.environ.get('LUMINA_BIN',root/'target/debug'/('adora.exe' if os.name=='nt' else 'adora')),'--output'],stdin=subprocess.PIPE,stdout=subprocess.PIPE,text=True)
    deadline=threading.Timer(30,child.kill)
    deadline.start()
    try:
        scene=dict(text='Proyección',hidden=False,black=False,volume=0,paused=False,background=None,photo=str(clip),audio=True,token=1)
        def send(seq,**updates):
            scene.update(updates)
            child.stdin.write(json.dumps(dict(seq=seq,scene=scene))+'\n')
            child.stdin.flush()
        def read(seq,predicate=lambda f:True):
            while True:
                data=json.loads(child.stdout.readline())
                if data['seq']==seq:
                    assert not data['missing'],data
                    if predicate(data): return data
        send(1)
        first=read(1,lambda f:f['video_frames']>=15)
        print('Audio device unavailable:',first['audio_error'])
        send(2,paused=True)
        held=read(2)['video_frames']
        time.sleep(.4)
        send(3,black=True)
        assert read(3)['video_frames']==held
        send(4,black=False,paused=False)
        end=read(4,lambda f:f['ended'])
        assert end['video_frames']==60,end
        send(5,background=str(clip),photo=None,audio=False)
        initial=read(5)
        time.sleep(.7)
        send(6,text='Siguiente versículo')
        step=read(6)
        print("Cuadros de fondo a 700 ms",step["video_frames"])
        assert step['video_frames']>initial['video_frames'],step
        assert step['video_frames']>=15
        # Background-only playback reports frames on scene updates.
        for seq in range(62,122):
            time.sleep(.2)
            send(seq,text='Coro')
            looped=read(seq)
            assert looped['video_frames']>=step['video_frames'],looped
            step=looped
            if looped['video_frames']>65 or looped['ended']: break
        assert looped['video_frames']>65,looped
        assert not looped['ended'] and not looped['audio_error'], looped
        send(122,text='Juan 4:1',section='Biblia')
        assert read(122)['video_frames']>=looped['video_frames']
        print('Fondo en bucle y continuidad al cambiar de texto OK')
        send(7,photo=str(clip),audio=True,token=2,offset_ms=1000,paused=True)
        assert read(7)['video_frames']==1
        time.sleep(.3)
        send(8,volume=30)
        assert read(8)['video_frames']==1
        send(9,paused=False,volume=0)
        assert read(9,lambda f:f['ended'])['video_frames']==30
        # Warm one decoder for a repeat, then change the token without changing path.
        send(10,token=3,paused=False,offset_ms=0,upcoming=str(clip))
        read(10,lambda f:f['video_frames']>=15)
        send(11,token=4,upcoming=None)
        warm=read(11)
        assert warm['preloaded'] and warm['video_frames']==1,warm
        print('Precarga y repetición verificadas')
        print('Video OK: 60 cuadros, pausa, reanudación, fondo continuo y salto en pausa')
    finally:
        child.stdin.close()
        try:
            child.wait(timeout=10)
        finally:
            deadline.cancel()
            if child.poll() is None:
                child.kill()
                child.wait()
