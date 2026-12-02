# openGrid for SolidCraft

A [SolidCraft](https://github.com/tangency-labs/solidcraft) plugin for
[openGrid](https://www.printables.com/model/1214361-opengrid-walldesk-mounting-framework-and-ecosystem),
the open wall and desk mounting system on a 28 mm grid. It makes boards of any shape, a whole wall
of boards that fit your printer, the connectors that join them, and snaps, also straight onto the
back of your own model. Everything is built as ordinary SolidCraft features (sketches, extrudes,
lofts, patterns and combines) that you can edit like anything you drew yourself, in one folder in
the History bar.

| A 4x4 Full board | A Lite board with a solid back and corner screw holes |
|---|---|
| ![Full board](docs/images/board-full.png) | ![Lite board](docs/images/board-lite.png) |

| An L-shaped board | A Heavy board |
|---|---|
| ![L-shaped board](docs/images/board-shape.png) | ![Heavy board](docs/images/board-heavy.png) |

| A wall of two boards and their connectors | Snaps on the back of a box |
|---|---|
| ![Wall](docs/images/wall.png) | ![Snaps on a face](docs/images/snaps-on-face.png) |

> Status: 0.4.0, needs SolidCraft 0.53 or newer. Tested with `solidcraft-cli plugin test` and in
> the desktop app on Linux. The boards and the snap follow openGrid's dimensions (the snap's volume
> is within 0.4 mm³ of openGrid's own bare snap), but the connector's fit has not been printed yet:
> please report how it fits, and use its clearance setting meanwhile.

## Install
Download `opengrid-0.4.0.zip` from the [latest release](../../releases/latest), then in SolidCraft:
**Plugins › Install plugin…** and pick the zip. It adds four buttons to the ribbon: **Board**,
**Wall**, **Connectors** and **Snap** (also under **Plugins** in the menu).

For SolidCraft 0.43 to 0.52, use [0.3.1](../../releases/tag/v0.3.1): Full and Lite rectangles with
screw holes.

## Board
One board, Full, Lite or Heavy:
- **Full**, 6.8 mm: the same front and back, for every openGrid snap. Mount it with openGrid's
  mounting snaps, or with screw holes.
- **Lite**, 4 mm: the front of a Full board with a flat back, screwed or stuck to the wall.
  **Solid back** adds 0.6 mm under it for double-sided tape.
- **Heavy**, 13.8 mm: two Full boards back to back, for a board that stands free or hangs from its
  side, with snaps on both faces.

**Leave out tiles** makes L, T, U or other shapes: give the tiles as column-row, counted from 1 at
the front left, e.g. `3-3, 4-3, 3-4, 4-4`. The outer corners of the shape are cut, its edges get
connector slots, and screw holes go only where four tiles meet. Tiles that would touch only at a
corner, or a shape in pieces, are refused.

**Connector slots** in the edges take openGrid's connectors, to join boards side by side: on all
sides, left and right, front and back, or none. They sit where the grid lines meet the edge,
halfway through a Full board and 1 mm under the face of a Lite one.

**Screw holes**, countersunk, go where the grid lines cross inside the board: near each outer
corner, on every node, or every 2nd or 3rd. **Screw** picks the size: 3, 3.5 or 4 mm wood screws,
M3 or M4 countersunk.

**Cut corners**: the board's outer corners cut off as openGrid's are, or **Everywhere**, also a
diamond at every node without a screw hole and a notch at every edge node without a slot.

The form shows the board's outside size as you change it, and the live preview leaves out the slots
and screw holes, which take the longest.

![The board form](docs/images/dialog.png)

## Wall
Give the width and height to fill and the biggest board your printer takes (a 256 mm bed takes
9 tiles, 252 mm). The wall is split into boards as even as can be, each named after its column and
row (`openGrid wall 2-1`), laid out with 5 mm between them. Only the edges where boards meet get
connector slots, and only the wall's own four corners are cut. **Make the connectors** adds the
connectors that join them, in rows in front of the wall. The form says how many tiles, boards and
connectors it will be. A big wall can take a few minutes: it runs as a long job, with its progress
at the bottom right.

**On a face**: click a wall or any other flat face on your model, standing, lying or tilted, the
way the Gridfinity plugin's drawer baseplate fills a drawer's floor. The boards lie on it with
their backs against it, together and centred, what is left over shared out on both sides. On a face
that isn't a rectangle, with a notch, a window or a slanted edge, the tiles that don't fit wholly on
it are left out, and each board gets slots only where it meets another and corners cut only where
the whole is cornered.

![A wall with a window filled with boards](docs/images/wall-on-face.png)

## Connectors
The small pegs that join two boards edge to edge: each half fits a slot, with a waist that clicks
past the slot's neck. **Clearance** makes them smaller on every side (0.1 mm by default): more if
they are too tight to push in, less if they are loose.

![A connector in a slot, cut through the middle of the board](docs/images/section.png)

## Snap
openGrid's snap, which clicks into a board's opening:
- **Bare**: a base to model your own accessory on. Its front face is flat and sits flush with the
  board; build on that.
- **Mounting**: with a countersunk screw hole, to screw a Full board to the wall through it.

**For board**: Full (6.8 mm) or Lite (3.4 mm, which also fits a Full board from the front).

**On a face**: click a flat face on the back of your own model, and bare snaps fill it on the 28 mm
grid, as many as fit, centred, their backs standing out of it. **Join to the model** joins them to
the body the face is on, so any box, shelf or holder you draw can hang on openGrid.

![A bare snap](docs/images/snap.png)

## From a script
Inspect the package to get its approval hash, then run an entry:

```json
{"commands": [
  {"command": "plugin.run", "params": {
    "path": "/path/to/plugins/opengrid", "approval": "<hash from plugin.inspect>", "entry": "board",
    "params": {"width": 6, "height": 4, "board": "Lite", "screw_holes": "Every 2nd node", "leave_out": "6-4"}}}
]}
```

| Entry | Keys |
|---|---|
| `board` | `width`, `height` (tiles, 1 to 20), `board` (`Full`, `Lite`, `Heavy`), `leave_out`, `connectors` (`All sides`, `Left and right`, `Front and back`, `None`), `screw_holes` (`None`, `Corners`, `Every node`, `Every 2nd node`, `Every 3rd node`), `screw`, `chamfers` (`Corners`, `Everywhere`, `None`), `solid_back`, `position_x`, `position_y`, `title` |
| `wall` | `face`, `wall_width`, `wall_height`, `max_board` (mm), `board`, `screw_holes`, `screw`, `chamfers`, `solid_back`, `make_connectors`, `clearance`, `position_x`, `position_y`, `title` |
| `connector` | `count`, `clearance` (mm), `position_x`, `position_y`, `title` |
| `snap` | `snap` (`Bare`, `Mounting`), `board` (`Full`, `Lite`), `screw`, `face`, `join`, `count`, `position_x`, `position_y`, `title` |

Scripts written for 0.3 still work: `corner_chamfers: false` is `chamfers: "None"`. A board made
with `connectors: "None"` is the same as 0.3 made it.

## Not yet
- Directional and lock snaps, and snaps with threads for screws.
- Accessories: hooks, shelves, holders.

## Build
Needs Rust with the `wasm32-unknown-unknown` target and `wasm-tools`. `./build.sh` runs the tests,
builds the WebAssembly component and writes `package/opengrid-<version>.zip`. `cargo run --example
plan -- board '{"width": 2}'` prints an entry's commands.

`package/opengrid/tests/` holds test cases: `solidcraft-cli plugin test package/opengrid` runs each
one on the real host and checks the body count and volume. The tests are left out of the zip.

## Credits and licence
openGrid is by [David D](https://www.printables.com/@DavidD), released under CC BY 4.0. The board's
dimensions, its connector slot and its screw holes come from the openGrid generator in
[openGrid-Studio](https://github.com/ClassicOldSong/openGrid-Studio) (Apache 2.0), which credits
David D, Hands on Katie and her community, Pedro Leite and mitufy. The snap's dimensions come from
[mitufy's openGrid snap library](https://github.com/mitufy/opengrid-projects) (CC BY 4.0). This
plugin is not made or endorsed by them.

The plugin's code is MIT, see [LICENSE](LICENSE). The plugin interface in `plugin/wit/` is
SolidCraft's (Apache 2.0), see [NOTICE](NOTICE).
