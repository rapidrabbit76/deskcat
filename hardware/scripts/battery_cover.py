# /// script
# requires-python = ">=3.11,<3.14"
# dependencies = ["solidcraft==0.64.0", "numpy", "trimesh", "scipy", "manifold3d"]
# ///
"""Rear battery compartment in assembled coordinates. +Y points out of the back."""
from pathlib import Path
import tempfile
import numpy as np
import solidcraft as sc
import trimesh as tm
from build_dock import CAD, add, box, run
from check_dock import M, clear, solid, sweep

OUT = CAD / 'battery'
PINS = [(x,z) for x in (-23.65,23.65) for z in (12,32)]


def peg(x,z,y,length,r1,r2):
    return M.cylinder(length,r1,r2,48).rotate((90,0,0)).translate((x,y,z))


def build(d):
    assert not d.inspect_design(measure=False, sketches=False)['bodies']
    add('parameters.add', name='Depth', expression='17 mm')
    box('Cap',-30,24,3,60,'Depth',45)
    add('solid.fillet', name='Corner arcs', edges=[[x,30,z] for x in (-30,30) for z in (3,48)],radius=6)
    add('solid.fillet', name='Back roll', edges=[[0,41,48]],radius=2.5)
    box('Cell pocket',-28,23,6.5,56,'Depth-1',38,'cut','Cap')
    add('solid.fillet',name='Inside corners',edges=[[x,29,z] for x in (-28,28) for z in (6.5,44.5)],radius=1.5)
    run(d)
    for depth in (18,17):
        add('parameters.change',name='Depth',value=f'{depth} mm')
        run(d)
        bounds=d.measure(body='Cap')['bodies'][0]['bbox']
        assert np.allclose(bounds['max'],[30,24+depth,48])
    thin=d.cmd.inspect.thickness(min='1 mm')['thinnest']
    print(thin)
    assert thin['thickness']>=1.5
    OUT.mkdir(exist_ok=True)
    with tempfile.TemporaryDirectory(dir=CAD) as tmp:
        path=Path(tmp)/'cap.stl'
        d.cmd.file.export(path=str(path),bodies=['Cap'])
        cap=solid(tm.load(path))
        path=Path(tmp)/'BatteryCap.sc'
        d.cmd.file.save(path=str(path))
        path.replace(OUT/'BatteryCap.solidcraft')
    cover=solid(tm.load(CAD/'solo/dock/Cover.stl'))
    # Capsule slot near J3, through the web only, clear of the four PCB stops.
    ends=[M.cylinder(11,3,3,64).rotate((-90,0,0)).translate((x,15,8.8)) for x in (-15,-7)]
    cover-=M.batch_hull(ends)
    frame=M.cube((60,2.2,45)).translate((-30,24,3))
    frame=frame ^ M.batch_hull([peg(x,z,27,4,6,6) for x in (-24,24) for z in (9,42)])
    frame-=M.cube((42,4,36)).translate((-21,23,7.5))
    frame-=M.cube((16,4,4)).translate((-19,23,5))
    for x,z in PINS:
        cover-=peg(x,z,25,4.6,1.24,1.24)
        frame+=peg(x,z,24.3,2.8,1.14,1.14)+peg(x,z,21.55,.6,1.14,.82)
        for angle in np.arange(3)*2*np.pi/3:
            frame+=peg(x+1.04*np.cos(angle),z+1.04*np.sin(angle),24.12,2.35,.265,.265)
    cap=cap.trim_by_plane((0,1,0),26.2)
    for x in (-17,17):
        for z in (4.75,46.25):
            frame-=peg(x,z,27,4,1.17,1.17)
            cap+=peg(x,z,26.5,1.8,1.09,1.09)+peg(x,z,25.1,.5,1.09,.8)
            for a in np.arange(3)*2*np.pi/3:
                cap+=peg(x+.98*np.cos(a),z+.98*np.sin(a),26.35,1.25,.25,.25)
    for name,part in [('BatteryCover',cover),('BatteryFrame',frame),('BatteryCap',cap)]:
        geom=part.to_mesh()
        mesh=tm.Trimesh(geom.vert_properties[:,:3],geom.tri_verts)
        solid(mesh)
        mesh.export(OUT/f'{name}.stl')


def verify():
    panel, frame, cap = [solid(tm.load(OUT / f'{name}.stl')) for name in ('BatteryCover','BatteryFrame','BatteryCap')]
    pack = M.cube((52,10,34)).translate((-25,27,9.5))
    clear(pack,cap,'protected 103450 battery')
    fit=M()
    for x,z in PINS:
        fit+=peg(x,z,24,3.6,1.32,1.32)
        assert .001 < (panel ^ frame ^ peg(x,z,24,3.6,1.32,1.32)).volume() < .4
    clear(sweep(frame,(0,20,0)),panel-fit,'frame removal outside press ribs')
    for x in (-17,17):
        for z in (4.75,46.25):
            zone=peg(x,z,26.3,2.3,1.25,1.25)
            assert .001 < (frame ^ cap ^ zone).volume() < .4
            fit+=zone
    clear(sweep(cap,(0,20,0)),pack+panel+(frame-fit),'cap removal')
    clear(frame,pack,'pin clearance')
    clear(pack,panel,'pack seating')
    assert pack.min_gap(cap,3) >= .49
    plug = M.cube((8,26,5)).translate((-15,13,6.3))
    clear(plug,panel+frame,'pass connector before inserting pack')
    cable = M.cube((4,17,2)).translate((-15,13,7.25))
    clear(cable,panel+pack+cap+frame,'wire opening')
    lead = M.batch_hull([M.sphere(.65,32).translate((x,30,8)) for x in (-26.3,-13)])
    lead += M.batch_hull([M.sphere(.65,32).translate((-26.3,30,z)) for z in (8,25)])
    clear(lead,panel+pack+cap,'lead along short edge')
    front_side=M.cube((60,16,60)).translate((-30,0,-9))
    clear(solid(tm.load(CAD/'solo/dock/Cover.stl'))-panel,front_side,'PCB posts')
    clear(solid(tm.load(CAD/'solo/fused/SolidFront.stl')),panel+cap,'front')
    for path, dz in [('Dock',0), ('Base',-17), ('PawDock',-17)]:
        dock = solid(tm.load(CAD / 'magnetic' / f'{path}.stl')).translate((0,0,dz))
        clear(dock,sweep(panel+cap+frame,(0,0,18)),path)
        print(path,'cap clearance',round(cap.min_gap(dock,15),2))
    print('pack clearance',pack.min_gap(cap,3),'envelope',cap.bounding_box())


if __name__ == '__main__':
    import sys
    if '--build' in sys.argv:
        with sc.session() as doc:
            build(doc)
    verify()
