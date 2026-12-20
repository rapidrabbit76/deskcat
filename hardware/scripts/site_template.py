# /// script
# dependencies = ["numpy", "trimesh", "scipy", "manifold3d"]
# ///
"""Create the public configurator kit from print geometry, without user project data."""
import json
from pathlib import Path
import tempfile
import zipfile
import export_print as export

assets = export.ROOT.parent / 'site/assets'
profiles = Path('/Applications/BambuStudio.app/Contents/Resources/profiles/BBL/filament')


def filament(name):
    data = json.loads((profiles / (name + '.json')).read_text())
    return (filament(data['inherits']) if 'inherits' in data else {}) | data


def kit():
    for plate,x,y,parts in original():
        if plate in (0,1,2,5):
            yield min(plate,3),x,y,parts


original = export.layout
export.layout = kit
export.PLATES = ['Face', 'Back', 'Buttons and rings', 'Paw dock']
with tempfile.TemporaryDirectory() as tmp:
    path = Path(tmp)/'source.3mf'
    export.project(path)
    with zipfile.ZipFile(path) as z:
        files = {k:z.read(k) for k in z.namelist()}
    config = json.loads(files.pop('Metadata/project_settings.config'))
    with zipfile.ZipFile(assets/'kit.zip','w',zipfile.ZIP_DEFLATED) as z:
        for key, data in files.items():
            z.writestr(key,data)
    for key, name in [('basic','PLA Basic'),('matte','PLA Matte'),('petg','PETG HF')]:
        material = filament('Bambu '+name+' @BBL X2D 0.4 nozzle')
        cfg = config.copy()
        for k,v in material.items():
            if k in cfg and isinstance(v,list) and isinstance(cfg[k],list):
                cfg[k] = v * (12 if len(v)==1 and len(cfg[k]) in (6,12) else 2)
        cfg.update(filament_settings_id=[material['name']]*2,filament_ids=[material['filament_id']]*2,
                   default_filament_profile=[material['name']],filament_colour_type=['0','0'])
        (assets/(key+'.json')).write_text(json.dumps(cfg,separators=(',',':')))
