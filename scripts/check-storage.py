"""Exercise the SQL in songs.rs against a disposable legacy library without compiling Rust."""
import json
import pathlib
import re
import sqlite3
import tempfile

source = (pathlib.Path(__file__).resolve().parents[1] / 'src/songs.rs').read_text()
statements = re.findall(r'"((?:SELECT|ALTER|CREATE|INSERT|UPDATE)[^"]+)"', source)

def sql(prefix):
    found = [value for value in statements if value.startswith(prefix)]
    assert len(found) == 1, (prefix, found)
    return found[0]

with tempfile.TemporaryDirectory() as directory:
    db = pathlib.Path(directory) / 'temporary.db'
    conn = sqlite3.connect(db)
    conn.execute(sql('CREATE TABLE IF NOT EXISTS songs'))
    old = '[{"label":"Verso","text":"Texto original"}]'
    conn.execute("INSERT INTO songs VALUES(1,'Prueba','Artista','Texto original',?)", (old,))
    for _ in range(2):
        conn.execute(sql('CREATE TABLE IF NOT EXISTS workspace_settings'))
        if not conn.execute(sql('SELECT EXISTS')).fetchone()[0]:
            conn.execute(sql('ALTER TABLE songs'))
    assert conn.execute(sql('SELECT id,title')).fetchone()[4:] == (old,'{}')
    info = json.dumps({'favorite': True, 'folder': 'Navidad'})
    conn.execute(sql('INSERT INTO songs'), ('Nuevo','','Texto',old,info))
    conn.execute(sql('UPDATE songs SET title'), ('Editado','','Texto',old,info,2))
    info = json.dumps({'tags':['Pascua','Apertura'],'uses':1})
    conn.execute(sql('UPDATE songs SET info'), (info,2))
    assert conn.execute("SELECT title,slides,info FROM songs WHERE id=2").fetchone() == ('Editado',old,info)
    records = {'screens': {'stage_on':True, 'house':None}, 'services': {'active':0,'items':[{'name':'Domingo','entries':[{'Song':2}]}]}, 'draft': {'slides':json.loads(old)}, 'theme':{'size':64}}
    for key, value in records.items():
        conn.execute(sql('INSERT OR REPLACE INTO workspace_settings'), (key, json.dumps(value)))
    conn.commit()
    conn.close()
    conn = sqlite3.connect(db)
    assert conn.execute('PRAGMA integrity_check').fetchone()[0] == 'ok'
    rows = conn.execute(sql('SELECT id,title')).fetchall()
    assert len(rows) == 2 and rows[0][1] == 'Editado' and rows[0][5] == info and rows[1][4] == old
    for key,value in records.items():
        assert json.loads(conn.execute(sql('SELECT value FROM workspace_settings'), (key,)).fetchone()[0]) == value
    conn.close()
    print('SQLite OK · migración repetible, datos originales y ajustes al reabrir')
