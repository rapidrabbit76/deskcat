# Print and assemble DeskCat

English | [한국어](README.ko.md)

Open [DeskCat.3mf](print/DeskCat.3mf) in Bambu Studio with **Open as project**. The saved project uses black and green PLA, a 0.20 mm first layer, and 0.08 mm layers after that. Slice it before you print.

Plate 1 holds the front, the paw dock base, and the battery back, frame, and cover. Plate 3 holds the buttons and rings, and plate 6 holds the paw dock rails and shims. Plate 7 is empty. The standard back on plate 2 and the docks on plates 4 and 5 are optional.

## Default layout of the regeneration script

The table, the preview, and the estimates below describe the separate 0.14 mm layout that `export_print.py` generates. To keep the combined plate 1 of the saved project, copy the project before you regenerate it.

| Plate | Name | Parts | PLA Basic |
|---|---|---|---|
| 1 | Fused front | Front with the built-in screen bezel and inner ears | White + black |
| 2 | Rear cover | Back | White |
| 3 | Buttons and rings | 3 buttons, 3 caps, and 2 side rings | Black |
| 4 | Low dock - right-angle USB-C | Low dock and locks for a right-angle cable | White |
| 5 | Original dock - straight USB-C | Original dock for a straight cable, 32.1 mm tall | White |
| 6 | Paw dock - USB-C adapter | Paw dock for a right-angle adapter and a separate cable, 17 mm tall | White |
| 7 | Battery rear - 103450 | Back for the existing wiring, connecting frame, and battery cover | White |

![Sliced preview of each plate](preview/plates.png)

The estimates are 20.03 g and 44 min 34 s for plate 4, 21.95 g and 45 min 6 s for plate 5, and 17.73 g and 50 min 32 s for plate 6. On plates 4 and 6, assemble only the one height shim of the three that fits your cable.

## Magnetic mount between the body and the dock

Put two Ø8 × 2 mm round magnets in the bottom of the body (plate 1) and two in the seat of the dock (plate 4, 5, or 6). One body and one dock need 4 magnets. They are separate from the magnets that hold the back. The pockets are Ø8.30 mm, 2.10 mm deep, and 31.3 mm apart center to center. On the body, they sit left and right of the USB-C port. On the dock, they sit in the same positions on the top face. Plate 6 has an extra magnet support in an empty space. Parts printed before this change have no pockets, so reprint the front on plate 1 and the base of the dock you use.

First, stick the magnets together in two pairs and mark the faces that touch. When you put them in the body and the dock, turn the marked faces toward each other. The pockets leave room for glue. Spread a thin layer of glue on the bottom and fix each magnet so it doesn't stick out of the surface. Let the glue cure fully with the body removed, then assemble. The magnets hold the body on the dock, but they don't hold the USB-C plug in place.

`uv run hardware/scripts/dock_magnets.py` cuts the magnet pockets in assembly coordinates and checks the STL files in `cad/magnetic/` and the insertion paths of the three docks. `export_print.py` runs this step automatically.

The regeneration profile uses a Bambu Lab X2D, a 0.4 mm nozzle, a textured PEI plate, a 0.20 mm first layer, 0.14 mm layers after that, and 3 walls. Project filament 1 is white and filament 2 is black. The front prints face down on the bed. The first three layers include the black pattern, so check the bottom in the preview. For another printer or material, slice again with its profile.

## Assembly order

1. Before you put in the board, push the Power, Boot, and Reset buttons up from inside the front, with the hollow side up. Hold the wide flange and press the caps on from outside.
2. Pull the buttons up, put in the board, and check that all three switches spring back. If you printed a new body, match the polarity of the front and back magnets as in the original design. Fit the rings on both sides.
3. For plates 4 and 6, read [Assemble the low docks](DOCK.md). Each plate includes the parts it needs. For plate 5, plug the straight cable into the body first, then seat the body while you route the cable out behind the dock.

## Battery back on plate 7

![Plate 7](preview/battery.png)

If you already printed the `BatteryCover` from the older plate 7 (103040), print only the `BatteryFrame` in the middle and the `BatteryCap` on the right. The standard back on plate 2 has no wire hole or pin slots, so it needs all three parts of plate 7. The three parts weigh 27.42 g together and take an estimated 1 h 2 min 49 s. The total depth is 41 mm. In CAD, the minimum clearance between the cover and the docks on plates 4, 5, and 6 is 3.0, 6.5, and 4.25 mm. Check on the real parts whether the battery weight tips the cat over and whether the magnets still hold.

The design targets the [Ufine UFX0113-02](https://www.ufinebattery.com/products/3-7-v-2000mah-lithium-ion-battery-103450/), a 103450 pack with a built-in protection circuit: 3.7 V, 2000 mAh, 400 mA standard charge, and 2000 mA maximum charge. The check used a 52 × 34 × 10 mm model and its wiring path in the 56 × 38 × 12.8 mm compartment. Packs of the same 103450 size can differ in charge current and connector. Don't use a swollen cell or a pack that only fits when the cover presses on it.

The main battery of the [Waveshare board](https://docs.waveshare.com/ESP32-S3-Touch-LCD-1.69) is a 3.7 V 1S cell, 4.2 V when full, with an MX1.25 2-pin connector. According to the [ETA6098 datasheet](https://files.waveshare.com/wiki/common/ETA6098.pdf), R25 (82 kΩ) in the [official schematic](https://files.waveshare.com/wiki/ESP32-S3-Touch-LCD-1.69/ESP32-S3-Touch-LCD-1.69_V2.1.pdf) sets a charge current of about 2 A. Don't connect a pack until you have checked the actual board setting, the pack's allowed charge current, its protection circuit, and the J3 polarity. The discharge C rating doesn't tell you the safe charge current. No product for sale has been confirmed compatible yet.

1. Without the battery, line up the wire slot at the bottom of the frame with the slot in the back, and insert the four pins on the left and right. Line up the cover with the four holes at the top and bottom of the frame. If the fit is loose or needs too much force, stop assembling.
2. Lay the pack with its long side horizontal and the wires toward the bottom slot. Pass the connector through from the outside first. The passage was checked with an 8 × 5 mm connector model. Secure the pack so the wires aren't pinched, then close the cover. If you hold the pack with thin insulating double-sided tape, include its thickness when you check the clearance.
3. Regenerate the parts with `uv run hardware/scripts/battery_cover.py --build`, and check for interference with `uv run hardware/scripts/battery_cover.py`. The SolidCraft source holds the basic cover shape. The script adds the pins and the wire hole.

## Regenerate the print files

`cad/solo/` holds the design sources in body assembly coordinates, and `cad/dock-print/` holds the dock parts in print orientation. `scripts/x2d.json` is the two-color profile of the existing fused front. Run these commands from the repository root:

```sh
uv run hardware/scripts/export_print.py
python3 hardware/scripts/check_print.py
```

The default slicer is the Bambu Studio CLI on macOS. If it is somewhere else, set `BAMBU_CLI` to the executable. The script slices every plate in a temporary project and checks the parts, filaments, and G-code checksum of each plate before it replaces the output file. `check_print.py` checks the regenerated 0.14 mm project, not the saved 0.08 mm project.

`uv run hardware/scripts/site_template.py` rebuilds the website's 3MF kit (`site/assets/kit.zip`) and the material profiles in `site/assets/` from the same parts. It reads the filament profiles from Bambu Studio in `/Applications`.

## License

The files in this folder are licensed under [CC BY-NC-SA 4.0](LICENSE).
