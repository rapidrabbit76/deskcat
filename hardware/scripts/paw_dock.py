# /// script
# requires-python = ">=3.11,<3.14"
# dependencies = ["solidcraft==0.64.0", "numpy", "trimesh", "scipy", "manifold3d", "scikit-image"]
# ///
"""Plate 6: open rear cradle and removable adapter keepers."""
from pathlib import Path
import tempfile
import numpy as np
import solidcraft as sc
import trimesh as tm

from build_dock import CAD, X, add, box, run
from check_dock import M, clear, solid, sweep

OUT = CAD / 'paw-print'


def rounded_body():
    from skimage.measure import marching_cubes

    def blend(a,b,r):
        return np.minimum(a,b) - np.maximum(r-np.abs(a-b),0)**2/(4*r)

    # Blend the chest, shoulders and paws before cutting the precision seat.
    step=.25
    origin=np.array([-32.,-29.,-1.])
    x,y,z=np.ogrid[-32:32:step,-29:34:step,-1:21:step]
    x=np.abs(x)
    def oval(dx,dy,dz,w,d,h,p=2):
        return ((abs(dx/w)**p+abs(dy/d)**p+abs(dz/h)**p)**(1/p)-1)*min(w,d,h)

    body=oval(x,y-11,z-4,28.4,19.4,14.4,3.4)
    chest=oval(x,y-1,z-4,17,11,12.3)
    shoulder=oval(x-17,y-1,z-3,10.6,14,13.3,2.3)
    arm=oval(x-16.4,y+10,z-2,7.65,14,8.3,2.5)
    dx=x-16.7
    crease=np.exp(-((abs(dx)-2.45)/.58)**2)*np.clip((-y-17)/6,0,1)
    paw=oval(dx,y+19.4-.9*crease,z-2+.85*crease,8.05,7.6,7.1,2.35)
    form=blend(blend(body,chest,3),blend(shoulder,blend(arm,paw,2.1),3.6),3.4)
    # The shell widens just above the seat. Roll the rim away from that shoulder.
    crown=15.85+1.15*np.exp(-((y+2)/4)**2)*np.exp(-((x-12)/7)**2)
    form=np.maximum(-blend(-form,crown-z,.8),-.5-z)
    vertices,faces,_,_=marching_cubes(form,0,spacing=(step,)*3,allow_degenerate=False)
    skin=tm.Trimesh(vertices+origin,faces,process=False)
    if skin.volume<0:
        skin.invert()
    return solid(skin).simplify(.025).trim_by_plane((0,0,1),0)


def sculpt(mesh):
    blank=M.cube((49,29,17)).translate((-24.5,-2.5,0))
    cradle=rounded_body() - (blank-solid(mesh))
    cradle-=M.cube((18,14,20)).translate((X-9,26.49,1.6))
    cradle-=M.cube((30,14,10)).translate((X-15,26.49,3))
    for side in (-1,1):
        cradle-=M.cube((8,17,5.8)).translate((side*16.5-4,-21,-1))
    result=cradle.to_mesh()
    return tm.Trimesh(result.vert_properties[:,:3],result.tri_verts)


def build(d):
    assert not d.inspect_design(measure=False, sketches=False)['bodies']
    add('parameters.add', name='Height', expression='17 mm')
    box('Base', -24.5, -2.5, '-Height', 49, 29, 'Height')
    box('Seat', -22.35,-.35,-8,44.7,24.7,10,'cut')
    box('Rear opening', X-8,5.6,-15.4,16,24,17,'cut')
    for side, s in [('Left',-1), ('Right',1)]:
        box(side+' relief', -26 if s<0 else 22.35,-.35,-1.1,3.65,24.7,2,'cut')
        box(side+' window', -20.5 if s<0 else 12.5,2,-19,8,20,14,'cut')
        box(side+' slide', X+(-10.9 if s<0 else 7.9),14.8,-11.3,3,13,1.9,'cut')
        box(side+' track', X+(-10.9 if s<0 else 9.1),14.8,-12.8,1.8,13,1.7,'cut')
    run(d)
    for h in (18,17):
        add('parameters.change',name='Height',value=f'{h} mm')
        run(d)
        assert np.isclose(d.measure(body='Base')['bodies'][0]['bbox']['min'][2],-h)
    for side,s in [('Left',-1),('Right',1)]:
        name=side+'Rail'
        box(name,X+(-10.65 if s<0 else 7.8),15.1,-11.05,2.85,13,1.4)
        box(side+' lip',X+(-8 if s<0 else 4.6),15.1,-11.05,3.4,5,1.4,'join',name)
        box(side+' guide',X+(-10.65 if s<0 else 9.35),15.1,-12.55,1.3,13,1.6,'join',name)
        box(side+' pull',X+(-13 if s<0 else 7.8),27,-11.05,5.2,3,1.4,'join',name)
    for i,h in enumerate((1.2,2.4,3.6)):
        box('Shim'+str(i+1),36+16*i,6,-15.4,13,14,h)
    run(d)
    assert not d.cmd.inspect.interference()['count']
    thin=d.cmd.inspect.thickness(min='1 mm')['thinnest']
    print('thinnest',thin)
    assert thin['thickness'] >= .99
    OUT.mkdir(exist_ok=True)
    with tempfile.TemporaryDirectory(dir=CAD) as tmp:
        for body in d.measure()['bodies']:
            name=body['name']
            path=Path(tmp)/('PawDock.stl' if name=='Base' else name+'.stl')
            d.cmd.file.export(path=str(path),bodies=[name])
            mesh=tm.load(path)
            solid(mesh)
            if name.endswith('Rail'):
                mesh.apply_transform(np.diag([1,-1,-1,1]))
            mesh.apply_translation([0,0,-mesh.bounds[0,2]])
            if name=='Base':
                mesh=sculpt(mesh)
                solid(mesh)
            mesh.export(OUT/path.name)
        path=Path(tmp)/'PawDock.sc'
        d.cmd.file.save(path=str(path))
        path.replace(CAD/'PawCradle.solidcraft')


def verify():
    body = tm.load(OUT / 'PawDock.stl').apply_translation([0, 0, -17])
    print('body dimensions',body.extents)
    assert np.allclose(body.extents, [57.9,57.4,17], atol=.3),body.extents
    base = solid(body)
    shells = [solid(tm.load(CAD / 'solo' / f)) for f in ('fused/SolidFront.stl', 'dock/Cover.stl')]
    for shell in shells:
        clear(shell, sweep(base, (0, 0, -18)), 'seat')
        assert (shell.translate((0,0,-.1)) ^ base).volume() > 1
    # The full open channel must also accept an already connected cable.
    gauge = M.cube((15, 52, 6.8)).translate((X-7.5, 5.9, -14.8))
    clear(base, sweep(gauge, (0,0,18)), 'rear clearance')
    fork=M()
    for side in ('Left','Right'):
        rail=tm.load(OUT/f'{side}Rail.stl').apply_transform(np.diag([1,-1,-1,1]))
        fork+=solid(rail.apply_translation([0,0,-9.65]))
    clear(base,sweep(fork,(0,24,0)),'fork insertion')
    assert (base ^ fork.translate((0,0,.5))).volume() > 1
    for shell in shells:
        clear(shell,sweep(fork,(0,24,0)),'rail installation under shell')
    # A thick plug can enter from behind after the keeper lips are in place.
    plug=M.cube((14,28,6.8)).translate((X-7,21,-15.1))
    clear(sweep(plug,(0,0,17)),base,'plug drop without rails')
    clear(sweep(plug,(0,24,0)),base+fork,'rear plug insertion')
    for i,h in enumerate([1.2,2.4,3.6],1):
        shim=tm.load(OUT/f'Shim{i}.stl')
        pad=solid(shim.apply_translation([X-shim.bounds.mean(0)[0],0,-15.4]))
        clear(base,sweep(pad,(0,0,18)),'pad')
        bottom=-15.4+h
        elbow=M.cylinder(11,4,4,64).translate((X,10.07,bottom))
        shoulder=M.cube((12,10,-11.35-bottom)).translate((X-6,12,bottom))
        clear(base+pad,sweep(elbow+shoulder,(0,0,18)),'adapter drop')
        clear(elbow+shoulder,sweep(fork,(0,24,0)),'fork travel')
        for shell in shells:
            clear(shell,sweep(elbow+shoulder+plug,(0,0,-18)),'adapter in housing')
        assert (fork ^ shoulder.translate((0,0,.6))).volume() > 1
        print('Shim', i, 'adapter and rear plug clear')
    print(f'{body.bounds[1,2]+8:.2f} mm maximum seat depth; clear 15 x 6.8 mm rear path')


if __name__ == '__main__':
    import sys
    if '--build' in sys.argv:
        with sc.session() as doc:
            build(doc)
    verify()
