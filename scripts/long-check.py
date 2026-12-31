"""Imitates church services for hours and watches the memory. Development only, macOS.

python3 scripts/long-check.py HOURS DATA_COPY RESULTS_FOLDER
DATA_COPY must be a copy of a library, never the real one. The sound stays off.
"""
import csv, json, os, pathlib, random, re, shutil, sqlite3, subprocess, sys, time

hours, data, out = float(sys.argv[1]), pathlib.Path(sys.argv[2]), pathlib.Path(sys.argv[3])
root = pathlib.Path(__file__).resolve().parent.parent
out.mkdir(parents=True, exist_ok=True)
shutil.copy(root / "target/debug/adora", out / "adora-larga")
cmds, log = out / "ordenes.txt", out / "app.log"
cmds.write_text("")
db = sqlite3.connect(data / "lumina.sqlite3")
db.execute("delete from workspace_settings where name='screens'")
db.commit()
songs = db.execute("select count(*) from songs").fetchone()[0]
files = db.execute("select hash,name,(select duration from videos v where v.hash=p.hash) from pictures p order by folder,name collate nocase").fetchall()
db.close()
videos = [i for i, f in enumerate(files) if f[2]]
photos = [i for i, f in enumerate(files) if not f[2]]
random.seed(7)

def sh(*a):
    try: return subprocess.run(a, capture_output=True, text=True, timeout=20).stdout
    except subprocess.TimeoutExpired: return ""

env = dict(os.environ, LUMINA_DATA=str(data), LUMINA_REVIEW=str(cmds),
           LUMINA_FFMPEG=str(root / "target/lumina-tools/imageio_ffmpeg/binaries/ffmpeg-macos-aarch64-v7.1"))
app = subprocess.Popen([str(out / "adora-larga")], env=env, stdout=open(log, "w"), stderr=subprocess.STDOUT)
awake = subprocess.Popen(["caffeinate", "-dims", "-w", str(app.pid)])
start, end = time.time(), time.time() + hours * 3600
sent, trouble, reason = 0, [], "completada"
table = open(out / "memoria.csv", "w", newline="")
rows = csv.writer(table)
rows.writerow(["minuto", "momento", "ventana_mb", "proyeccion_mb", "ffmpeg_mb", "total_mb", "procesos", "cpu_s", "ordenes", "libre_pct", "bateria", "atraso"])

class Stop(Exception): pass

def family():
    kids, info = {}, {}
    for line in sh("ps", "-axo", "pid=,ppid=,time=,command=").splitlines():
        v = line.split(None, 3)
        if len(v) == 4:
            kids.setdefault(int(v[1]), []).append(int(v[0])); info[int(v[0])] = (v[2], v[3])
    todo, seen = [app.pid], []
    while todo:
        p = todo.pop(); seen.append(p); todo += kids.get(p, [])
    return [(p, *info.get(p, ("0:00", ""))) for p in seen]

def footprint(pid):
    m = re.search(r"[Ff]ootprint: *([\d.]+) ([KMG])B", sh("footprint", "-p", str(pid)))
    return float(m[1]) * {"K": 1 / 1024, "M": 1, "G": 1024}[m[2]] if m else 0

def seconds(t):
    s = 0
    for v in t.replace("-", ":").split(":"): s = s * 60 + float(v)
    return s

def sample(moment):
    size, cpu, all_ = {"v": 0, "p": 0, "f": 0}, 0, family()
    for pid, t, command in all_:
        kind = "v" if pid == app.pid else "f" if "ffmpeg" in command.split(" -")[0] else "p"
        size[kind] += footprint(pid); cpu += seconds(t)
    total = sum(size.values())
    free = re.search(r"free percentage: (\d+)", sh("memory_pressure", "-Q"))
    power = sh("pmset", "-g", "batt"); level = int((re.search(r"(\d+)%", power) or [0, "100"])[1])
    last = re.findall(r"salida Some\(\((\d+), (\d+)\)\)", log.read_text(errors="replace")[-4000:])
    lag = int(last[-1][0]) - int(last[-1][1]) if last else ""
    rows.writerow([round((time.time() - start) / 60, 1), moment, *(round(size[k]) for k in "vpf"), round(total), len(all_), round(cpu), sent, free[1] if free else "", level, lag])
    table.flush()
    if total > 4000: raise Stop("la memoria pasó de 4 GB")
    if "Battery Power" in power and level <= 25: raise Stop("batería al 25 %")
    if shutil.disk_usage(out).free < 5e9: raise Stop("poco disco libre")

def do(line, wait):
    global sent
    if app.poll() is not None: raise Stop(f"la app se cerró con código {app.returncode}")
    if time.time() > end: raise Stop("completada")
    with open(cmds, "a") as f: f.write(line + "\n")
    sent += 1
    time.sleep(wait)

def front():
    # Covered windows are not drawn. Never takes the focus from someone at the computer.
    idle = re.search(r'"HIDIdleTime" = (\d+)', sh("ioreg", "-c", "IOHIDSystem", "-d", "4"))
    if idle and int(idle[1]) / 1e9 > 240:
        sh("osascript", "-e", f'tell application "System Events" to set frontmost of (first process whose unix id is {app.pid}) to true')

try:
    time.sleep(5); sample("abierta"); do("mute", 1)
    turn = 0
    while True:
        turn += 1
        front()
        do("songs", 1)
        for _ in range(4):
            do(f"open {random.randrange(songs)}", 1); do("select 0", 1); do("project", 3)
            do(random.choice([f"scene {random.randrange(12)}", f"back {random.choice(videos)}", f"back {random.choice(photos)}"]), 4)
            for _ in range(8): do("step 0", 3.5)
            sample("canto")
        do("bible", 1)
        for v in random.sample(range(12), 5): do(f"verse {v}", 4)
        sample("biblia")
        do("media", 1)
        do(f"file {random.choice(videos)}", 1); do("show", 20); sample("video")
        do(f"file {random.choice(photos)}", 1); do("show", 5)
        do("show-logo", 5); do("hide-logo", 2); do("black", 2); do("black", 2); do("freeze", 2); do("freeze", 2)
        # The same moment every time, to compare one turn with the next.
        do("songs", 1); do("open 0", 1); do("select 0", 1); do("scene 0", 1); do("project", 12); sample("igual")
        if turn % 10 == 0: do("close", 8); sample("cerrada")
except Stop as e: reason = str(e)
except KeyboardInterrupt: reason = "interrumpida"
except Exception as e: reason = f"fallo de la prueba: {e!r}"
code = app.poll()
if code is None: app.terminate()
text = log.read_text(errors="replace")
notices = {}
for n in re.findall(r"aviso «([^»]+)", text): notices[n] = notices.get(n, 0) + 1
json.dump({"motivo": reason, "horas": round((time.time() - start) / 3600, 2), "ordenes": sent, "vueltas": turn if "turn" in globals() else 0,
           "codigo": code, "avisos": notices, "panico": re.findall(r".*panicked.*", text)[:5]}, open(out / "resumen.json", "w"), ensure_ascii=False, indent=1)
