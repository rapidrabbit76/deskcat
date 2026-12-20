# /// script
# requires-python = ">=3.11,<3.14"
# dependencies = ["numpy", "trimesh", "scipy", "manifold3d", "pillow"]
# ///
"""Check the print meshes in the original Fused coordinate frame."""
from pathlib import Path
import sys
import os

try:
    import trimesh as tm
    import numpy as np
    import manifold3d as mf
except ImportError:
    os.execvp('uv', ['uv', 'run', '--script', __file__, *sys.argv[1:]])

ROOT = Path(__file__).resolve().parents[1]
OLD = ROOT / 'cad/solo'


def dimensions(mesh):
    height, depth = mesh.extents[2], mesh.bounds[1, 2] + 8
    print(f'height {height:.2f}, seating depth {depth:.2f} mm')
    assert height <= 18.001 and depth >= 7.999


CAD = ROOT / 'cad'
X = -.26
M = mf.Manifold


def solid(mesh):
    assert mesh.is_volume and mesh.body_count == 1
    shape = M(mf.Mesh(mesh.vertices.astype('f'), mesh.faces.astype('uint32')))
    assert shape.status() == mf.Error.NoError
    return shape


def clear(a, b, name):
    volume = (a ^ b).volume()
    assert volume < .0001, (name, volume)


def sweep(shape, delta):
    # Dilate by a thin line segment to include every position between endpoints.
    v = np.array(delta)
    return shape.minkowski_sum(M.cube(abs(v)+1e-7).translate(np.minimum(v,0)))


def load():
    parts = {}
    for path in (CAD/'dock-print').glob('*.stl'):
        m = tm.load(path)
        assert abs(m.bounds[0,2]) < 1e-5
        name = path.stem
        if name.endswith('Wedge'):
            m.apply_transform(np.diag([1,-1,-1,1]))
            m.apply_translation([0,0,-8.2])
        elif name.endswith('Pad'):
            m.apply_translation([X-m.bounds.mean(0)[0],0,-15.2])
        elif name.endswith('Key'):
            m.apply_translation([0,0,-13.4])
        else:
            assert name == 'Base'
            m.apply_translation([0,0,-17])
            dimensions(m)
        parts[name] = solid(m)
    return parts


def plug(width, bottom):
    def block(w,y0,y1,z0,z1):
        return M.cube((w,y1-y0,z1-z0)).translate((X-w/2,y0,z0))
    elbow = block(width,6.27,23.1,bottom,-9.55)
    neck = block(width,6.27,13.87,-9.55,-2)
    tip = block(8.4,8.77,11.37,-2,4.58)
    wire = M.cylinder(40,1.6,1.6,48).rotate((-90,0,0)).translate((X,23,-11.3))
    return elbow+neck+tip+wire


def verify():
    parts = load()
    base = parts['Base']
    shells = [solid(tm.load(CAD/'solo'/p)) for p in ('fused/SolidFront.stl','dock/Cover.stl')]
    travel = sweep(base,(0,0,-13))
    for shell in shells:
        assert (shell.translate((0,0,-.1)) ^ base).volume() > 1
        clear(shell,travel,'seating')
    for j,pad_name in enumerate(('LowPad','MidPad','HighPad')):
        pad = parts[pad_name]
        clear(sweep(pad,(0,0,17)),base,'pad drop')
        for i,width in enumerate((11.2,12,12.8)):
            p = plug(width,-13.8+.4*j)
            clear(sweep(p,(0,0,17)),base+pad,'vertical plug placement')
            for shell in shells:
                clear(shell,sweep(p,(0,0,-13)),'plug in case')
            fixed = base+pad+p
            for side,s in [('Left',-1),('Right',1)]:
                dy = (i-1)*4
                jaw = parts[side+'Wedge'].translate((s*.1*dy,dy,0))
                key = parts[side+'Key']
                # Pull straight back: the channel widens monotonically.
                path = sweep(jaw,(0,35,0))
                clear(path,fixed,'jaw slide')
                for shell in shells:
                    clear(path,shell,'jaw under shell')
                clear(sweep(key,(s*30,0,0)),fixed+jaw,'key slide')
                assert (jaw.translate((0,1,0)) ^ key).volume() > 1
                assert (jaw.translate((0,0,1)) ^ key).volume() > 1
                assert (p.translate((0,0,.6)) ^ jaw).volume() > .1
                assert (p.translate((s*.3,0,0)) ^ jaw).volume() > .1
                fixed += jaw+key
            for delta in [(0,0,-.1),(0,.4,0),(0,-.2,0)]:
                assert (p.translate(delta) ^ (base+pad)).volume() > .1
            print(width,pad_name,'clear, retained')


def preview():
    from PIL import Image, ImageDraw, ImageFont
    image = Image.new('RGB',(1440,1050),'#f5f6f7')
    draw = ImageDraw.Draw(image)
    font = ImageFont.truetype('/System/Library/Fonts/Helvetica.ttc',32)
    small = ImageFont.truetype('/System/Library/Fonts/Helvetica.ttc',24)
    for cx,base,h,label in [(360,tm.load(OLD/'dock/Dock.stl'),35.6,'Original'),
                          (1080,tm.load(CAD/'dock-print/Base.stl').apply_translation([0,0,-17]),17,'Low Dock')]:
        draw.text((cx,54),label,font=font,fill='#182d44',anchor='mm')
        draw.text((cx,985),f'{base.extents[2]:.1f} mm high   /   {base.bounds[1,2]+8:.1f} mm seat',
                  font=small,fill='#182d44',anchor='mm')
        for m,color in [(tm.load(CAD/'solo/fused/Head.stl'),'#b1c1ce'),
                        *[(tm.load(CAD/f'solo/fused/{n}.stl'),'#253246') for n in ('EarL','EarR','Rim')],
                        (base,'#238578')]:
            points=m.vertices[:,[0,2]]*[9,-9]+[cx,940-9*h]
            for face in m.faces[m.face_normals[:,1]<-1e-6]:
                draw.polygon([tuple(p) for p in points[face]],fill=color)
    draw.line((30,941,1410,941),fill='#9dafbf',width=2)
    image.save(ROOT/'preview/dock.png')


if __name__ == '__main__':
    if '--old' in sys.argv:
        dimensions(tm.load(OLD / 'dock/Dock.stl'))
    elif '--preview' in sys.argv:
        preview()
    else:
        verify()
