# /// script
# requires-python = ">=3.11,<3.14"
# dependencies = ["numpy", "trimesh", "scipy", "manifold3d"]
# ///
"""Add the common magnetic interface to the assembled-coordinate source meshes."""
import numpy as np
import trimesh as tm
from check_dock import CAD, M, clear, solid, sweep

OUT = CAD / 'magnetic'
CENTERS = [(-15.65, 6), (15.65, 6)]
FACE = -8
DEPTH = 2.1
RADIUS = 4.15
SOURCES = {'Head': ('solo/fused/Head',0), 'Base': ('dock-print/Base',-17),
           'Dock': ('solo/dock/Dock',0), 'PawDock': ('paw-print/PawDock',-17)}


def cylinder(x,y,z,h,r):
    return M.cylinder(h,r,r,128).translate([x,y,z])


def modify(name, part):
    for x,y in CENTERS:
        if name == 'Head':
            # Restore a flat rim where the original lower corner curves away.
            part += cylinder(x,y,FACE,1.4,5.1)
        if name == 'PawDock':
            part += cylinder(x,y,-17,9,5.3)
        start = FACE if name == 'Head' else FACE-3.3
        stock = cylinder(x,y,start,3.3,5.05)
        assert (stock-part).volume() < .001, (name,x,(stock-part).volume())
        mouth = FACE-.5 if name == 'Head' else FACE-DEPTH
        part -= cylinder(x,y,mouth,DEPTH+.5,RADIUS)
    return part


def verify(name, part):
    sign = 1 if name == 'Head' else -1
    for x,y in CENTERS:
        hits=part.ray_cast((x,y,FACE),(x,y,FACE+sign*4))
        assert abs(hits[0].position[2] - FACE - sign*DEPTH)<.001
        start=np.array([x,y,FACE+sign])
        for a in np.arange(32)*np.pi/16:
            hit=part.ray_cast(start,start+6*np.array([np.cos(a),np.sin(a),0]))[0]
            assert abs(np.linalg.norm(hit.position-start)-RADIUS)<.005
        magnet=cylinder(x,y,FACE+(.1 if sign>0 else -DEPTH),2,4)
        clear(part,magnet,name)
    print(name, '2 x diameter 8.30, depth 2.10 mm')


def build():
    OUT.mkdir(exist_ok=True)
    parts={}
    for name,(source,dz) in SOURCES.items():
        src=tm.load(CAD/(source+'.stl')).apply_translation((0,0,dz))
        result=modify(name,solid(src)).to_mesh()
        mesh=tm.Trimesh(result.vert_properties[:,:3],result.tri_verts)
        mesh.apply_translation((0,0,-dz)).export(OUT/(name+'.stl'))
        parts[name]=solid(tm.load(OUT/(name+'.stl')).apply_translation((0,0,dz)))
        verify(name,parts[name])
    for name in ('Base','Dock','PawDock'):
        clear(parts['Head'],sweep(parts[name],(0,0,-12)),name+' seating')
        assert (parts['Head'].translate((0,0,-.1)) ^ parts[name]).volume()>1
    clear(parts['Head'],solid(tm.load(CAD/'solo/dock/Cover.stl')),'cover')


if __name__ == '__main__':
    build()
