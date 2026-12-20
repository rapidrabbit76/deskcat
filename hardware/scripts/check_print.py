from pathlib import Path
import hashlib
import json
import re
import xml.etree.ElementTree as ET
import zipfile

ROOT = Path(__file__).resolve().parents[1]
PLATES = ['Fused front', 'Rear cover', 'Buttons and rings', 'Low dock - right-angle USB-C',
          'Original dock - straight USB-C', 'Paw dock - USB-C adapter', 'Battery rear - 103450']


def check(path):
    with zipfile.ZipFile(path) as archive:
        assert archive.testzip() is None
        settings = ET.fromstring(archive.read('Metadata/model_settings.config'))
        slices = ET.fromstring(archive.read('Metadata/slice_info.config'))
        profile = json.loads(archive.read('Metadata/project_settings.config'))
        assert profile['printer_settings_id'] == 'Bambu Lab X2D 0.4 nozzle'
        assert profile['layer_height'] == '0.14' and profile['wall_loops'] == '3'
        assert profile['initial_layer_print_height'] == '0.2'
        assert profile['curr_bed_type'] == 'Textured PEI Plate'
        dock = {'Base', 'LeftWedge', 'RightWedge', 'LeftKey', 'RightKey', 'LowPad', 'MidPad', 'HighPad'}
        assert {p.stem for p in (ROOT / 'cad/dock-print').glob('*.stl')} == dock
        buttons = {'Boot', 'Power', 'Reset'}
        paws = {'PawDock', 'LeftRail', 'RightRail', 'Shim1', 'Shim2', 'Shim3'}
        names = [{'Head'}, {'Cover'}, buttons | {s + 'Cap' for s in buttons} | {'RingL', 'RingR'},
                 dock, {'OriginalDock'}, paws, {'BatteryCover', 'BatteryFrame', 'BatteryCap'}]
        assert len(settings.findall('plate')) == len(slices.findall('plate')) == len(PLATES)
        assert len([n for n in archive.namelist() if n.endswith('.gcode')]) == len(PLATES)
        for i, title in enumerate(PLATES, 1):
            plate = settings.findall('plate')[i - 1]
            assert plate.find("metadata[@key='plater_name']").get('value') == title
            info = slices.findall('plate')[i - 1]
            assert {obj.get('name') for obj in info.findall('object')} == names[i-1]
            assert all(obj.get('skipped') == 'false' for obj in info.findall('object'))
            meta = {v.get('key'): v.get('value') for v in info.findall('metadata')}
            assert meta['outside'] == 'false' and int(meta['index']) == i
            assert meta['support_used'] == 'false'
            assert not info.findall('warning'), [v.attrib for v in info.findall('warning')]
            footprint = json.loads(archive.read(f'Metadata/plate_{i}.json'))['bbox_objects']
            contacts = {obj['name'] for obj in footprint if obj['area'] > 0}
            assert names[i-1] <= contacts, f'Missing bed contact: {names[i-1] - contacts}'
            colors = {v.get('color') for v in info.findall('filament') if float(v.get('used_g')) > 0}
            assert colors == {1: {'#FFFFFF', '#000000'}, 3: {'#000000'}}.get(i, {'#FFFFFF'})
            assert len(info.findall('object')) == len(plate.findall('model_instance')) > 0
            file = f'Metadata/plate_{i}.gcode'
            code = archive.read(file)
            assert hashlib.md5(code).hexdigest() == archive.read(file + '.md5').decode().strip().lower()
            assert b'; FEATURE: Outer wall' in code
            assert b'; FEATURE: Support' not in code
            if i == 1:
                layers = code.split(b'; CHANGE_LAYER')[1:]
                black = [n for n, layer in enumerate(layers) if re.search(rb'^T1\b', layer, re.M)]
                assert black == [0, 2] and b'T0 H' in layers[3], 'Unexpected face colour switches'
            print(i, title, len(names[i-1]), 'objects', meta['weight'], 'g', meta['prediction'],
                  'seconds, supports:', meta['support_used'], 'warnings:', [v.attrib for v in info.findall('warning')])


if __name__ == '__main__':
    path = ROOT / 'print' / 'DeskCat.3mf'
    assert list(ROOT.rglob('*.3mf')) == [path], 'Expected one sliced DeskCat.3mf'
    check(path)
