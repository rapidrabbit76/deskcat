# Assemble the low docks

English | [한국어](DOCK.ko.md)

## Plate 6: paw dock for a right-angle adapter

![Rendering of the dock with its front paws stretched forward](preview/paw-dock.jpg)

Install the [Ø8 × 2 mm magnets](README.md#magnetic-mount-between-the-body-and-the-dock) in the body and the dock before you assemble the cable. The picture below shows the rail positions before the magnet pockets were added.

![Shim and rail positions](preview/paw-assembly.jpg)

The dock is 57.9 × 57.4 × 16.9 mm and curves from the chest and shoulders down to the front legs. At its highest point, the seat is about 7.9 mm deep. A 16 mm wide passage at the back takes a plug that catches on the 5 mm exit of plate 4. The dock is a prototype based on photos. The dimensions and holding force of a real adapter have not been checked. `PawCradle.solidcraft` is the design source of the seat and the locks, and `paw_dock.py` adds the outer surface and the toe grooves. The printable shape is in `PawDock.stl`.

1. **To use the dock as a stand only**, use just `PawDock`. With the cable plugged in, lower the body along the groove at the back. Check that it sits at the same height as without a cable. Without the rails, the cable comes along when you lift the body.
2. **To hold the adapter**, plug only the right-angle adapter into the body and leave the black plug at the back unplugged. Put one of the flat shims, `Shim1`, `Shim2`, or `Shim3`, at the front of the groove. The shims are 1.2, 2.4, and 3.6 mm thick, for a plug that sticks out 6.2, 5.0, and 3.8 mm below the body. If the body floats, switch to a thinner shim.
3. Seat the body. Flip `LeftRail` and `RightRail` over from their print orientation, so the long ridge points down and the front lip points inward. Slide them into the grooves on both sides from the back, and check that the lips catch on the flat shoulders of the adapter. Then plug in the cable from the back. To release, reverse the steps.
4. If a rail jams, or the adapter is too round for the lip to catch, remove the rails and use the dock as a stand. The rails slide out to the back and have no separate lock. Hold the dock and lift the body straight up.

The test model is a cylinder 8 mm in diameter, with 12 mm wide shoulders, a 14 mm wide rear plug, and a thickness of 6.8 mm. The model assumes the top of the shoulders is 3.35 mm below the seat. The electrical connection between a real connector and the port was not tested. `uv run hardware/scripts/paw_dock.py --build` regenerates the CAD and the STL files, and `uv run hardware/scripts/paw_dock.py` only checks for interference.

## Plate 4: dock for a one-piece right-angle cable

![The original dock and the low dock at the same scale](preview/dock.png)

The dock height drops from 32.1 to 17 mm, and the body sits 8 mm deep instead of 4.5 mm. 9 mm of the dock shows below the body. The side walls are 1.1 mm lower than the point where the body widens. The base plate is 64 × 46 mm, and the wedges stick out up to 10 mm more at the back. Leave 30 mm on each side to pull out the keys.

## Check your cable

This dock is for a right-angle USB-C cable that exits toward the back when you look at the screen from the front. The values below are not measurements of real cables. They are the dimensions, in mm, of the right-angle model that the interference check uses. Choose the width and the shim height independently.

| Plug body width | Wedge length out the back | Key hole, counted from the narrow end |
|---|---|---|
| 11.2 | 2 | Third |
| 12.0 | 6 | Second |
| 12.8 | 10 | First |

| Shim | CAD thickness | Sliced thickness on plate 4 | Plug length below the body (CAD / sliced) |
|---|---:|---:|---:|
| LowPad | 1.4 | 1.46 | 5.8 / 5.82 |
| MidPad | 1.8 | 1.74 | 5.4 / 5.54 |
| HighPad | 2.2 | 2.16 | 5.0 / 5.12 |

The sliced plug length is the seat height of 9.02 minus the groove floor height of 1.74 and the sliced thickness of the shim. Printed dimensions can differ. Each time you change the shim, check that the body sits at the same height as without a cable.

The plug needs a flat elbow from 3.8 in front of the plug center to 13.03 behind it. The neck that rises from the elbow is 7.6 thick front to back, and the top of the elbow is 1.55 below the bottom of the body. The side lips cover this face. A plug with a longer or rounder neck, where the lips can't catch, doesn't fit. The cable center is 3.3 below the bottom of the body, the cable is 3.2 in outer diameter, and the gap between the two rear posts is 5. A thick strain relief that jams between the posts doesn't fit. The model assumes a metal tip of 8.4 × 2.6 that sticks out 6.58. Check the real insertion depth and holding force on the actual parts.

## Assemble and release

1. Lower the body onto `Base` without a cable first, and check the height where it touches both seats. Plug the unpowered cable into the body and measure the lengths in the tables above.
2. Lay **only one** shim lengthwise in the center groove, between the front wall and the two rear posts. Keep the other two. Route the cable out the back and lower the body and the plug straight down together. If the port touches first and the body floats, don't press. Switch to a lower shim. If there is a gap between the floor and the plug, or the body doesn't sit at its height without a cable, don't use that combination.
3. Flip `LeftWedge` and `RightWedge` over from their print orientation, with the narrow ends forward and the lips up and inward. Push the two sides in alternately from the back until they reach the position in the table. Keep the neck straight relative to the body.
4. Push the thin ends of `LeftKey` and `RightKey` in horizontally from the sides, through the wedge holes. The lips stop the plug from coming up with the body, and the keys stop the wedges from backing out. The keys slide in without a latch, so check them before you move the dock. Hold the dock down, lift only the body straight up, and check that the cable stays.
5. To release, support the body, pull both keys out by their wide handles, and slide the wedges out to the back. Don't pull on the cable.

## Print and check

The 8 STL files in `cad/dock-print` have their print face at Z=0. The dock needs no screws or glue. The clearance is 0.35 per side next to the body, 0.25 per side for the keys, and 0.2 under the plug lips. The wedge slopes touch the plug sides at nominal size. The models include no print compensation. Check the sag of the 2.7 mm bridge over the key slots and the first-layer squish. Avoid combinations where you have to force a key or the port carries load.

From the repository root, generate the CAD and the STL files with `uv run hardware/scripts/build_dock.py`, and check them with `python3 hardware/scripts/check_dock.py`. If the Python dependencies are missing, run the check with `uv run`. The check moves the body and cover STL files along straight paths against the 9 assumed plug combinations. Real tolerances, friction, durability, and charging are outside its scope.
