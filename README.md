# Terén

**Survey points, terrain surfaces and contours for [Open CAD Studio](https://github.com/HakanSeven12/OpenCADStudio) – free and open source.**

[![Latest release](https://img.shields.io/github/v/release/pabloxbezx/teren-ocs-plugin?label=release)](https://github.com/pabloxbezx/teren-ocs-plugin/releases/latest)
[![Open CAD Studio 2026.53](https://img.shields.io/badge/Open%20CAD%20Studio-2026.53-2b6cb0)](https://github.com/HakanSeven12/OpenCADStudio/releases)
[![License: GPL-3.0-only](https://img.shields.io/badge/license-GPL--3.0--only-blue)](https://www.gnu.org/licenses/gpl-3.0.html)

*Česky: [README.cs.md](README.cs.md)*

> [!TIP]
> ### 🆕 What's new in 1.9.0 · 28 December 2026
>
> <img src="docs/img/platform-3d.png" width="100%" alt="A platform pulled into a hillside in the 3D viewer, with cut and fill volumes">
>
> *A platform dragged to its elevation: cut in orange, fill in green, volumes right away.*
>
> For Open CAD Studio 2026.53, like 1.8.0.
>
> - **Edit the surface in the viewer, in 3D and in 2D.** Turn on *Edit
>   surface* in the 3D viewer; the 2D / 3D switch shows the terrain from
>   above. The mouse controls of the view stay as they were.
>   - **Points and edges:** click a point, then drag it up or down or type
>     the elevation. Click an edge to swap it; the new edge is shown first.
>   - **Draw edge:** drag along a ridge or a ditch in one stroke. The line
>     snaps to points and the triangles line up along it.
>   - **Section:** draw a line across the terrain and drag the points in the
>     section below; the wheel moves the section sideways.
>   - **Platform and pit:** draw an outline and drag it to its elevation. The
>     slopes meet the terrain, cut and fill are shown as you drag, and the
>     result is saved as a new surface.
> - **Surface check:** finds points that stick out, edges across a ridge or a
>   valley, flat triangles and long triangles at the edge, each with a
>   suggested fix. *Go through one by one* shows every finding before and
>   after the fix.
> - **The survey stays safe:** points whose surface elevation differs from
>   the survey are marked in purple and can be restored one by one or all at
>   once. The survey points in the drawing are not changed.
> - **Edit surface in the drawing:** one tool for point elevations and edge
>   swaps, with a preview of the edge and the contours.
> - **Fix: undo after editing triangles in the drawing.** All edits made with
>   one tool are now written together and one Ctrl+Z takes them back; before,
>   the surface could disappear. While the tool runs, Ctrl+Z takes back the
>   last click.
> - The Prospector and the viewer open in front of Open CAD Studio.
>
> <img src="docs/img/section-3d.png" width="49%" alt="Live section across a valley with points to drag">
> <img src="docs/img/edit-2d.png" width="49%" alt="Surface edits in the 2D view from above">
>
> *Left: a live section across a valley. Right: the same edits in 2D, from above. Click a picture for full size.*

> [!NOTE]
> ### What's new in 1.8.0 · 28 December 2026
>
> - **Open CAD Studio 2026.53.** Built for the current release; 1.7.x does
>   not load in it, and 1.8.0 does not run in 2026.52 (stay on 1.7.1 there).
> - **One surface, edited in Terén and in Open CAD Studio:** a native surface
>   created with *Native OCS surface from Terén surface* now stays linked to
>   its Terén surface. Swap an edge, add or delete a point or raise the
>   surface with the Open CAD Studio commands, and *Take over edits from OCS*
>   (ribbon and Prospector) brings the edits into the Terén surface. Surfaces
>   with automatic recalculation take them over by themselves, and an edit
>   undone in Open CAD Studio is removed from Terén too.
> - **Prospector** shows the linked native surface, how many edits are
>   waiting, and when the two surfaces differ.
> - Edits made in Terén do not change the native surface: create it again.
>   Native surfaces created with 1.7.x are not linked; create them again too.

> [!NOTE]
> ### What's new in 1.7.1 · 22 December 2026
>
> A bug-fix release for Open CAD Studio 2026.52, no new features.
>
> - **Boundaries and holes crossed by a breakline:** the surface is now
>   trimmed exactly along the boundary or hole. Before, the edge could be off
>   next to the breakline and Terén reported crossing breaklines that did not
>   cross. Recalculate surfaces where a breakline crosses a boundary or hole.
> - **LandXML export:** holes are written as holes (`bndType="void"`), no
>   longer as outer boundaries.
> - **Grips:** with many points and alignment grips on at the same time, all
>   grips could disappear without a message. Open CAD Studio allows 4096
>   grips; alignments and profiles now come first, points get the rest, and
>   Terén says once when some points are left without a grip.

> [!NOTE]
> ### What's new in 1.7.0 · 21 December 2026
>
> - **Open CAD Studio 2026.52.** Built for the current release; 1.6.0 does
>   not load in it, and 1.7.0 does not run in 2026.51 (stay on 1.6.0 there).
> - **Native OCS surface straight from the Terén triangles:** *Native OCS
>   surface from Terén surface* now hands the triangles of the Terén surface
>   (with all its edits) to Open CAD Studio directly, without a temporary
>   LandXML file, on the C-TOPO layer and as one undo step. Open CAD Studio's
>   own surface edit commands do not change such a surface: edit the Terén
>   surface and create the native one again.
> - **Native OCS alignment:** the new *Native OCS alignment from alignment*
>   tool creates an Open CAD Studio alignment from a Terén alignment
>   (start station, arcs and spirals, layer C-ALIGN) and adds each valid
>   design profile to it as a layout profile (parabolic, asymmetric and
>   circular vertical curves, layer C-ALIGN-PROF) – one undo step. A curve
>   with a spiral on one side only is not supported by Open CAD Studio; the
>   tool says which vertex it is.

> [!NOTE]
> ### What's new in 1.6.0 · 17 December 2026
>
> - **Open CAD Studio 2026.51.** Built for the current release; 1.5.x does
>   not load in it, and 1.6.0 does not run in 2026.49 (stay on 1.5.2 there).
> - **No Terén command needed after opening a drawing:** Terén connects to a
>   drawing as soon as it is opened, changed or brought to the front. The
>   Prospector and the checks of points and surfaces follow the drawing in
>   front without running a Terén command first.
> - **Status bar:** point import and surface creation and recalculation show
>   what Terén is doing in the status bar.
> - **Installing or updating by hand** (`nainstalovat.bat`): at the next start
>   Open CAD Studio opens the Plugin Manager and marks Terén as changed.
>   Approve Terén there and restart Open CAD Studio.

> [!NOTE]
> ### What's new in 1.5.2 · 9 December 2026
>
> - **Native OCS surface from a Terén surface** now keeps the Terén surface
>   exactly: Terén passes its triangles to Open CAD Studio (LANDXMLIMPORT),
>   so surface edits, holes, boundaries, the maximum edge length and the
>   surface name carry over, and no extra points are added. If the import
>   fails, Terén falls back to CREATESURFACE from the points and breaklines.
> - **Undo:** marking surfaces as display-only after opening a drawing is now
>   a single undo step instead of one per surface.

> [!NOTE]
> ### What's new in 1.5.1 · 8 December 2026
>
> - **Open CAD Studio 2026.49.** Built for the current release; Terén 1.5.0
>   does not load in it, and 1.5.1 does not run in 2026.48.
> - **Native OCS surface** works again: Open CAD Studio 2026.49 opens a window
>   for CREATESURFACE, so Terén now uses its command-line form
>   (-CREATESURFACE).
> - **Installing or updating by hand** (`nainstalovat.bat`): at the next start
>   Open CAD Studio 2026.49 opens the Plugin Manager and marks Terén as
>   changed. Approve Terén there and restart Open CAD Studio – until then the
>   Terén tab does not appear.

> [!NOTE]
> ### What's new in 1.5.0 · 3 December 2026
>
> - **Open CAD Studio 2026.48.** Built for the current release; older Terén
>   releases do not load in it, and 1.5.0 does not run in 2026.47.
> - **Native OCS surface.** New surfaces are now created as native Open CAD
>   Studio surfaces (CREATESURFACE) – the default in the *New surface* wizard;
>   the Terén surface stays as a fallback. The Terén surface card and the
>   ribbon offer *Native OCS surface from Terén surface* (points, breaklines
>   and the first boundary), the ribbon also *Native OCS surface from OCS
>   points*. OCS controls the native surface's name, style and contours;
>   holes, the maximum edge length and Terén edits are not transferred (Terén
>   lists them).
> - **The Prospector shows native OCS objects** (read only): surfaces under
>   *Surfaces* (points, triangles, elevation range, show in drawing) and
>   *Native OCS points* (number, Y, X, Z, description, point groups; click =
>   show).
> - **Profiles from a native surface**: the *New longitudinal profile* dialog
>   lists native surfaces too (the surface selected in the drawing is
>   preselected); the view is redrawn when the native surface changes.
> - **Elevation at point** works on a native surface as well (select it in the
>   drawing and run the tool).
> - **Fix:** the Prospector no longer freezes after a drawing is closed and
>   reopened – it asks you to run any Terén command, which reconnects it.
> - **Fix:** the Prospector no longer closes when importing points whose
>   numbers already exist far away in the drawing (also in 1.4.2).

> [!IMPORTANT]
> ### 🌐 How to switch the language (new in 1.4.1)
> 1. Open the **Prospector** (Terén tab › **Prospector**).
> 2. In the left panel, under **Tools**, click **Settings**.
> 3. Under **Language**, choose:
>    - **Automatic** – follows the Open CAD Studio language, then the system language
>    - **Čeština**
>    - **English**
> 4. **Restart Open CAD Studio** to apply the change.
>
> ### ✍️ How to add your own language (e.g. German)
> 1. Press **Win+R**, type `%APPDATA%\OpenCADStudio` and press Enter.
> 2. Create a folder named **`teren_preklady`** there.
> 3. In it, create a text file named after the language code, e.g.
>    **`de.txt`** (save it as UTF-8 – Notepad does this by default).
> 4. Write one line per text: the **English text** exactly as it appears in
>    Terén (switch Terén to English to see it), then ` = `, then your
>    translation:
>    ```
>    # German translation of Terén
>    Prospector = Prospektor
>    Import points = Punkte importieren
>    New surface = Neue Oberfläche
>    ```
>    If the English text itself contains ` = ` (e.g. `Enter = finish`),
>    separate the two parts with a **TAB** instead of ` = `.
>    Lines starting with `#` are comments.
> 5. Open **Prospector › Settings › Language** and choose **`de`**
>    (the code appears there automatically).
> 6. **Restart Open CAD Studio.** Translated texts now appear in your
>    language; everything you haven't translated stays in English.

Import a survey and get a TIN surface with labelled contours in a minute.
Edit points and triangles right in the drawing – everything stays in the
DWG, and every action is a single Undo step. Interface in English or Czech.

<table>
<tr>
<td><img src="docs/img/contours.png" width="400" height="260" alt="Contours with labels and survey points"></td>
<td><img src="docs/img/viewer-3d.png" width="400" height="270" alt="3D viewer – surface coloured by elevation"></td>
</tr>
</table>

## What's new in 1.4.2

- **Fix: the Prospector closed when importing points.** In the import
  preview, a point whose number already existed far away in the drawing
  made the plugin run out of memory. The map now draws only the visible
  part of the line to the duplicate.

## What's new in 1.4.1

- **One localization system**: every text has its Czech and English form
  next to each other in the code; about 80 labels that were still only in
  Czech (profile view and alignment properties, bands, presets, font roles,
  error messages) now have English too.
- **Language follows Open CAD Studio** when set to *Automatic*.
- **More languages by a file** – see *Compatibility and installation*.

## What's new in 1.4.0

- **Open CAD Studio 2026.47.** Built for the current release; older Terén
  releases do not load in it.
- **Ctrl+Z inside a command** removes the last picked point – in breaklines
  through points, points for a new surface, point picking, drawing an
  alignment or a design profile and adding profile vertices. After the
  command ends, Ctrl+Z undoes the drawing as before.
- **Native Open CAD Studio points** (Civil tab) are read: the points import
  *From the drawing* lists them with number, X, Y, Z and description and
  converts them to Terén points for a Terén surface. The new *OCS surface
  from OCS points* tool creates a native Open CAD Studio surface from them
  (CREATESURFACE). Terén does not create or edit native points yet.
- Selection changes use Open CAD Studio's new notification (faster with
  large selections); alignment grips and the Prospector react as before.

## What's new in 1.3.1

- **Alignment editor** – a new docked panel (*Alignment editor* button):
  a vertex table with X, Y, curve type (no curve / circular arc / with
  transitions), R, transitions L1 and L2, parameter A, deflection angle and
  the tangent between curves – an overwritten value is written to the
  drawing shortly after you stop typing. The selected vertex is switched
  with a bar (Previous / Next, list) or by clicking its grip, it is
  highlighted in the drawing and *Show in drawing* zooms to it. Details show
  tangents T1 / T2, curve lengths, A, shift p and stations.
- **Transition curves (clothoids)** before and after the arc, symmetric or
  unsymmetric, given by length L or parameter A. Key points TS, SC, CS, ST
  with stations. The radius grip scales R and the transitions together.
- **Alignment tools** in three groups – Vertices (add, delete, move exactly
  by typed X,Y, extend), Curves (insert from settings, change R, remove, at
  all vertices) and Transitions (add, remove, to all curves). When a curve
  does not fit, the transitions are shortened first, then the radius (can be
  switched off).
- **Alignment check** in the panel: overlapping curves with the overlap in
  metres, small radius, parameter A outside R/3 to R, short tangents;
  reverse curves meeting at the transitions' inflection point are fine.
- **English layer names** – `TER-PNT-…` (points), `TER-SRF-<surface>-…`
  (surfaces), `TER-ALN-…` (alignments), `TER-PRF-…` (profile views), with
  a localized description. Layers from older versions are renamed
  automatically when the drawing is opened.
- **Sample drawing** with English names (Area 1–3, Alignment 1, Grade 1).

## What's new in 1.3.0

- **Design profile editor** – a new docked panel (*Design profile editor*
  button, or click a profile view): a vertex table with station, elevation,
  curve type, R | L | K, segment grade and length – an overwritten value is
  written to the drawing right away. Details of the selected vertex (picked
  from a list, with Previous / Next, by editing its row or by clicking it in
  the view) show only the fields that apply; the selected vertex is
  highlighted in the view and *Show in drawing* zooms to it.
- **Design profile tools** in three groups – Vertices (add, delete, raise /
  lower a vertex or the whole profile, vertex to terrain), Curves (insert and
  remove curves by clicking vertices, curves at all vertices – from the
  *Curve settings for inserting*) and Segments (change grade, change length,
  through a point, extend). *Keep profile end* decides whether the rest of
  the profile moves when a segment changes. New vertices have no curve.
- **Vertical curves by radius R, length L or K value** (K = L / grade change
  in %, as in 12d); the other two are calculated, and an entered length L is
  kept when grades change. Suggested in #2.
- **Curve types:** parabola (default), unsymmetrical (L1 before and L2 after
  the vertex) and circle. Curves at neighbouring vertices may touch without
  a tangent between them; an overlap is reported with its length.
- **Curve labels in the profile view** (R · L · K), switched off in the
  panel or the profile style. The tangent polygon is drawn only at curves,
  so the whole design profile stays visible.
- **Ribbon:** the Long profile group now mirrors Alignments – Long profile,
  Design profile, Design profile editor, a *Design profile vertices* menu and
  *Design profile properties*. The recalculation mode is set in the Prospector.

## What's new in 1.2.0

- **Smoother editing.** Fewer round trips to Open CAD Studio after every
  change; moving a point, editing an alignment or redrawing a profile view
  rewrites objects in place, so selection and grips stay.
- **Recalculate when you're done.** New *Recalculation* menu: surfaces and
  profiles update immediately, after a short pause (default), or only on
  *Recalculate now*.
- **Large drawings no longer crash** – a clear message instead.
- **Long profiles in a drawing-office look** (ISOCPEUR, numbers on the
  verticals) with three styles – simple, water and sewer (pipe bands ready
  for later), ground and excavation – and a profile appearance editor with
  live preview.
- **Alignment styles** (no-plot grey, red dash-dot, red solid, red tangents
  with blue arcs) and a new sample drawing.

## What's new in 1.1.0

- **Open CAD Studio 2026.46.** Built for the current release.
- **Alignments and long profiles – work-in-progress concept.** Draw an
  alignment from a polyline or by picking vertices, add a long profile view
  with the terrain from your surfaces, a design profile and data bands.
  Try it out, but expect features, look and storage in the drawing to
  change; the manual does not cover it yet.
- **Styles for profiles and alignments.** Profile styles (look and set of
  bands, templates for general use, water and sewer, and watercourses) and
  alignment styles (stations, labels, colours, lineweights) are stored in
  the drawing; editing a style redraws everything that uses it.
- **Faster surfaces.** Triangles are stored as a mesh instead of thousands
  of 3D faces, so large surfaces insert, save and delete much faster.

All releases: [Releases](https://github.com/pabloxbezx/teren-ocs-plugin/releases) ·
change log in Czech: [README.cs.md](README.cs.md#co-je-nového)

## Features

<table>
<tr>
<td width="400" valign="top"><img src="docs/img/import.png" width="400" height="260" alt="Point import with column roles and checks"></td>
<td valign="top">

### Point import
Text and CSV in any column order, clipboard, Excel, LandXML, Trimble
JobXML, Leica GSI and points drawn in the drawing. Format, delimiter,
encoding and S-JTSK coordinates are detected automatically; errors and
duplicates show up before anything is imported.

</td>
</tr>
<tr>
<td valign="top"><img src="docs/img/surface-card.png" width="400" height="260" alt="Prospector – surface card"></td>
<td valign="top">

### Surfaces and the Prospector
Delaunay TIN from point groups and drawing objects with breaklines,
boundaries and holes. Minor and major contours with labels, triangles and
slope arrows set by surface styles. The Prospector shows every point, group,
surface and style in the drawing, with status and the main numbers at a
glance.

</td>
</tr>
<tr>
<td valign="top"><img src="docs/img/profile-view.png" width="400" height="260" alt="Long profile view card"></td>
<td valign="top">

### Alignments and long profiles <sub>concept</sub>
Horizontal alignments with tangents and arcs, stationing and key points.
Long profile views with the terrain line, a design profile and bands above
and below the graph, drawn to the scale and exaggeration you choose.

</td>
</tr>
<tr>
<td valign="top"><img src="docs/img/alignment-style.png" width="400" height="145" alt="Alignment style – colours and lineweights"></td>
<td valign="top">

### Alignment and profile styles
**Alignment styles** set stationing intervals and format, key-point and
vertex labels, the tangent polygon, and the colour and lineweight of the
centreline, stations, key points and polygon. **Profile styles** set the
scale, vertical exaggeration, formats and the set of bands above and below
the graph, with templates for general use, water and sewer, and
watercourses. Like point and surface styles they are stored in the drawing
– built-in styles can be adjusted or reset, your own travel with the DWG.

</td>
</tr>
</table>

**Also:** point groups by plain-language rules, point styles with markers
and labels by code or group, triangle edits (swap, add or delete an edge),
moving points by grip, a 2D / 3D viewer coloured by elevation or slope with
surface editing, a surface check, platforms and pits with slopes, export
of surfaces to LandXML 1.2 or DXF and of points to text files.

## Try it in 2 minutes

1. In Open CAD Studio 2026.53 open the **Plugin Manager**, find *Terén* and
   click Install. After a restart the **Terén** tab appears.
2. Open the sample drawing
   [teren-sample.dwg](https://github.com/pabloxbezx/teren-ocs-plugin/raw/main/ukazka/teren-sample.dwg)
   – a small forest survey with a finished surface.
3. Open the **Prospector**, click the surface, then try **View in 3D** or
   drag a point with **Move points** on (Ctrl+Z undoes it).

Your own survey: **Import points** › pick the file › check the preview ›
Import, then **New surface** › **Existing ground (from points)**.

## Roadmap

- **Now – settle and polish.** Alignments, long profiles and their styles
  keep their current shape. The next releases fine-tune them: how profile
  views and bands look, alignment and profile styles, editing in the
  Prospector, and the manual.
- **Next – corridors.** Once alignments and profiles are stable, a corridor
  builds on them: a cross-section template swept along the alignment and
  design profile, giving the design surface of a road, path or channel.

No dates promised – feedback decides what comes first.

## Compatibility and installation

Each Terén release is built for one Open CAD Studio release; the Plugin
Manager offers the right one.

| Open CAD Studio | Terén |
|---|---|
| 2026.53 | 1.8.0 – 1.9.0 |
| 2026.52 | 1.7.0 – 1.7.1 |
| 2026.51 | 1.6.0 |
| 2026.49 | 1.5.1 – 1.5.2 |
| 2026.48 | 1.5.0 |
| 2026.47 | 1.4.0 – 1.4.2 |
| 2026.46 | 1.1.0 – 1.3.1 |
| 2026.45 | 1.0.2 – 1.0.9 |
| 2026.44 | 1.0.0 – 1.0.1 |

- **Manually (Windows):** download `Teren-windows.zip` from the
  [latest release](https://github.com/pabloxbezx/teren-ocs-plugin/releases/latest),
  extract it and run `nainstalovat.bat`.
- **From source:** `cargo build --release -p teren_plugin` (any stable
  Rust), then copy the library and `plugin/plugin.toml` to
  `%APPDATA%\OpenCADStudio\plugins\cz.fluvio.teren`.

Language: Prospector › Settings › Jazyk / Language (automatic, Czech,
English), applied after a restart. *Automatic* follows the Open CAD Studio
interface language, then the system language.

**Adding a language** needs no code: create `<code>.txt` (e.g. `de.txt`)
with one line per text, `English text<TAB>translation` or
`English text = translation` (use the TAB form when the text itself
contains ` = `; `\n` is a new line, `#` a comment). Put it in
`%APPDATA%\OpenCADStudio\teren_preklady\` to use it right away, or in
`preklady/` in the repository to build it into the plugin. Missing lines
stay in English. The English texts are the second argument of
`tr("…", "…")` in the source code.

## Help and feedback

- **Manual** (PDF): [English](manual/Teren-manual-en.pdf) ·
  [česky](manual/Teren-manual-cs.pdf); also attached to every release.
  In the app: Terén tab › Help, or F1 in the Prospector.
- **Found a bug or missing something?**
  [Open an issue](https://github.com/pabloxbezx/teren-ocs-plugin/issues) –
  a short description and, if possible, a small made-up survey file help
  most.

## For developers

- `src/` – the `teren` library: point import, TIN, breaklines, contours,
  groups, LandXML/DXF writers (also a small command-line tool that writes
  DXF).
- `trasy/` – alignments, profiles, bands and their styles.
- `plugin/` – the Open CAD Studio plugin (ribbon, commands, Prospector in
  egui).
- `lang/` – interface language: `tr("Czech", "English")` pairs live in the
  code; `lang/tests/texty.rs` checks that no Czech text is left outside
  `tr()`. `preklady/<code>.txt` – optional further languages.
- `manual/` – manual sources (HTML) and PDFs.

## License

GPL-3.0-only.
