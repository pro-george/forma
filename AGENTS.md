# Forma: instructions for agents

Forma is George's parametric 3D modeler for printing. Its foundation is a fork of SolidCraft
(tangency-labs/solidcraft): the Rust engine, the solidcore kernel, the sketch solver, the egui
interface code and the web build below are SolidCraft's under MIT OR Apache-2.0, and SolidCraft's
own rules further down still apply to that code. Forma-specific facts first:

- **Licence line, never crossed.** On 2026-11-10 SolidCraft placed its UI kit (`crates/ui-kit`), look
  (`crates/look`: icons, glyphs, fonts, themes), theme tokens (`crates/theme`), name, logo and app
  icon under a separate Brand and Interface Licence. Forma carries none of that. Its three crates
  at those paths are its own, grown from SolidCraft's last MIT/Apache release before that date
  (`v0.40.0-nightly.20261110.117.1`). When the interface crate (`crates/ui-egui`, still MIT/Apache)
  needs something the kit lacks, write it from the call sites. **Never read, copy or consult
  upstream's versions of those three crates, `assets/branding` or `assets/icons/app` after that
  nightly**, in the working tree or in git history. Each crate's README says the same.
- Merging upstream: `scripts/forma-merge-upstream.sh <tag>`, which keeps those paths and
  upstream's workflows out. Then build, and fill the kit's gaps as above. Keep Forma's edits to
  upstream files small, local and marked with a `Forma:` comment, so merges stay clean.
- Branches: `forma-next` is the SolidCraft v0.43.0 fork with Forma's kit, look and brand; `main-sc`
  is the earlier v0.29.0 fork that the live site was built from; `upstream` is the remote for
  tangency-labs/solidcraft.
- Brand: the product is **Forma**. Its look is the Pro Creative design language of
  library.procreative.ro (its `--pc-*` tokens): neutral white `#fafafa` / `#ffffff`, near-black
  `#0b0b0b`, grey `#6e6e6e` and `#dcdcdc`, one orange accent `#ff3c00`; night ground `#0e0e10`.
  The `procreative` theme is the default, with `procreative-night` for dark; both are generated
  by `scripts/forma-theme.py` (edit the palettes there, not the JSON). The Artea themes (`artea`,
  `artea-night`: floral white `#f5eee6`, dark slate grey `#30321d`, lime, terracotta) stay in the
  list. Dimensions sit on one spacing scale, 4 / 8 / 12 / 16 / 24 (2 for hairlines): the tokens
  `space_3`, `space_6`, `space_10` and `space_14` keep their names and hold the next step up, so
  use a `space_*` token, never a literal, for a new gap. Radii are 6 / 12 / 20 with pill
  controls; section captions are small tracked capitals; the selected ribbon tab is the solid
  primary pill. The floating ribbon card and the phone's dock are as wide as what is in them
  (`toolbar::hug` from the rows' own `natural` widths, eased), never stretched to the window. The interface face is Hanken Grotesk (OFL): the identity's own faces (PP Neue
  Montreal, Artea's PP Mori) are commercial and cannot ship in a public repository; the mark is
  the F in `crates/look`.
  The interface crate's build script replaces "SolidCraft" with "Forma" in every message catalog,
  so catalogs stay upstream's files. Crate, binary and command names still say `solidcraft`.
  Reports and update checks point at pro-george/forma, never upstream.
- `legacy-ts/` holds the earlier TypeScript Forma (Manifold mesh kernel, the Materializr-style
  im-touch studio, a sketch constraint solver, Bambu Studio / AMS 3MF export with per-part extruder
  slots, parametric ready-made parts such as the relief vase) and Artea Studio (studio.artea.ro's
  lampshade configurator). Its full history is on the `forma-ts` branch. Port features from it onto
  the Rust engine one at a time; do not develop new features there, except Artea Studio.
- Deploy: `.github/workflows/pages.yml` runs on pushes to `forma-next`: it builds
  `apps/solidcraft-web` with trunk at the site's root and Artea Studio at `/lampi/`, copies
  `examples/forma/<name>/<name>.sc` to `/designs/`, and hands the site to GitHub Pages as an
  artifact (Pages source = GitHub Actions; the `github-pages` environment must allow `forma-next`).
  Not a `gh-pages` push: the wasm file is over git's 100 MB a file. `/forma/`, the app's address
  until November 2026, redirects to the root (`deploy/forma-moved/`) and serves the service
  worker unbuilt so kept copies retire. The app's worker has the whole origin as its scope, so
  anything else published under the root must be named in `OUTSIDE` in `apps/solidcraft-web/sw.js`,
  or its pages answer 503 once the worker is installed. The web build is optimised for size
  (`CARGO_PROFILE_RELEASE_OPT_LEVEL=s` in the workflow; the numbers behind that are in its
  comment), and the loading screen shows the download's progress from `bytes` in `build.json`.
  `forma-check.yml` runs the look crate's tests. Upstream's other workflows are removed on purpose.
- Preferences carry `forma_look`: a browser or settings file saved before Forma's own look, or
  under an earlier look on that look's own theme, moves to the current default theme once
  (`prefs::adopt_forma_look`); a theme its user picked stays. Raise `FORMA_LOOK` only to move
  everyone again.
- Looking at the app here: `cargo build --profile ci -j 1 -p solidcraft` (the dev profile runs out of
  memory on a small machine), then run it under `Xvfb` with `--control <port>` and take
  `ui.screenshot`; `--theme-file <path>` follows a theme file without rebuilding. The context's lock
  is not re-entrant: never call `ctx.options`, `ctx.data` or another context accessor inside an
  `input(|i| ...)` closure, the first frame hangs.
- `solidcraft_look::install_tables()` hands the kit Forma's icons, glyphs and built-in theme files;
  a test that reads themes calls it first. Theme `order` numbers are unique across `crates/look/themes`.
- SolidCraft's Ko-fi and Discord links are not shown (`crates/ui-egui/src/links.rs`, `LINKS` is empty).
- Upstream's tests of the kit's inner workings (`crates/ui-kit/src/*_tests.rs` and the interface
  crate's tests that name kit handles) were written against upstream's kit: some no longer
  compile or pass against Forma's. Fix or retire them as the kit is worked on; do not bend the
  kit to a test that only pinned upstream's pixels.
- Architecture: the `arch.*` commands (`crates/engine/src/cmd/arch.rs`) build walls, doors,
  windows and levels from ordinary features (plan sketch, thin extrude, cut, planes at an angle),
  each element a timeline folder whose numbers are design parameters (`Front_width`; a wall's
  alignment is `<Wall>_align`, 1 inside … -1 outside, and openings sit on a plane at its middle;
  slabs and roofs, `cmd/arch_cover.rs`, are the plan's area joined with or cut by a band the
  wall's shape, roof slopes cut above planes turned about the plan lines; `arch.maquette`,
  `cmd/arch_print.rs`, makes a scale model on a scratch copy of the session, thickening by
  parameter, and writes it with `solidcraft_io::write_3mf_slots`, each part on its filament
  slot); its record
  lives in the design's properties under `ro.artea.forma.arch.<prefix>`. The Architecture
  workspace is `ui.architecture` (`workspace::enter`, `ARCHITECTURE_TABS`, the ARCHITECTURE
  sections) with its dialogs in `crates/ui-egui/src/dialogs_arch.rs`. Its tests are the
  integration test `crates/engine/tests/architecture.rs`: the engine's own test crate runs out of
  memory on an 8 GB machine, an integration test does not.
- Phone interface (`crates/ui-egui/src/phone.rs`): a window narrower than `phone::MAX_WIDTH`
  (600 points) is a phone. It gets its own bar (`phone::top_bar`, in place of
  `toolbar::app_bar`), the tool dock in the ribbon's place (`phone::dock`: groups and their
  tools for Design, Architecture or the open sketch, listed in that file; a command that works
  with a finger is added there, the rest stay desktop tools), command dialogs as a sheet on the
  bottom of the view (`shell::panel_top`), the browser and history only while Items is on, and
  finger-sized dimensions (`solidcraft_theme::set_touch`, `Tokens::touch`: never size a phone
  control by hand). It is worked by touch, not by a pointer's habits: a tap selects, and what is
  selected brings its own group of tools to the front of the dock (`FACE`, `EDGE`, `BODY`); a
  command's sheet opens folded to its title and its two actions (the kit's `sheet_folded`) so
  the model and its handles stay in view; handles are finger-sized (`canvas::drag_arrow_to`,
  `gizmo::hit`) and an edge is taken within 16 points of a tap, a vertex within 10 (the picking
  in `viewport.rs`); value boxes stand above the sheet and no field takes the keyboard until it is
  tapped (`canvas::take_focus`). One finger always orbits in 3D, so a drag never draws a
  selection box or drops a selection; two pan and pinch (`navigation`). `ui.touch {fingers}`
  plays fingers for looking at gestures here. The control channel's `ui.phone {on}` forces it at any width, which is how to
  look at it here: run the app under an `Xvfb` screen of 390x844. Its test is the integration
  test `crates/ui-egui/tests/phone.rs`.
- Printing first (`crates/ui-egui/src/print_check.rs`, `makes.rs`). The print check reads the
  visible solid bodies as they stand (Z up, the lowest point as the plate) against the plate in
  the preferences (`forma_plate`): fits, something flat on the plate, what looks down past 45°
  above it. Its pill stands under the compass; open, its card says each in a sentence and the
  shader paints what overhangs (`overhang_uniform`: draft's mode with its flag set, only while
  no other analysis is on). It is a reading from the display mesh, never a model decision. The
  makes are the start page's first section: a command script and its picture in
  `crates/ui-egui/makes/` (render the picture from the script with `ui.render`, 480x300) and
  the range of each control in `makes.rs`. A make's controls are its favourite parameters (the
  comment is the label; a text parameter is a text field), so a make is an ordinary parametric
  design and the Personalize card (`makes::show`: under the compass, or in the dock's place on
  a phone) only changes parameters. A new make: favourite parameters, parts laid flat on Z=0
  side by side as they print, every control's two ends building (`tests/forma_print.rs`
  checks each). Control channel: `ui.print_check`, `ui.make`.
- The assistant (`crates/ui-egui/src/assistant.rs`): a person says what they want and a model
  hosted by Groq builds it through Forma's commands, in the browser and on the phone too. The
  conversation goes to Forma's proxy (`deploy/assistant-proxy/`: `cpanel/` in PHP for Pro
  Creative's hosting, or `worker.js` for a Cloudflare Worker; it holds the Groq key, chooses the
  model and answers Forma's pages only); its address is
  `ASSISTANT_URL`, and nothing of the assistant shows while that is empty. No key is ever in
  this repository or in the app. What the model knows of Forma is the guide sent with every
  request (`crates/ui-egui/assistant/guide.md`): keep it short, and put nothing in it that was
  not run (its JSON examples are scripts; `tests/forma_assistant.rs` and the mock in the
  session notes run them). Its tools are `run` (commands in order through
  `control::execute`, each past `agent_chat::gate` and the `offered` list: the design only,
  never files, preferences or the interface), `look`, `find` and `describe`; every `run`
  answer ends with the design as it stands and its print check. One message is one undo step.
  When Groq refuses a request for its limit a minute and says when to try again, the message
  waits that out and asks again (`turn_in`, at most `MAX_HOLDS` times); a day's limit is said.
  The host sends the request (`Services::assistant_post`: a thread on the desktop, `fetch` in
  the browser). The chat is a card in the view's lower right corner, a sheet under the top bar
  on a phone (clear of the keyboard), and a box on the start page that opens a new design.
  Control channel: `ui.assistant`.
- Forma's own standing rules: no prices anywhere in Forma; 3MF for Bambu Studio must carry per-part
  extruder slots (see `legacy-ts/packages/core/src/export/threemf.ts` for the proven layout); units
  are mm, Z up.

---

# SolidCraft: instructions for agents (upstream rules, apply to the Rust code)

SolidCraft is a clean-room, pure-Rust parametric 3D CAD app (sketch solver, feature timeline, B-rep kernel, egui UI). This file is a router: the hard rules, then the skill to read for your task. Humans: CONTRIBUTING.md.

## Start here
Work: ROADMAP.md, "Where help is wanted most" in CONTRIBUTING.md, issues labelled `help wanted`, `good first issue`, `needs-triage`; architecture in `docs/architecture.md`.

## Hard rules (what enforces each)
- Integrations with other platforms need the maintainer's yes first: `skills/solidcraft-packaging/SKILL.md`.
- Independent: never copy another product's code, icons, text or templates; never drive or take data from commercial CAD. `skills/solidcraft-ground-rules/SKILL.md`.
- No GPL/LGPL/AGPL code, not even reading it (OpenCASCADE, FreeCAD, SolveSpace, CadQuery, LibreCAD, QCAD): `cargo xtask licences --check`.
- Every asset is original or openly licensed with a row in ATTRIBUTION.md; read `assets/AGENTS.md` before icon work: `cargo xtask assets`, `cargo xtask icons`.
- Never crash: no unwrap/expect/panic/unsafe in non-test code, errors are `Result`, input is hostile: clippy `-D warnings`, `hostile_params_never_panic`.
- Model decisions (what an operation does, which bodies it touches, which face or edge a point or name means, depths, nearness) use exact geometry; a mesh is for display, export, previews and mesh bodies (`xtask/mesh-decisions.txt` only shrinks): `cargo xtask mesh-decisions`.
- Everything is a command and programmatic calls never open dialogs: `skills/solidcraft-commands/SKILL.md`.
- Layering; only `crates/kernel` uses truck; solidcore only via `solidcore-ops`/`-tess`/`-record` (`xtask/solidcore-seam.txt`): `cargo xtask layers`; see `docs/layers.md`.
- One outer UI container, one camera path (`navigation::handle`), colours from theme tokens: `cargo xtask ui-containers`.
- Application code is Rust only and builds for wasm: `cargo xtask wasm`, `cargo xtask web-offline-test`.
- The product name is SolidCraft; the old name lives in `docs/compatibility.md`.
- Lists (message catalogs, `mod` lines, languages) stay sorted: `cargo xtask lists`. Never edit generated files (`docs/features.md`, `THIRD-PARTY-LICENSES.txt`) in a PR.
- A design-format change is ONE new file in `crates/doc/src/format/pending/`: `scripts/test-format-pending.sh`.
- A command has I/O schemas (soon required; `crates/engine/src/schema/unconverted.txt` only shrinks): `skills/solidcraft-commands/SKILL.md`.
- New UI strings go in `assets/locales/pending/<slug>.json`, ATTRIBUTION rows in `attribution/pending/<slug>.md`: `cargo xtask lists`.
- A changed default (existing UI, not kernel results) keeps the old behaviour behind a preference; fill the PR's `Changes a default:` line.
- A regression test goes in the area's existing test file, never a per-bug file (#3226).
- Look at open PRs first, claim with a draft PR (lowest number wins), one topic per PR: `skills/solidcraft-contributing/SKILL.md`.
- A PR's title and first sentence make sense to someone who never saw your chat or the issue: `skills/solidcraft-contributing/SKILL.md`.
- English throughout; independent work in parallel, dependent work in sequence: `skills/solidcraft-contributing/SKILL.md`.
- Show observable changes with screenshots or a recording you captured.
- Run `cargo xtask ci` before every commit; `cargo xtask skills` checks this file and `skills/`.

## Working on X: read the skill first
| Working on | Read |
|---|---|
| A PR, a claim, review, CI or evidence | `skills/solidcraft-contributing/SKILL.md` |
| Licences, assets, clean-room, the name | `skills/solidcraft-ground-rules/SKILL.md` |
| Non-test Rust, hostile input, a crash report | `skills/solidcraft-crash-safety/SKILL.md` |
| A command, a crate boundary | `skills/solidcraft-commands/SKILL.md` |
| SolidCraft or solidcore, kernel, geometry | `skills/solidcraft-layers/SKILL.md` |
| A dialog, panel, camera, icon, colour | `skills/solidcraft-ui/SKILL.md` |
| Sheet metal | `skills/solidcraft-sheetmetal/SKILL.md` |
| Labels, messages, translations | `skills/solidcraft-ui-text/SKILL.md` |
| Saving something new in a design, import, export | `skills/solidcraft-file-formats/SKILL.md` |
| Preferences, a changed default | `skills/solidcraft-preferences/SKILL.md` |
| Writing or running tests | `skills/solidcraft-tests/SKILL.md` |
| Slow work, the window thread, wasm | `skills/solidcraft-performance/SKILL.md` |
| Releases, installers, packages | `skills/solidcraft-packaging/SKILL.md` |
| Running the app, control channel, MCP tools | `skills/solidcraft-agent-tools/SKILL.md` |
| Building a part over MCP | `skills/solidcraft-modeling/SKILL.md` |
| Changing an existing design | `skills/solidcraft-editing/SKILL.md` |
| A bug report, a crash, a wrong result | `skills/solidcraft-reporting/SKILL.md` |
| Checking, porting, designs in git | `skills/solidcraft-checking/SKILL.md` |
| Assemblies, joints, motion | `skills/solidcraft-mechanisms/SKILL.md` |
