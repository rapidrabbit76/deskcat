# /// script
# dependencies = ["numpy", "trimesh", "scipy", "manifold3d"]
# ///
"""Build a multi-plate Bambu project, slice every plate, then publish one file."""
import json
import os
from pathlib import Path
import subprocess
import tempfile
import xml.etree.ElementTree as ET
import zipfile

import numpy as np
import trimesh

from check_print import ROOT, PLATES, check
import dock_magnets

CAD = ROOT / 'cad'
SLICER = os.environ.get('BAMBU_CLI', '/Applications/BambuStudio.app/Contents/MacOS/BambuStudio')


def load(path, turns=0, axis=(1, 0, 0)):
    if path.stem in dock_magnets.SOURCES:
        path = dock_magnets.OUT / path.name
    mesh = trimesh.load_mesh(path)
    if not mesh.is_volume or mesh.body_count != 1:
        raise ValueError(f'Expected one closed body: {path}')
    mesh.apply_transform(trimesh.transformations.rotation_matrix(turns * np.pi / 2, axis))
    return path.stem, mesh


def layout():
    fused = CAD / 'solo/fused'
    face = [load(fused / f'{name}.stl', 1) for name in ('Head', 'Rim', 'EarL', 'EarR')]
    yield 0, 128, 128, face
    yield 1, 128, 128, [load(CAD / 'solo/dock/Cover.stl', -1)]
    for x, name in zip((108, 128, 148), ('Power', 'Boot', 'Reset')):
        yield 2, x, 105, [load(fused / f'{name}.stl')]
        yield 2, x, 125, [load(fused / f'{name}Cap.stl', 2)]
    for x, side, rotation in [(115, 'L', 1), (141, 'R', -1)]:
        yield 2, x, 148, [load(CAD / f'solo/trim/Ring{side}.stl', -rotation, (0, 1, 0))]

    parts = [load(p) for p in sorted((CAD / 'dock-print').glob('*.stl'))]
    if not parts:
        raise ValueError('Missing dock-print STLs')
    x, y, row = 0, 0, 0
    placements = []
    for name, mesh in sorted(parts, key=lambda p: -p[1].extents[1]):
        w, d = mesh.extents[:2]
        if x + w > 180:
            x, y, row = 0, y + row + 12, 0
        if x + w > 180 or y + d > 180:
            raise ValueError(f'Dock plate overflow: {name}')
        placements.append((x, y, name, mesh))
        x += w + 12
        row = max(row, d)
    width = max(x + m.extents[0] for x, _, _, m in placements)
    height = y + row
    for x, y, name, mesh in placements:
        cx = 128 + x + (mesh.extents[0] - width) / 2
        cy = 128 + y + (mesh.extents[1] - height) / 2
        yield 3, cx, cy, [(name, mesh)]
    _, original = load(CAD / 'solo/dock/Dock.stl')
    np.testing.assert_allclose(original.extents, [66, 48, 32.1], atol=0.01)
    yield 4, 128, 128, [('OriginalDock', original)]
    for name, x, y in [('PawDock',128,112), ('LeftRail',88,154), ('RightRail',168,154),
                       ('Shim1',107,154), ('Shim2',128,154), ('Shim3',149,154)]:
        yield 5, x, y, [load(CAD / 'paw-print' / f'{name}.stl')]
    for name, x in [('BatteryCover',54), ('BatteryFrame',128), ('BatteryCap',201)]:
        yield 6, x, 128, [load(CAD / 'battery' / f'{name}.stl', -1)]


def metadata(parent, **pairs):
    for key, value in pairs.items():
        ET.SubElement(parent, 'metadata', key=key, value=str(value))


def check_geometry(path):
    expected = {name: mesh for *_, parts in layout() for name, mesh in parts}
    with zipfile.ZipFile(path) as archive:
        settings = ET.fromstring(archive.read('Metadata/model_settings.config'))
        names = {part.get('id'): part.find("metadata[@key='name']").get('value')
                 for part in settings.iter('part')}
        for file in archive.namelist():
            if not file.startswith('3D/Objects/') or not file.endswith('.model'):
                continue
            for obj in ET.fromstring(archive.read(file)).findall('.//{*}object'):
                name = names[obj.get('id')]
                source = expected.pop(name)
                vertices = np.array([[float(v.get(k)) for k in 'xyz']
                                     for v in obj.findall('.//{*}vertex')])
                faces = np.array([[int(t.get(k)) for k in ('v1', 'v2', 'v3')]
                                  for t in obj.findall('.//{*}triangle')])
                np.testing.assert_array_equal(faces, source.faces, err_msg=name)
                np.testing.assert_allclose(vertices - vertices.mean(0), source.vertices - source.vertices.mean(0),
                                           atol=0.0001, rtol=0, err_msg=name)
    assert not expected, f'Missing meshes: {list(expected)}'


def project(path):
    cfg = json.loads(Path(__file__).with_name('x2d.json').read_text())
    for key in ('wipe_tower_x', 'wipe_tower_y'):
        cfg[key] = [cfg[key][0]] * len(PLATES)
    model = ET.Element('model', unit='millimeter', xmlns='http://schemas.microsoft.com/3dmanufacturing/core/2015/02',
                       **{'xmlns:BambuStudio': 'http://schemas.bambulab.com/package/2021'})
    ET.SubElement(model, 'metadata', name='Application').text = 'BambuStudio-02.09.02.65'
    ET.SubElement(model, 'metadata', name='BambuStudio:3mfVersion').text = '1'
    resources = ET.SubElement(model, 'resources')
    build = ET.SubElement(model, 'build')
    settings = ET.Element('config')
    plates = []
    for i, title in enumerate(PLATES, 1):
        plate = ET.Element('plate')
        metadata(plate, plater_id=i, plater_name=title, locked='false', filament_map_mode='Manual', filament_maps='1 1')
        plates.append(plate)

    pid = 0
    for oid, (index, x, y, parts) in enumerate(layout(), 101):
        obj = ET.SubElement(settings, 'object', id=str(oid))
        metadata(obj, name=parts[0][0], extruder=2 if index == 2 else 1)
        components = ET.Element('components')
        origin = parts[0][1].bounds.mean(axis=0)
        origin[2] = min(m.bounds[0, 2] for _, m in parts)
        for name, mesh in parts:
            pid += 1
            part = ET.SubElement(obj, 'part', id=str(pid), subtype='normal_part')
            metadata(part, name=name, extruder=2 if index == 2 or name in ('Rim', 'EarL', 'EarR') else 1)
            ET.SubElement(components, 'component', objectid=str(pid))
            body = ET.SubElement(resources, 'object', id=str(pid), type='model')
            data = ET.SubElement(body, 'mesh')
            vertices = ET.SubElement(data, 'vertices')
            for a, b, c in mesh.vertices - origin:
                ET.SubElement(vertices, 'vertex', x=f'{a:.9g}', y=f'{b:.9g}', z=f'{c:.9g}')
            triangles = ET.SubElement(data, 'triangles')
            for a, b, c in mesh.faces:
                ET.SubElement(triangles, 'triangle', v1=str(a), v2=str(b), v3=str(c))
        ET.SubElement(resources, 'object', id=str(oid), type='model').append(components)
        columns = int(np.ceil(np.sqrt(len(PLATES))))
        tx, ty = x + 307.2 * (index % columns), y - 307.2 * (index // columns)
        ET.SubElement(build, 'item', objectid=str(oid), transform=f'1 0 0 0 1 0 0 0 1 {tx} {ty} 0', printable='1')
        metadata(ET.SubElement(plates[index], 'model_instance'), object_id=oid, instance_id=0, identify_id=oid + 50)
    settings.extend(plates)
    with zipfile.ZipFile(path, 'w', zipfile.ZIP_DEFLATED) as archive:
        archive.writestr('[Content_Types].xml', '<Types xmlns="http://schemas.openxmlformats.org/package/2006/content-types"><Default Extension="rels" ContentType="application/vnd.openxmlformats-package.relationships+xml"/><Default Extension="model" ContentType="application/vnd.ms-package.3dmanufacturing-3dmodel+xml"/><Default Extension="config" ContentType="application/octet-stream"/></Types>')
        archive.writestr('_rels/.rels', '<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships"><Relationship Target="/3D/3dmodel.model" Id="rel-1" Type="http://schemas.microsoft.com/3dmanufacturing/2013/01/3dmodel"/></Relationships>')
        archive.writestr('3D/3dmodel.model', ET.tostring(model, encoding='utf-8', xml_declaration=True))
        archive.writestr('Metadata/model_settings.config', ET.tostring(settings))
        archive.writestr('Metadata/project_settings.config', json.dumps(cfg))


if __name__ == '__main__':
    dock_magnets.build()
    target = ROOT / 'print/DeskCat.3mf'
    target.parent.mkdir(exist_ok=True)
    with tempfile.TemporaryDirectory(dir=target.parent) as tmp:
        project(Path(tmp) / 'source.3mf')
        subprocess.run([SLICER, '--slice', '0', '--arrange', '0', '--orient', '0',
                        '--outputdir', tmp, '--export-3mf', target.name, str(Path(tmp) / 'source.3mf')],
                       cwd=tmp, check=True)
        sliced = Path(tmp) / target.name
        check(sliced)
        check_geometry(sliced)
        sliced.replace(target)
