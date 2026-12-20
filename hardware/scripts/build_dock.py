# /// script
# requires-python = ">=3.11,<3.14"
# dependencies = ["solidcraft==0.64.0", "numpy", "trimesh", "scipy"]
# ///
"""Rebuild from the repository root: uv run hardware/scripts/build_dock.py."""
from pathlib import Path
import tempfile

import solidcraft as sc
import trimesh as tm
import numpy as np

CAD = Path(__file__).resolve().parents[1] / 'cad'
X = -.26
steps = []


def add(command, **params):
    steps.append(dict(command=command, params=params))


def box(name, x, y, z, w, d, h, op='new', target=None):
    opts = {'body_name': name} if op == 'new' else {'targets': [target or 'Base']}
    add('solid.box', name=name, corner=[x, y, z], length=w, width=d, height=h,
        operation=op, **opts)


def prism(name, points, z, h, op='new', target=None):
    add('sketch.create', name=name+'Plan', plane='XY', offset=z)
    add('sketch.line', points=points, closed=True, infer=False)
    add('sketch.constraint.fix', entities=[f'l{i+1}' for i in range(len(points))])
    add('sketch.solve')
    add('sketch.finish')
    add('solid.extrude', name=name, distance=h, operation=op,
        **({'targets': [target]} if target else {}))
    if op == 'new':
        add('body.rename', body='Body1' if name.startswith('Left') else 'Body2', name=name)


def run(d):
    result = d.batch(commands=steps, report=True, verbose=False, coalesce_parameters=True)
    for step, r in zip(steps, result['results'], strict=True):
        if step['command'] == 'sketch.solve':
            assert r['dof'] == 0 and r['profiles'] == 1, r
        if step['command'].startswith('solid.'):
            assert r['created_bodies'] or r['changed_bodies'], step
    print(result['completed'], 'steps, bodies:', result['report']['bodies']['after'])
    steps.clear()


def base():
    add('parameters.add', name='Height', expression='18 mm')
    box('Base', -32, -10, '-Height', 64, 46, 'Height-8')
    add('solid.fillet', name='FootRounds', edges=[[x,y,-12] for x in (-32,32) for y in (-10,36)],radius=6)
    box('Cradle', -25,-3,-8,50,30,8,'join')
    box('Seat', -22.35,-.35,-8,44.7,24.7,10,'cut')
    for side, x in [('Left', -26), ('Right',22.35)]:
        box(side+'Relief',x,-.35,-1.1,3.65,24.7,2,'cut')
    prism('RearChannel',[(X+s*(9.5+.1*y),y) for s,y in [(-1,6.27),(1,6.27),(1,38),(-1,38)]],-15.2,17,'cut','Base')
    for side,s in [('Left',-1),('Right',1)]:
        box(side+'Stop', X+min(s*2.5,s*4.2),23.3,-15.2,1.7,2,5,'join')
        box(side+'Keyway', X+(-34 if s<0 else 7),28.65,-13.65,27,2.7,3.3,'cut')


def mechanism():
    for side,s in [('Left',-1),('Right',1)]:
        name=side+'Wedge'
        prism(name,[(X+s*x,y) for x,y in [(6,10.7),(10.57,10.7),(13.7,42),(6,42)]],-15.2,7)
        box(side+'Lip',X+min(s*4.8,s*6),18,-9.35,1.2,24,1.15,'join',name)
        for i,y in enumerate((26,30,34)):
            box(side+f'Index{i}',X+min(s*4,s*15),y-1.35,-13.65,11,2.7,3.3,'cut',name)
        key=side+'Key'
        box(key,X+min(s*7,s*33),28.9,-13.4,26,2.2,2.8)
        box(side+'Grip',X+min(s*33,s*36),27,-13.4,3,6,2.8,'join',key)
    for i,h in enumerate((1.4,1.8,2.2)):
        box(('Low','Mid','High')[i]+'Pad', X-5.2+45*i,6.55,-15.2,10.4,16.5,h)


def build(d):
    assert not d.inspect_design(measure=False, sketches=False)['bodies']
    base()
    run(d)
    mechanism()
    run(d)
    for h in [18,17,17.5,17]:
        add('parameters.change',name='Height',value=f'{h} mm')
        run(d)
        b=d.measure(body='Base')['bodies'][0]['bbox']
        print(b)
        assert np.allclose(b['min'],[-32,-10,-h]) and np.allclose(b['max'],[32,36,0])
    check=d.cmd.inspect.interference()
    assert not check['count'] and not check['truncated'],check
    thin=d.cmd.inspect.thickness(min='1 mm')['thinnest']
    print('thickness',thin)
    assert thin['thickness'] >= .999
    info=d.inspect_design(measure=False, sketches=False)
    assert not [f for f in info['timeline'] if f.get('error')]
    out=CAD/'dock-print'
    out.mkdir(exist_ok=True)
    with tempfile.TemporaryDirectory(dir=CAD) as tmp:
        for body in d.measure()['bodies']:
            name=body['name']
            path=Path(tmp)/(name+'.stl')
            d.cmd.file.export(path=str(path),bodies=[name])
            m=tm.load(path)
            assert m.is_volume and m.body_count==1,name
            if name.endswith('Wedge'):
                m.apply_transform(np.diag([1,-1,-1,1]))
            m.apply_translation([0,0,-m.bounds[0,2]])
            print(name,m.extents.round(3))
            m.export(out/path.name)
        path=Path(tmp)/'LowDock.sc'
        d.cmd.file.save(path=str(path))
        path.replace(CAD/'LowDock.solidcraft')


if __name__=='__main__':
    with sc.session() as doc:
        build(doc)
