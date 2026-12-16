"""Exercise the published command surface using a disposable game project."""
import json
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
    assert len(invoke('history','scoring')['evaluations'])==2
    invoke('export','scoring',rec['evaluation'],'--out','test.json',ok=False)
    assert original==(project/'test.json').read_bytes()
    bad=json.loads(original)
    bad['book']['slot']=1
    (project/'bad.json').write_text(json.dumps(bad))
    invoke('record','scoring','--file','bad.json','--by','Lee',ok=False)
    print('Portable evaluation, repeat import and safe export passed.')
