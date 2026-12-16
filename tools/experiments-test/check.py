"""Exercise the published command surface using a disposable game project."""
import json
import os
from pathlib import Path
import subprocess
import sys
from tempfile import TemporaryDirectory

here = Path(__file__).resolve().parent
suffix = '.exe' if sys.platform == 'win32' else ''
cli = here.parents[1] / 'target' / 'debug' / ('aionios' + suffix)
adapter = cli.parent / 'examples' / ('bonus' + suffix)

def invoke(*args, ok=True):
    r = subprocess.run([cli,'experiments',*args],cwd=project,capture_output=True,text=True)
    assert len(r.stdout.splitlines()) == 1, (r.returncode,r.stdout,r.stderr)
    out = json.loads(r.stdout)
    assert (r.returncode == 0) == ok and out['ok'] == ok, (args,out,r.stderr)
    return out

with TemporaryDirectory(prefix='aionios-example-') as path:
    project = Path(path)
    manifest = json.loads((here/'aionios.json').read_text())
    target = manifest['modules']['experiments']['targets']['scoring']
    target['adapter'] = [str(adapter)]
    def write():
        (project/'aionios.json').write_text(json.dumps(manifest))
    write()
    assert invoke('list')['targets'][0]['id'] == 'scoring'
    invoke('inspect','scoring',ok=False)
    print('Discovery works without running the adapter.')

    first = invoke('freeze','scoring')
    assert first['variants'] == ['flat','streak']
    assert first['selected'] is None
    invoke('freeze','scoring',ok=False)
    assert invoke('inspect','scoring','streak')['variant']['settings'] == {'step':1}
    assert invoke('run','scoring','streak')['evidence']['score'] == 9
    assert invoke('verify','scoring')['reproduced'] == 2
    comparison = invoke('compare','scoring','reference','streak')
    assert comparison['sameRules'] and comparison['sameFixture'] and comparison['effective'] == 'flat'
    assert comparison['left']['variant']['evidence']['score'] == 5
    assert comparison['right']['variant']['evidence']['score'] == 9
    print('A second game froze, reran and compared non-numeric variants.')

    head = first['head']
    approval = ['--by','Tester','--reason','Combos reward precise timing','--expect',head]
    invoke('promote','scoring','streak',*approval[:-2],ok=False)
    win = invoke('promote','scoring','streak',*approval)
    assert win['selected']=='streak'
    assert win['head'] != head
    invoke('promote','scoring','flat',*approval,ok=False)
    assert invoke('inspect','scoring','production')['variant']['id']=='streak'
    undo=invoke('rollback','scoring',*approval[:-1],win['head'])
    assert undo['selected'] is None and undo['head']!=head
    assert len(invoke('history','scoring')['decisions']) == 2
    invoke('record','scoring','flat','--by','Lee','--note','Feedback from v1')
    target['edition']='v2'
    write()
    newer = invoke('freeze','scoring')
    assert newer['editions']==['v1','v2']
    assert invoke('compare','scoring','v1/streak','production')['left']['variant']['id']=='streak'
    print('Verified selection, stale write refusal, rollback and historical comparison.')

    rec = invoke('record','scoring','streak','--by','Lee','--note','Rings feel better')
    assert rec['selected'] is None
    invoke('export','scoring',rec['evaluation'],'--out','test.json')
    original=(project/'test.json').read_bytes()
    again=invoke('record','scoring','--file','test.json','--by','Lee','--note','Rings feel better')
    assert again['evaluation']==rec['evaluation']
    invoke('record','scoring','--file','test.json','--by','Sky','--note','Prefer flat')
    assert len(invoke('history','scoring')['evaluations'])==3
    invoke('export','scoring',rec['evaluation'],'--out','test.json',ok=False)
    assert original==(project/'test.json').read_bytes()
    bad=json.loads(original)
    bad['book']['slot']=1
    (project/'bad.json').write_text(json.dumps(bad))
    invoke('record','scoring','--file','bad.json','--by','Lee',ok=False)
    print('Portable evaluation, repeat import and safe export passed.')

    # Checking out the game is enough. No notebook import in the new session.
    for extra in [['--only','flat'],['--only'],['--only','streak','--only','streak']]:
        invoke('record','scoring','--by','Lee','--file','test.json',*extra,ok=False)
    chosen=invoke('record','scoring','--by','Lee','--file','test.json','--only','streak','--note','Rings feel better')
    assert chosen['evaluation']==rec['evaluation']
    (project/'test.json').unlink()
    (project/'bad.json').unlink()
    seen = invoke('list')['targets'][0]
    assert seen['players']==['web']
    before = invoke('history','scoring')
    opened = invoke('open','scoring','--prepare')
    assert opened['player']=='web' and opened['evaluations']==2 and not opened['launched']
    assert opened['reproduced']==2 and opened['selected'] is None
    assert opened['head']==newer['head'] and 'Rings' not in json.dumps(opened)
    player=Path(opened['path'])
    assert player.is_absolute() and player.is_relative_to(project.resolve())
    html=player.read_text()
    assert 'Rings feel better' in html and 'Prefer flat' in html and 'Feedback from v1' not in html
    assert invoke('open','scoring','--player','web','--prepare')['path']==str(player)
    if sys.platform in ('linux','darwin'):
        # Capture the platform handoff without opening a window in CI.
        opener=project/('open' if sys.platform=='darwin' else 'xdg-open')
        opener.write_text('#!/bin/sh\nprintf "%s" "$1" > launched.txt\n')
        opener.chmod(0o755)
        old=os.environ['PATH']
        try:
            os.environ['PATH']=str(project)+os.pathsep+old
            invoke('open','scoring','--prepare')
            assert not (project/'launched.txt').exists()
            assert invoke('open','scoring')['launched']
            assert (project/'launched.txt').read_text()==str(player)
        finally:
            os.environ['PATH']=old
    invoke('open','scoring','--player','missing','--prepare',ok=False)
    assert invoke('history','scoring')==before
    # A checkout may change while the player compiles. No stale launch.
    wrapper=project/'check adapter.py'
    wrapper.write_text("""
import sys, json, subprocess
from pathlib import Path
adapter,mode,command=sys.argv[1:4]
if command=='report':
    r=json.loads(subprocess.check_output([adapter,'report']))
    if mode=='drift':
        r['variants'][0]['settings']['step']+=1
    print(json.dumps(r))
elif command=='prepare':
    data=sys.stdin.buffer.read()
    out=json.loads(subprocess.check_output([adapter,'prepare','web'],input=data))
    if mode=='stale': out['session']='old'
    if mode=='missing': out['path']='missing.html'
    if mode=='escape': out['path']=adapter
    if mode=='race':
        entries=list(Path('experiments/scoring/evaluations').glob('*.json'))
        entry=next(f for f in entries if json.loads(f.read_bytes())['identity']['edition']=='v2')
        entry.rename(Path('moved.json'))
        Path('filename.txt').write_text(str(entry))
    print(json.dumps(out))
""")
    for mode,needle in [('stale','stale'),('missing','missing'),('escape','inside'),('race','changed'),('drift',None)]:
        target['adapter']=[sys.executable,str(wrapper),str(adapter),mode]
        write()
        failure=invoke('open','scoring','--prepare',ok=False)
        if mode=='drift':
            assert failure['changes']['settings']==['streak'] and not failure['launched']
        else:
            assert needle in failure['error'], failure
        if mode=='race':
            (project/'moved.json').rename(project/(project/'filename.txt').read_text())
    target['adapter']=[str(adapter)]
    print('Reproduction, current feedback, session and project path are required before launch.')
    del target['players']
    write()
    invoke('open','scoring','--prepare',ok=False)
    assert invoke('verify','scoring')['reproduced']==2
    print('Opening loads only the current edition, preserves decisions and supports headless-only projects.')
