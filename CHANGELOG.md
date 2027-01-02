# Changelog

All notable changes to this project will be documented in this file.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.0.0/),
and this project adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [Unreleased]

## [0.13.1](https://github.com/SunDoge/plico/compare/v0.13.0...v0.13.1) - 2027-01-02

### Added

- *(desktop)* expose session monitoring status and system idle time

### Other

- update Cargo.lock dependencies

## [0.13.0](https://github.com/SunDoge/plico/compare/v0.12.0...v0.13.0) - 2026-12-29

### Added

- *(website)* add Nova gallery variants and state-preserving theme previews

### Fixed

- *(wayland)* group global shortcuts under a stable portal app ID
- *(windows)* restore hotkey, surface and Bevy builds
- *(text)* preserve fractional advances and uniform line heights on Linux
- *(shell)* compile and exercise desktop integration tests
- *(tree)* retain the numeric text fade with reduced motion
- *(ci)* pass Rust 1.101 checks and unblock Cargo dependency updates
- *(tree)* select the full password on double-click even when revealed

### Other

- [**breaking**] compose widget APIs and consolidate shared backends
- share atlas lifecycle, mobile gesture handling and IME queries
- *(renderer)* accelerate SVG shadows and blurs using alpha coverage
- *(renderer)* share spatial index for damage expansion and opaque occlusion
- merge main into feat/plico-ui for Plico 0.12.0
- *(wgpu)* preserve Vulkan swapchain images by default on Linux
- *(tree)* retain keyed grid cells across reflow and scrolling
- *(tree)* virtualize collections, narrow invalidation and reuse image decodes
- *(ui)* enforce Rust UI contracts and add virtual list CPU budgets
- *(tree)* group component inputs in borrowed props and keep local state explicit
- *(wgpu)* share window presentation strategy and reuse DXGI and Metal targets
- *(wgpu)* reuse X11 Vulkan images and adapt redraws to disjoint damage
- *(wgpu)* draw directly to Vulkan BGRA surfaces and cull opaque image coverage
- *(wgpu)* clip partially occluded draws to visible regions
- run native checks with mise and orchestrate website builds with Anvix

## [0.12.0](https://github.com/SunDoge/plico/compare/v0.11.0...v0.12.0) - 2026-12-28

### Fixed

- *(shell)* require zbus 5.19.1 for the D-Bus security backport

### Other

- *(ui)* [**breaking**] retire legacy image and widget APIs and trim dependencies
- Merge pull request #135 from SunDoge/fix/zbus-audit

## [0.11.0](https://github.com/SunDoge/plico/compare/v0.10.2...v0.11.0) - 2026-12-24

### Added

- *(tyle)* generate low-level UI bindings and reuse package syntax and SDK on reload
- *(tyle)* integrate native widget bindings, Material components and Gallery tests
- *(website)* redesign the component library, add guides and split WASM runtimes
- *(desktop)* gate and register native services and use UserNotifications on macOS
- *(ui)* add Nova controls and interruptible overlay motion
- *(tree)* expose pointer tracking, focus updates and scroll viewport responses
- *(tyle)* distribute Radix controls as a Git package with native primitives
- *(website)* bring the SvelteKit component site into the Anvix workspace

### Fixed

- *(ci)* align WebGL blit uniforms and enable Windows single-instance checks
- *(win32)* present resized content during maximize and restore
- *(scroll)* keep thumb drags continuous as virtual rows are measured

### Other

- *(host)* [**breaking**] retire plico-dev and opt in to typed services
- *(ui)* bind optional widget and host capabilities at construction
- merge main into feat/plico-ui and resolve list and lockfile conflicts
- *(widgets)* bind optional editing and image capabilities on demand
- *(wgpu)* reuse retained frame and readback storage across small resizes

## [0.10.2](https://github.com/SunDoge/plico/compare/v0.10.1...v0.10.2) - 2026-12-21

### Added

- *(desktop)* register host services explicitly and split optional Linux dependencies
- *(ui)* add platform-aware desktop header bars and drag regions
- *(material)* add Material 3 controls and Android weather demo
- *(ui)* refine desktop controls and use native macOS context menus
- *(ui)* add the desktop design system and adaptive controls

### Fixed

- *(renderer)* share exact capsule coverage across GPU and glass shaders
- *(shell)* handle double clicks on custom Linux title bars
- *(window)* preserve native shadows, constrain windows to work areas and handle opaque X11 popups
- *(win32)* keep frameless maximize in the work area and handle title bar double-clicks
- *(wgpu)* gate cached view inspection on window tests

### Other

- *(text)* decouple layout contracts from native shaping backends
- *(wayland)* decouple the driver from Tree and remove redundant clipboard dependencies
- *(ui)* share control actions, scrolling layouts and mobile gestures
- update Cargo.toml dependencies

## [0.10.1](https://github.com/SunDoge/plico/compare/v0.10.0...v0.10.1) - 2026-12-20

### Added

- *(window)* run the macOS desktop host on AppKit and unify native frame scheduling
- *(window)* ship native Wayland window backend
- *(tree)* animate resolved layout bounds and keyed positions with FLIP
- *(nex)* add Rio terminal workspace and optimize animated surfaces
- *(windows)* replace Winit with the native Win32 desktop driver
- *(windows)* add opt-in native Win32 window backend
- *(linux)* use native X11 and Wayland window drivers without Winit
- *(shell)* pace Wayland frames using presentation feedback and GPU completion
- *(desktop)* blend WGSL glass with native window backdrops
- *(tree)* let text inputs opt out of IME composition
- animate matched surfaces, arbitrate multitouch and check GPU frame budgets
- *(tree)* add retained transitions, motion budgets and drag arbitration
- *(tree)* expose asynchronous native dialogs on Ui
- *(mobile)* replace Winit with native Android and UIKit hosts
- *(terminal)* add incremental search, optimize row rendering and persist Nex glass settings
- *(video)* add bounded deadline-based live frame playout

### Fixed

- preserve subpixel text motion during placement and scrolling
- *(tree)* restore liquid lens feedback for slide to confirm
- *(tree)* align positioned children with rounded parent edges
- *(tree)* stabilize text layout during Liquid Glass animations
- *(ci)* test native shells and synchronize scroll replay shader readiness

### Other

- *(cli)* share command assertions and icon workspace setup
- *(cli)* link one integration suite and share command diagnostics
- *(cli)* share formatter idempotence and rustfmt checks
- *(cli)* resolve rustfmt once per batch and improve UI chain wrapping
- *(input)* share synthetic primary mouse drag phases across harnesses
- *(input)* share synthetic IME preedit and commit events across harnesses
- share clipboard gestures, rich text samples and selection assertions
- *(editor)* split rich text scenarios and share host frames and clipboard fixtures
- distinguish missing and ambiguous controls and share GPU setup
- *(input)* share coordinate conversions and semantic clicks
- *(input)* centralize event responses, IME snapshots and semantic leaf construction
- *(builders)* share typed field setters across host and widget crates
- *(renderer)* share frame drawing and report failures at the call site
- *(tree)* centralize strict semantic queries and layout-aware input steps
- *(input)* unify primary modifiers, Wayland seat lookup and compositor fixtures
- *(platform)* derive effect replies from their request
- *(renderer)* share scene transforms and color pipeline setup
- *(input)* share synthetic event constructors across tests and examples
- *(renderer)* share scene-space drawing defaults and GPU replay fixtures
- *(markdown)* share stream defaults and link a single integration suite
- *(testing)* share TreeTester event, semantic action and motion steps
- *(native)* share Linux hotkey symbols between X11 and the desktop portal
- *(gallery)* share touch input, timed clicks and presence checks
- *(accessibility)* centralize state names and native role mapping
- *(text)* shape portable paragraphs and ellipsis candidates from one style key
- *(wgpu)* reuse nested fragment ranges during shared scene preparation
- *(renderer)* reuse symmetric contours and stabilize text density during popup scaling
- *(shell)* share file watch change and subscription failure assertions
- *(shell)* unify file chooser options and parented dialog cancellation
- *(shell)* remove unreachable desktop decoration and display waits from the fallback host
- *(shell)* remove unreachable desktop branches from fallback host
- *(window)* share standalone desktop loop and host selection
- *(desktop)* record frame stages and avoid Wayland pipeline churn
- *(shell)* pipeline one animation frame on high-refresh Wayland outputs
- *(tree)* declare fixed widget capabilities and standard casts together
- *(tree)* declare fixed widget capabilities without repeating trait methods
- *(tree)* reuse modal resolution across focus, accessibility and embedded views
- *(tree)* encapsulate widget storage and callback handoff
- *(tree)* centralize typed widget lookup on retained nodes
- *(tree)* share a stateless view type across desktop and tree fixtures
- *(tree)* reuse builder setters for parameterless flags and variants
- *(tree)* share optional keyed specs and self-mounting widgets
- *(tree)* compare and update retained field groups from a single field list
- *(mobile)* share drag tracking, snap selection and wheel spring integration
- *(tree)* share anchored picker and menu placement defaults
- *(gallery)* link page contracts once and use shared TreeTester actions
- *(tree)* share retained field updates and reuse size and alignment builders
- *(tree)* share typed single-field setters across widget builders
- *(tree)* reuse measured paragraphs and unify byte cache eviction
- *(wgpu)* share checked pixel reads, solid uploads and renderer fixtures
- *(wgpu)* share ordered batching across passes and atlas tiles
- *(wgpu)* share incremental replay, clip references and gradient sampling
- *(wgpu)* share paragraph placement and device quad construction across render paths
- *(wgpu)* share upload and readback row layouts across hosts
- *(wgpu)* share RGBA fixtures and odd-sized mip patterns
- *(gpu)* share adapter requirements and isolated renderer fixtures
- *(wgpu)* share quad instance geometry and shader defaults
- *(text)* share font registration and simplify native paragraph dispatch
- *(wgpu)* share scene and draw readback helpers across GPU suites
- *(wgpu)* share RGB and RGBA rectangle fixtures across replay tests
- *(wgpu)* share 2D texture allocation across integrations and probes
- *(wgpu)* track retained fragment damage independently on view redraws
- *(wgpu)* reuse sparse box instance ranges on direct view redraws
- *(wgpu)* draw full RGBA8 scenes directly into matching views
- *(wgpu)* skip small occluders and share straight contour distances
- *(wgpu)* fuse adjacent box fills and borders and specialize continuous corners
- *(terminal)* reuse headless input and selection gesture fixtures
- *(terminal)* share click, drag and cancellation sequences

## [0.10.0](https://github.com/SunDoge/plico/compare/v0.9.2...v0.10.0) - 2026-12-15

### Added

- *(tree)* [**breaking**] unify virtual lists under each

### Other

- *(cli)* [**breaking**] simplify development commands and move packaging to Anvix

## [0.9.2](https://github.com/SunDoge/plico/compare/v0.9.1...v0.9.2) - 2026-12-15

### Other

- *(tree)* route wheel events through retained parents and reserve child fragments
- *(wgpu)* reuse bounded damage selection storage between passes

## [0.9.1](https://github.com/SunDoge/plico/compare/v0.9.0...v0.9.1) - 2026-12-15

### Added

- *(editor)* add minimap, sticky scopes and incremental document indexes
- *(text)* extract native paragraph services and fall back to Parley per paragraph
- *(tree)* add live motion, ordered flow culling and interactive controls
- *(text)* add grapheme wrapping, fixed metrics and frame diagnostics
- *(tree)* virtualize borrowed slices with each and share enclosing scroll viewports
- *(wgpu)* support on-demand surface acquisition on Vulkan and DX12
- *(ios)* bridge UIKit text input, accessibility, gestures and feedback

### Fixed

- *(ci)* restore shared release baseline and lint fixed pixel chunks

### Other

- *(merge)* integrate main with native text and iOS support
- reuse retained layout and scene data and reduce Vulkan redraw work
- reuse layout and text measurements and cull offscreen scene replay
- *(tree)* reuse variable row measurements storage across resizes
- *(wgpu)* avoid rewriting frame uniforms when only the clear color changes

## [0.9.0](https://github.com/SunDoge/plico/compare/v0.8.1...v0.9.0) - 2026-12-13

### Added

- *(gallery)* add interaction studio and interruptible motion
- *(shell)* expose current monitor dimensions to window extensions
- *(shell)* change native window stacking levels at runtime
- *(cursor)* allow hovered widgets to hide the system pointer
- *(video)* probe VA-API DMA-BUF output and Vulkan compatibility

### Fixed

- *(lvgl)* preserve retained widget updates on ESP32
- *(ci)* scope shell test imports and share GPU key fixtures
- *(shell)* dispatch occlusion changes even when window geometry is stable
- *(shell)* restore explicit X11 window levels after mapping

### Other

- *(cli)* share operator child formatting rules
- *(gallery)* consolidate preview and diff coverage
- *(editor)* replace historical timing loops with deterministic regressions
- *(renderer)* remove the legacy layout and paint pipeline
- *(core)* remove the legacy style and node model
- *(markdown)* share selection and navigation fixtures
- *(native)* keep only the local X11 hotkey adapter
- replace old text timing loops with cache regressions
- retire superseded widget and native text experiments
- *(wgpu)* [**breaking**] retire experimental scroll pixel copying
- *(terminal)* [**breaking**] replace legacy widget events with typed reports
- *(core)* [**breaking**] retire the legacy motion runtime
- share headless input dispatch and fixture updates
- *(renderer)* retire decode and text timing loops
- *(shell)* remove legacy window file drop dispatch
- *(shell)* share native webview host helpers
- *(renderer)* consolidate GPU comparison fixtures
- *(shell)* share native window lifecycle paths
- *(shell)* share pointer translation and wake scheduling
- replace media and watcher timing loops with regressions
- *(shell)* share native effect and popup completion paths
- retire historical timing loops for core controls
- *(shell)* share AccessKit node projection
- *(terminal)* share input and clipboard fixtures
- *(terminal)* [**breaking**] replace legacy attributes with typed configuration

## [0.8.1](https://github.com/SunDoge/plico/compare/v0.8.0...v0.8.1) - 2026-12-09

### Other

- *(tooling)* share generated Lucide SVG markup
- *(benchmarks)* share allocation counters across CPU probes
- *(tests)* share editor and renderer test fixtures
- *(renderer)* share text clipping and ellipsis logic
- *(shell)* share performance HUD metric drawing
- trace native startup stages

## [0.8.0](https://github.com/SunDoge/plico/compare/v0.7.2...v0.8.0) - 2026-12-08

### Added

- *(cli)* make retained starter capture and record scenarios
- *(fmt)* format owned builder children structurally
- *(gallery)* migrate the diff viewer to the retained tree
- *(tree)* migrate Gallery window zoom example
- *(tree)* migrate horizontal scrolling to retained previews
- *(lvgl)* mount retained widgets directly in both demos
- *(tree)* add layout-transparent component identity
- *(tree)* migrate Markdown chat and inline link previews
- *(gallery)* migrate streaming markdown to the retained tree
- *(tree)* migrate animated vector previews
- *(tree)* restore gallery theme transitions on retained scenes
- *(tree)* shape styled paragraph spans in retained text
- *(gallery)* migrate animated images to the retained tree
- *(tree)* migrate visual text editing and clipboard tests
- *(tree)* reuse TextBuffer for retained text editing
- *(preview)* replay scripted input on the retained tree
- *(tree)* host native web views in the retained tree
- *(tree)* migrate progress and activity indicators
- *(tree)* migrate inline feedback and live logs
- *(tree)* migrate scroll visibility and focus reveal
- *(tree)* migrate cursor hit testing and scrollbar dragging
- *(tree)* migrate alert dialogs and their interaction tests
- *(tree)* migrate checkbox states and select-all groups
- *(gallery)* render the first retained component previews on desktop and web
- *(tree)* follow host display preferences and safe areas
- *(web)* [**breaking**] run split WASM widgets on the retained tree

### Fixed

- *(cli)* track UI context in split pane callbacks
- *(cli)* format retained widget content callbacks
- *(cli)* scope formatter rules to owned UI bindings
- *(cli)* keep compact UI formatting within its line budget
- *(cli)* resolve retained child context before formatting
- *(cli)* preserve syntax boundaries in retained formatting
- *(fmt)* preserve vertically wrapped builder closures
- *(ci)* check retained runtime boundaries and clear lint errors
- *(ci)* repair retained migration integration checks
- *(editor)* preserve diff gutter drag through virtual scrolling
- *(macros)* scope direct UI calls and track only view callbacks
- *(renderer)* preserve raster coverage for compact continuous boxes
- *(text)* restore single-line ellipsis in retained views
- *(tree)* reconcile virtual rows after scrolling

### Other

- *(examples)* retire legacy children syntax probes
- *(cli)* format retained children from a single syntax tree
- *(ui)* [**breaking**] complete the retained Tree migration
- *(examples)* migrate water and task service to tree
- *(editor)* migrate editable diff to the retained tree
- *(lvgl)* [**breaking**] remove the legacy engine adapter
- *(ui)* [**breaking**] remove legacy runtime and FLTK backend
- *(video)* present clocked frames with the retained API
- *(video)* migrate system media previews to the retained tree
- *(renderer)* render continuous box fills and borders analytically
- *(tree)* migrate native editor and video hosts
- *(gallery)* retire the immediate 2048 view
- *(gallery)* use retained component previews across desktop and web
- *(web)* use CSS-space wheel deltas for scroll previews

## [0.7.2](https://github.com/SunDoge/plico/compare/v0.7.1...v0.7.2) - 2026-12-07

### Added

- *(cli)* switch plico new starter to plico-tree, add PreviewScenario::render_tree and docs
- *(tree)* add plico-tree open retained widget core with owned builders

## [0.7.1](https://github.com/SunDoge/plico/compare/v0.7.0...v0.7.1) - 2026-12-06

### Other

- *(backend)* skip idle GPU planning and defer busy drawable cleanup
- *(image)* decode JPEG thumbnails at reduced resolution

## [0.7.0](https://github.com/SunDoge/plico/compare/v0.6.0...v0.7.0) - 2026-12-02

### Added

- *(widgets)* display and update shared RGBA bitmap frames
- *(runtime)* deliver native lifecycle events to apps and services
- *(video)* mount browser playback in declarative Gallery views
- *(video)* present clocked bitmaps in a declarative Gallery player
- *(ui)* support bounded image thumbnails and arrival fades
- *(motion)* share cubic bezier easing across native and scripted animations
- *(profiling)* correlate native frame cadence with backdrop work and autoplay phases
- *(motion)* animate retained icon and image replacements
- *(motion)* expose single-axis draggable springs and snap points
- *(inspector)* display sampled frame costs and monitor budget
- *(render)* preserve fractional DIP recording viewports
- *(mobile)* follow Android predictive back in routed pages
- *(android)* route system back through overlays and navigation
- *(mobile)* propagate window safe areas across layout and overlays
- *(accessibility)* deliver live-region updates per screen reader session
- *(accessibility)* expose alerts, logs and bulk Bun inspection
- *(ui)* display self-contained network SVG images
- *(ui)* add gesture routing and zoomable mobile content
- *(platform)* support lazy native drag transfers and clipboard format discovery
- *(calendar)* port the meeting picker and synchronize controlled dates
- *(focus)* theme keyboard rings and reveal them at scroll edges
- *(disclosure)* keep keyboard focus visible inside clipped headers
- *(menu)* add themed submenus and shared card commands
- *(gallery)* port MyGO custom select, tabs and switch examples
- *(gallery)* port the MyGO document toolbar and expose radio check state
- *(drawing)* trim vector strokes by arc length for animated marks
- *(runtime)* observe viewport coverage across transformed clips
- *(motion)* support free two-axis drags and point snapping
- *(runtime)* sample mobile drags independently of presentation frames
- *(inspector)* expose element picking across tabs
- *(inspector)* preview right-to-left layouts from the toolbar
- *(inspector)* retain and display declaration issues
- *(game)* run fixed-step games in interactive drawing views
- *(game)* render pixel-aligned worlds through a clipped 2D camera
- *(drawing)* expose themed conic gradient path fills
- *(runtime)* wake mounted component scopes on async completion
- *(clipboard)* clear only the owning X11 process selection
- *(runtime)* expose window occlusion to components
- *(testing)* drive context menus and clipboard commands headlessly
- *(collection)* align row multiselection and viewport paging
- *(testing)* drive and inspect native text composition from Bun
- *(testing)* send modifiers with pointer commands
- *(input)* navigate and delete words across scripts
- *(ui)* preserve card selection and editable label activation
- *(chart)* sample streaming waveforms at device pixel density
- *(ui)* port the searchable command palette
- *(android)* route mobile switch and wheel haptics to the host
- *(runtime)* preserve drag capture and route cross-axis touch scrolling
- *(ui)* port mobile navigation and anchored popover interactions
- *(gallery)* add Sakuga motion components and previews
- *(web)* publish preview variants and size optimized WASM
- *(profiling)* graph frame cadence and analyze slow frames with Perfetto
- *(shell)* support directory hints and opt-in watch polling
- *(shell)* watch changes within named filesystem roots
- *(shell)* release lazy X11 clipboard offers on ownership loss
- *(clipboard)* protect Windows selections with native ownership
- *(terminal)* navigate shell prompts and move input cursor on Alt-click
- *(render)* preview compositions on the video decoder worker
- *(video)* play seekable media from desktop memory
- *(video)* stream browser media from URLs and preserve caller-owned blobs
- *(video)* decode animated PNG frames on demand
- *(video)* decode in-memory media with the browser player
- *(video)* play indexed animated GIFs on native and WebAssembly
- *(video)* pace bounded and predecoded frame sources

### Fixed

- *(web)* suspend hidden video and relay display preferences to guests
- *(editor)* compile synchronous live diffs on wasm
- *(editor)* retain rich clipboard attachment images across editors
- *(input)* preserve visual selections and composition on pointer placement
- *(menu)* preserve legible icon and command colors across states
- *(menu)* align mark and icon columns per popup level
- *(menu)* share multiword keyboard search across in-window menus
- *(mobile)* anchor Material ink to the original contact
- *(runtime)* preserve custom toggle faces on hover
- *(runtime)* suspend loading frames outside the visible area
- *(tooltip)* suppress opener hints across native menu completion
- *(tooltip)* suppress opener hints across popup dismissal
- *(input)* preserve caret columns and refine grapheme backspace
- *(input)* extend pointer selections by word and paragraph
- *(tree)* preserve disclosure focus and refresh uncached outlines
- *(sheet)* arbitrate nested touch drags by axis and hit path
- *(menu)* deliver outside presses to the next control
- *(widgets)* align indicator motion and numeric control interactions
- *(tooltip)* prioritize the most recently changed anchor
- *(collection)* share the one-second typeahead boundary
- *(slider)* resolve coincident range thumbs from drag direction
- *(ui)* preserve explanations for disabled controls and menu items
- *(runtime)* project pinch and pan into zoomed content coordinates
- *(video)* restart native playback when seeking from an ended frame
- *(video)* keep muted browser playback advancing in WebKit
- *(slider)* settle computed values between step boundaries

### Other

- *(rendering)* [**breaking**] unify fractional presentation transforms
- *(renderer)* use typed error assertion for invalid raster storage
- *(testing)* reuse exposed nodes across semantic queries
- *(loading)* draw axis-aligned indicators as rounded primitives
- *(testing)* avoid copying the semantic tree after Bun input commands
- *(testing)* advance virtual frames without cloning semantic trees
- *(gallery)* move component regressions to Bun
- *(tooling)* unify workspace testing on Bun
- *(shell)* reconcile filesystem notices incrementally
- *(web)* exercise GameView inputs with the shared Gallery build
- *(gallery)* run WebGL component interactions in browser CI
- *(video)* exercise the browser media suite in Firefox
- *(test)* isolate the video example desktop dependencies

## [0.6.0](https://github.com/SunDoge/plico/compare/v0.5.0...v0.6.0) - 2026-11-30

### Added

- *(web)* publish the complete WASM component preview catalog
- *(gallery)* expose focused component previews in the browser

### Fixed

- *(ui)* keep slider thumbs whole at track endpoints
- *(web)* render Gallery shader effects on browser backends

### Other

- *(backend)* experiment with reusing scroll viewport pixels
- *(backend)* [**breaking**] remove redundant runtime environment flags
- *(web)* keep Gallery smoke scrolling on the sidebar

## [0.5.0](https://github.com/SunDoge/plico/compare/v0.4.6...v0.5.0) - 2026-11-30

### Added

- *(editor)* map code editor IME geometry through diff rows
- *(editor)* expose rich text IME range and point geometry
- *(editor)* serve UTF-16 document queries across composition
- *(a11y)* project shaped input geometry to accessibility ranges
- *(framework)* expand MyGO component coverage and desktop integration
- *(widgets)* align stepped slider ticks and reachable values with MyGO
- *(widgets)* add flow dividers, spacers and scroll containers
- *(ui)* support named avatars, cover-fit photos and colored badges
- *(ui)* add customizable combobox and share suggestion navigation
- *(ui)* add composable tree base controls
- *(ui)* add text input bases and adaptive text areas
- *(input)* hand native touch drags to the desktop event loop
- *(layout)* resolve sticky percentages against each scrollport
- *(layout)* pin sticky content to the logical trailing edge
- *(layout)* support sticky footers and opposing vertical insets
- *(input)* report actual UTF-16 ranges for IME queries
- *(widgets)* share cursor declarations across interactive controls
- *(a11y)* expose numeric control steps to native accessibility
- *(widgets)* align SVG icon sizing, masking and rotation with MyGO
- *(renderer)* support grayscale sampling for images and icons
- *(media)* share image fitting and intrinsic sizing across bitmaps and SVG
- *(a11y)* publish editor text ranges and accept accessible selections
- *(a11y)* route accessibility text replacements to editors
- *(ui)* add accessible annotations to drawn menu commands
- *(ui)* draw split button focus above joined segments
- *(input)* align MyGO text input length and paste policies
- *(ui)* add composable selection control bases
- *(desktop)* add Signal Desk and refine reusable controls
- *(inspector)* trace inherited typography to its declaring element
- *(inspector)* inspect and copy declared style rules
- *(inspector)* pick live elements without activating controls
- *(inspector)* highlight hovered element boxes over live content
- *(inspector)* inspect and copy computed box geometry
- *(inspector)* overlay resolved grid tracks and gaps
- *(inspector)* visualize flex gaps over live content
- *(inspector)* inspect and copy grouped element properties
- *(inspector)* copy selected element subtrees to the clipboard
- *(inspector)* render compact syntax-colored element rows
- *(inspector)* show folded markup and selectable closing tags
- *(inspector)* find and reveal elements with scoped keyboard shortcuts
- *(inspector)* navigate and reveal the selected element ancestry
- *(widgets)* dock a live element inspector alongside application content
- *(input)* support custom native drag images and hotspots
- *(input)* negotiate native drops and transfer HTML and PNG
- *(input)* support touch holds for in-window value drags
- *(input)* resolve IME geometry from the displayed editor layout
- *(runtime)* route IME document queries to focused editors
- *(runtime)* resolve layout cursors independently of click targets
- *(widgets)* configure suggestion field focus and sizing
- *(widgets)* route token field focus to its draft editor
- *(widgets)* synchronize themed disclosure state and share chevron drawing
- *(widgets)* bind sidebar choices to stable item IDs
- *(ui)* share toast lifecycle and support custom tooltip content
- *(ui)* share disclosure motion and isolate accordion header navigation
- *(ui)* align tab underline and share glass tab selection
- *(a11y)* project custom editor character geometry
- *(ui)* align form direction and decimal validation with MyGO
- *(ui)* route editor validation through form fields
- *(ui)* present annotated commands in native menus
- *(ui)* follow window appearance in primary buttons
- *(ui)* align button menu activation and split controls with MyGO
- *(ui)* add composable cascading menus
- *(ui)* add composable overlay control bases
- *(input)* bridge native IME to application-owned editors
- *(ui)* align MyGO feedback indicator family
- *(motion)* add reusable demo motion primitives
- *(desktop)* report session lock and suspend events
- *(desktop)* add opt-in window diagnostics recording

### Fixed

- *(layout)* account for margins when pinning sticky content
- *(input)* anchor IME and focus scrolling to the selection head
- *(wgpu)* smooth liquid glass capsule edges
- *(runtime)* gate native surface helpers on native targets
- *(ci)* restore Markdown, Android and workspace checks
- *(widgets)* report breadcrumb choices only on activation
- *(widgets)* inherit reading direction in split and collection controls
- *(input)* validate completed drags against the offered operations
- *(input)* preserve composition in bounded native IME snapshots
- *(widgets)* expose discrete saturation percentages to accessibility
- *(widgets)* align color channel input with gradient tracks
- *(a11y)* route time segment adjustments through their step handlers
- *(widgets)* discard unconfirmed calendar navigation on close
- *(forms)* activate toggles and focus custom editors from captions
- *(widgets)* tokenize bound drafts and localize tag removal
- *(widgets)* publish composed numeric values in the interaction frame
- *(widgets)* focus find on open and localize match status
- *(widgets)* align alert sizing and default action focus with MyGO
- *(router)* retain nearest mounted history pages
- *(widgets)* preserve keyboard interaction for empty suggestion lists
- *(menu)* align navigation and hints for unavailable commands
- *(ui)* move pointer focus to the dropped glass tab
- *(shell)* use backend drag image coordinate units

### Other

- *(framework)* [**breaking**] unify authoring and host APIs
- update Cargo.toml dependencies
- *(framework)* improve showcase rendering and desktop components
- resolve clippy warnings in widget and runtime code
- *(shell)* name the recorded placement commit type

## [0.4.6](https://github.com/SunDoge/plico/compare/v0.4.5...v0.4.6) - 2026-11-24

### Added

- *(preview)* record scripted preview scenarios to MP4
- *(ui)* add Liquid Glass components and retained motion
- *(shell)* add platform context menu presentation

## [0.4.5](https://github.com/SunDoge/plico/compare/v0.4.4...v0.4.5) - 2026-11-23

### Added

- *(wasm)* integrate the Rust guest and native host

### Fixed

- *(runtime)* improve component behavior and regression coverage

### Other

- *(tooling)* streamline the native preview feedback loop

## [0.4.4](https://github.com/SunDoge/plico/compare/v0.4.3...v0.4.4) - 2026-11-20

### Added

- *(android)* add native host with IME support and shared platform contracts
- *(android)* showcase widgets and shaders and fix duplicate labels

## [0.4.3](https://github.com/SunDoge/plico/compare/v0.4.2...v0.4.3) - 2026-11-17

### Added

- *(testing)* add incremental differential verifier
- *(testing)* add high-level UI tester
- *(backend)* upgrade NSH and harden accessibility
- *(core)* expand rendering and UI test foundations

### Fixed

- *(linux)* bundle FreeType for native text
- *(input)* map revealed password pointer positions
- stop toggle clips from cutting checkbox corners

### Other

- *(linux)* make bundled FreeType opt-in
- make wgpu the sole rendering backend

## [0.4.2](https://github.com/SunDoge/plico/compare/v0.4.1...v0.4.2) - 2026-11-15

### Added

- *(core)* add memoized subtrees and timelines
- *(backend)* use native desktop window frames
- *(backend)* add pure Rust Linux client-side frames
- *(backend)* support runtime window decorations

### Fixed

- *(backend)* delegate Linux window contours

## [0.4.1](https://github.com/SunDoge/plico/compare/v0.4.0...v0.4.1) - 2026-11-13

### Added

- *(style)* default framework corners to continuous
- *(renderer)* add fixed gaussian glass fast path
- *(profiling)* expose backdrop sharing costs
- *(profiling)* correlate complete frame work

### Fixed

- *(runtime)* decouple native simulations from paint frequency
- *(style)* align scrollbars and glass corners
- *(renderer)* sample blur beyond surface bounds
- *(ci)* enforce workspace clippy before push

### Other

- *(renderer)* retire skia from mainline validation

## [0.4.0](https://github.com/SunDoge/plico/compare/v0.3.2...v0.4.0) - 2026-11-12

### Added

- *(widgets)* align MyGO styling and keyboard semantics
- port MyGO runtime and rendering improvements
- *(video)* add external GPU surface interop
- *(recipes)* record renderer stages in visual recipes
- *(ui)* refine native interaction feedback
- *(desktop)* extend native host primitives
- *(desktop)* persist declared application state through desktop hosts
- *(testing)* expose retained diagnostics through test driver
- *(testing)* expose host drains through test driver
- *(widgets)* align range slider focus with MyGO
- *(widgets)* complete MyGO find bar interactions
- *(accessibility)* expose composed numeric ranges
- *(widgets)* align number input interactions with MyGO
- *(widgets)* animate collapsible disclosure panels
- *(widgets)* share MyGO-derived control styling recipes
- *(router)* align history navigation inputs

### Fixed

- *(macros)* support variable virtual lists in components
- *(shell)* delegate decorated Linux window contours to the host
- *(runtime)* use portable animation deadline type
- *(ci)* gate Linux screenshot test import

### Other

- [**breaking**] make smooth scrolling the only wheel scroll
- *(input)* centralize logical key events
- *(app)* [**breaking**] unify keyboard event handling
- *(services)* localize transport bounds
- *(app)* isolate split host protocol
- *(app)* decouple construction from split protocol
- [**breaking**] encapsulate interaction responses
- [**breaking**] unify immediate app and router lifecycle
- [**breaking**] remove obsolete API compatibility surface
- *(motion)* share UI easing curves and cover animation and secret input
- tighten workspace dependency edges
- *(native)* compare cosmic text with pango
- *(renderer)* cull offscreen scene subtrees
- *(runtime)* share presentation geometry with scene encoding
- *(renderer)* linearize scene subtree encoding
- *(renderer)* reuse encoded glyph scenes
- *(renderer)* defer primitive fallback paths
- *(renderer)* skip hidden scrollbar visibility work
- *(renderer)* skip identity node transform composition
- *(platform)* remove stale ffi terminology
- *(wgpu)* unify frame command encoding
- *(runtime)* propagate event preparation errors
- *(shell)* propagate frame construction errors
- *(shader)* keep texture identity backend-private
- *(renderer)* move GPU shader execution to wgpu
- *(wgpu)* report frame budgets and submit once per frame
- *(runtime)* reuse retained layout cache traversal
- *(runtime)* prune retained asset caches linearly
- *(runtime)* canonicalize identity presentation transforms
- *(desktop)* curate runtime facade
- *(runtime)* hide retained adapter
- *(runtime)* make source internals crate-private
- *(desktop)* migrate layout and icon tests
- *(runtime)* seal adapter work tests
- *(runtime)* migrate virtual list tests
- *(runtime)* migrate component interaction tests
- *(runtime)* migrate lifecycle tests to source queries
- *(runtime)* migrate wgpu tests to source queries
- *(runtime)* migrate gallery game tests
- *(runtime)* expose stable source queries
- *(runtime)* return frame errors directly
- *(runtime)* encapsulate source errors
- *(testing)* encapsulate runtime driver state
- *(runtime)* isolate app protocol adapters
- *(shell)* stop republishing renderer API
- *(shell)* split app into focused submodules
- remove native reload remnants

### Changed

- *(widgets)* [**breaking**] expose interaction results through immutable response queries
- *(app)* keep construction, serialization and JSON transport requirements inside split-host adapters, including typed services
- *(platform)* [**breaking**] describe host effects as a Rust wire protocol and remove FFI-named resource-key APIs
- *(wgpu)* split large border-only quads into scissored strips instead of shading their transparent interiors
- *(wgpu)* evaluate reducible leaf rounded clips analytically instead of rasterizing coverage masks

## [0.3.2](https://github.com/SunDoge/plico/compare/v0.3.1...v0.3.2) - 2026-11-09

### Added

- *(widgets)* share materials and add MyGO-inspired Rust components
- *(csharp)* add reusable liquid glass and managed widget toolkit
- *(runtime)* add MyGO-style editable text selection with native visual lines
- *(native)* add system-backed vertical document text
- *(shell)* follow macOS accessibility display preferences
- *(materials)* prefilter backdrop blur with bounded mip pyramids
- *(renderer)* match shadow contours to continuous widget corners
- *(widgets)* add clipped inset shadows across native renderers
- *(widgets)* animate glass feedback and default widgets to continuous corners
- *(window)* toggle maximization using native window state
- *(window)* support macOS titlebar overlay with native controls
- *(csharp)* add progressive scroll-edge and backdrop blur
- *(renderer)* adapt MyGO quartic glass refraction model
- *(gallery)* add Mines gallery and reusable secondary activation
- *(runtime)* notify hosts of meaningful user activity
- *(preview)* add reusable recipe sessions and typed test plans
- *(csharp)* add renderer-backed SDK with intercepted components
- *(shell)* follow Linux portal display preferences
- *(desktop)* provide reusable native tray and actionable notification services

### Fixed

- *(macos)* match AppKit system font and monospace selection
- *(macos)* support private CoreText application fonts
- *(shell)* honor macOS custom titlebar double-click actions
- *(input)* follow macOS multi-click interval in native text selection
- *(shell)* use native continuous window corners on macOS
- *(runtime)* retain coherent presentations and reuse animated text rasters
- *(renderer)* preserve backdrop alpha outside glass contours
- *(renderer)* reuse backdrop targets reserved during frame preflight
- *(ci)* declare built-in shader assets before test modules
- *(renderer)* give liquid glass correct surface refraction
- *(renderer)* preserve canvas drags on identical overlay updates
- *(runtime)* refresh virtual rows after viewport changes
- *(csharp)* restore virtual tables and route game keyboard input
- *(desktop)* coordinate macOS transaction presentation and resize pacing
- *(shell)* use callback timing for macOS display-link resume pacing
- *(backend)* prepare surface before native titlebar double-click minimization
- *(backend)* drain surface acquisition before host visibility changes
- *(shell)* recover Linux preferences across portal restarts
- *(shell)* prepare complete frames before macOS window exposure
- *(shell)* restore minimized windows when shown by native integrations
- *(terminal)* preserve terminal blink phase across event loop pauses

### Other

- *(dev)* reduce application optimization and debug information
- *(text)* compare AppKit font selection using CoreText PostScript names
- *(text)* reuse immutable CoreText baseline attributes per cached face
- *(text)* avoid redundant CoreText encoding index allocations
- *(backend)* add focused macOS native verification entrypoint
- *(backend)* reuse immutable CoreGraphics color space across text rasters
- *(backend)* retain hot CoreText faces across font-size animations
- *(wgpu)* skip retained static frames before drawable waits
- *(renderer)* localize backdrop damage and batch independent snapshots
- *(widgets)* sleep between toast animations and expiration
- *(runtime)* follow precise scrolling and sleep between UI deadlines
- *(wgpu)* borrow prepared draw streams throughout renderer traversal
- *(backend)* configure native CoreText in macOS HUD fixtures
- *(backend)* pause continuous animation while waiting for a drawable
- *(macos)* avoid reapplying native window style during resize
- *(backend)* resume paused macOS animations without an extra display tick
- *(backend)* prefetch macOS surface textures without blocking ordinary frames
- *(backend)* avoid presenting background redraws to invisible windows
- *(desktop)* coalesce native resize frames and trim idle Linux caches
- *(shell)* pace macOS animations with native display links
- *(wgpu)* release idle macOS drawable and frame resources

## [0.3.1](https://github.com/SunDoge/plico/compare/v0.3.0...v0.3.1) - 2026-11-07

### Added

- *(runtime)* support sticky top headers
- *(widgets)* port MyGO color well
- *(widgets)* port MyGO breadcrumbs, meter, spinner and rating
- *(widgets)* add dual-thumb range slider
- *(widgets)* add focus traversal and number input
- *(widgets)* port MyGO alert dialog
- *(widgets)* port MyGO find bar
- *(widgets)* port MyGO radios, link and history buttons
- *(widgets)* port MyGO sidebar and search field
- *(widgets)* port MyGO stepper and split panes

### Fixed

- *(widgets)* scope edit and interaction state to control lifetimes

## [0.3.0](https://github.com/SunDoge/plico/compare/v0.2.1...v0.3.0) - 2026-11-05

### Added

- *(cli)* embed tagged WGSL formatter and format shaders
- *(renderer)* default to wgpu and minimize Vello maintenance
- *(ui)* add settings composition and polish gallery workspace
- *(wgpu)* measure and cache native CoreText intrinsic widths
- *(wgpu)* connect retained CoreText paragraphs to native rendering
- *(native)* expose CoreText run-based selection and paragraph carets
- *(native)* align CoreText paragraphs with native bidi-aware offsets
- *(native)* compose CoreText multiline geometry and paragraph hit testing
- *(native)* retain CoreText soft-wrapped lines with local editing offsets
- *(native)* apply CoreText tracking to retained line geometry
- *(native)* support normalized CoreText face weights
- *(native)* select CoreText bold and italic faces
- *(native)* bound CoreText line rasterization to visible clips
- *(native)* rasterize retained CoreText lines into bounded RGBA images
- *(native)* add bounded CoreText single-line geometry foundation
- *(wgpu)* register private Windows memory fonts with retained loader guards
- *(wgpu)* clip native Windows paragraphs without reshaping visible lines
- *(wgpu)* render native Windows single-line ellipsis
- *(wgpu)* preserve native Windows rich text foreground ranges
- *(wgpu)* support bounded native Windows font style spans
- *(wgpu)* apply native Windows character spacing before measurement
- *(native)* raster DirectWrite outline color glyph layers
- *(wgpu)* support native DirectWrite paragraph line height
- *(wgpu)* preserve native paragraph alignment through editing and paint
- *(native)* resolve Windows system font preferences explicitly
- *(native)* expose DirectWrite intrinsic paragraph widths
- *(native)* correct and colorize DirectWrite grayscale coverage
- *(native)* raster DirectWrite layouts into bounded grayscale run masks
- *(native)* add DirectWrite layout and UTF-8 editing geometry foundation
- *(wgpu)* clip native paragraphs by visible line count
- *(wgpu)* support private application fonts and family aliases
- *(wgpu)* render native rich paragraph ranges with shared geometry
- *(wgpu)* apply glyph-local affine transforms without shifting layout
- *(wgpu)* preserve normalized variable-font instances in glyph runs
- *(native)* raster positioned glyphs from shared font resources
- *(wgpu)* [**breaking**] replay shared scenes with native text and damage
- *(wgpu)* add quad renderer and native text window prototypes
- *(shaders)* let plico_effect read its backdrop, mygo-style
- *(shader)* pack named scalar and vector parameters from WGSL layouts
- *(wgpu)* filter isolated layers with GPU Gaussian blur
- *(wgpu)* render shared WGSL effects with local damage
- *(wgpu)* use native paragraph geometry for text input
- *(gallery)* adopt grouped navigation and shared desktop components
- *(widgets)* animate toast presence and preserve exit lifetimes
- *(widgets)* add mygo-style tabs, toasts, toolbar and drag surfaces
- *(bevy)* embed Plico UI in shared GPU 3D scenes
- *(selection)* add word and paragraph gestures with native highlights
- *(shader)* embed WGSL modules and label source diagnostics
- *(wgpu)* present in the browser and profile damage windows

### Fixed

- *(backend)* support CoreText rich text and ellipsis
- *(wgpu)* rasterize synthetic emboldening in positioned glyph runs
- *(native)* allow monochrome runs in color-capable Windows fonts
- *(wgpu)* infer native Windows paragraph base direction
- *(ci)* repair WASM shader checks and avoid optimized CI builds
- *(wgpu)* correct backdrop effects and hosted shader DPI scaling
- restore the i18n dependency section and simplify filter matching
- *(web)* finish backend removal and check split host in CI
- *(shader)* reject uniform layouts incompatible with float parameters
- *(renderer)* keep additive damage local and invalidate material caches
- *(renderer)* validate WGSL fragment output contract
- *(renderer)* reject unsupported WGSL vertex buffer inputs
- *(wgpu)* synchronize native measurement across zoom and retained layout caches
- *(renderer)* reject nested WebGL effects before replay
- *(runtime)* preserve scrolling during unrelated layout animations
- *(runtime)* bound scene history during rapid theme reversals
- *(shell)* export performance telemetry at window shutdown

### Other

- optimize dependency builds and document the dev probe
- *(native)* reuse bounded CoreText font objects across layouts
- *(wgpu)* cull offscreen DirectWrite paragraphs before rasterization
- *(wgpu)* bound paragraph payloads and reclaim derived text caches
- *(desktop)* add paced software adapter probe and comparison notes
- *(wasm)* un-gate the wgpu effect stack on the browser target
- drop dependencies left behind by the backend removals
- [**breaking**] remove the egui native-widget backend
- [**breaking**] remove the Vello backend and retire wabou naming
- *(renderer)* make native Vello SVG projection opt-in
- *(renderer)* isolate Vello shader texture registration in its adapter
- *(renderer)* verify authored WGSL parameter ABI
- *(wgpu)* reuse layer targets and prune undamaged draws

## [0.2.1](https://github.com/SunDoge/plico/compare/v0.2.0...v0.2.1) - 2026-11-04

### Added

- *(skia)* support SkSL variants for authored shader effects

## [0.2.0](https://github.com/SunDoge/plico/compare/v0.1.11...v0.2.0) - 2026-11-03

### Added

- *(app)* make Immediate the default application path
- *(cli)* make reactive regions the starter default
- *(regions)* unify typed service hosting
- *(runtime)* add incremental reactive backend updates
- *(renderer)* add editable retained image canvas
- *(regions)* add equality-checked derived state
- *(regions)* bind button properties and one-shot actions

### Fixed

- *(skia)* support gaussian backdrop filters
- *(skia)* preserve nested fragment damage correctness
- *(skia)* keep AA commands whole in tracked damage
- *(runtime)* harden incremental regions and backend invalidation
- *(skia)* render synthetic glyphs and complex SVGs

### Other

- *(dev)* [**breaking**] replace desktop hot reload with scenario previews
- *(core)* split user and host view contracts
- *(skia)* remove redundant SVG projection path
- *(runtime)* split adapter source and view modules
- *(launcher)* migrate interactions to regions
- *(regions)* format renamed imports
- *(regions)* rename watch API to region
- *(skia)* enable damage tracking by default
- *(skia)* skip unchanged presents by default
- *(skia)* prototype vertical CJK text compositing
- *(skia)* align render probes and simplify scene history
- *(skia)* paint translated paragraphs without matrix scopes

## [0.1.11](https://github.com/SunDoge/plico/compare/v0.1.10...v0.1.11) - 2026-10-29

### Added

- *(regions)* make reactive settings the default model
- *(regions)* mount keyed route pages through reactive outlets
- *(regions)* expand reactive text styles and adopt settings bindings
- *(regions)* bind text properties to explicit state dependencies
- *(settings)* compare region and immediate preferences APIs
- *(runtime)* restore region state with best-effort checkpoints
- *(runtime)* route host task results to region state IDs
- *(runtime)* own region local state by keyed components
- *(runtime)* bind form controls and keyed lists to native regions
- *(runtime)* add opt-in native regions with tuple callbacks
- *(experiments)* validate ID-driven nested region replay

### Fixed

- *(regions)* align batched events and recover failed replays

### Other

- *(renderer)* reuse paint storage during full-tree flattening
- *(runtime)* skip unrelated adapter work on local updates
- *(runtime)* skip unrelated nodes during geometry alignment
- *(regions)* avoid unchanged animation replays
- *(ui)* share text style setters with reactive bindings

## [0.1.10](https://github.com/SunDoge/plico/compare/v0.1.9...v0.1.10) - 2026-10-28

### Added

- *(render)* make Skia the default and split Vello backend

### Other

- separate plico core and desktop entry points

## [0.1.9](https://github.com/SunDoge/plico/compare/v0.1.8...v0.1.9) - 2026-10-28

### Added

- add plico application facade
- *(native)* add screenshot and floating overlay foundations

### Fixed

- *(shell)* avoid activating floating overlays initially

## [0.1.8](https://github.com/SunDoge/plico/compare/v0.1.7...v0.1.8) - 2026-10-28

### Added

- *(egui)* host the egui backend in a window and run the settings app
- *(egui)* replay SVG and box shadows; share the usvg projector

### Fixed

- *(core)* mark viewport dirty on height-only resize
- *(skia)* gate SVG error conversion behind raster feature

### Other

- *(egui)* use native controls and text with Taffy layout

## [0.1.7](https://github.com/SunDoge/plico/compare/v0.1.6...v0.1.7) - 2026-10-27

### Added

- *(video)* support persistent streaming playback and media overlays

### Fixed

- *(shell)* synchronize window resizing and frame presentation

## [0.1.6](https://github.com/SunDoge/plico/compare/v0.1.5...v0.1.6) - 2026-10-27

### Added

- *(ui)* add table rows and property inspection components
- *(ui)* add reusable avatar and ruby text components
- *(window)* expose maximum size and custom resize edges

### Fixed

- *(skia)* preserve fractional text motion on GPU surfaces
- *(ci)* sync main release version and format merged sources

### Other

- *(core)* borrow cached image encoding during declarations
- *(renderer)* bound caches and add optional sparse damage rendering
- *(diagnostics)* profile flatten and retained backend phases
- *(skia)* instrument lyric rendering phases and document measurements

## [0.1.5](https://github.com/SunDoge/plico/compare/v0.1.4...v0.1.5) - 2026-10-26

### Added

- *(skia)* use SkParagraph for ordinary text layout and painting
- *(skia)* support optional incremental presentation hints
- *(skia)* track damage per preserved render target
- *(skia)* add optional damage-clipped surface drawing
- *(runtime)* measure per-frame damage coverage (damage tracking phase 0)

### Fixed

- *(layout)* clear hoisted children when containers become leaves
- *(text)* reuse live font blobs after source cache pruning
- *(renderer)* preserve local clips before presentation transforms
- *(diagnostics)* report actual renderer damage coverage
- *(runtime)* avoid resettling unchanged async service snapshots
- *(runtime)* keep the geometry latch set and stop damage from reading it
- *(runtime)* reset geometry_dirty once its full flatten consumed it
- *(skia)* share collection font data and release stale typefaces
- *(skia)* make automatic damage tracking explicitly opt-in
- *(skia)* render image brushes and share target resources

### Other

- *(skia)* skip drawing commands outside damage
- *(diagnostics)* log the active Skia damage mode
- *(vello)* probe preserved-target partial redraw support
- *(skia)* isolate translucent layer damage precision mismatch

## [0.1.4](https://github.com/SunDoge/plico/compare/v0.1.3...v0.1.4) - 2026-10-26

### Added

- *(motion)* add analytic spring flights to the Animated facade
- *(motion)* add an Animated scalar facade for app-driven tweens

### Fixed

- *(motion)* align Animated.active with value's elapsed clock and drop dead state
- *(renderer)* compare observable image-surface state instead of Arc identity

### Other

- *(image)* cache encoded assets and reuse borrowed cache keys
- *(text)* avoid layout invalidation for color-only spans

## [0.1.3](https://github.com/SunDoge/plico/compare/v0.1.2...v0.1.3) - 2026-10-26

### Added

- *(ui)* add hover responses and cached network animation gallery

### Fixed

- *(fmt)* join braces after packing if conditions

### Other

- *(deps)* bump cairo-rs from 0.18.5 to 0.22.9
- *(deps)* use upstream glifo without local patches

## [0.1.2](https://github.com/SunDoge/plico/compare/v0.1.1...v0.1.2) - 2026-10-26

### Added

- *(input)* support scoped shortcuts and system global hotkeys

## [0.1.1](https://github.com/SunDoge/plico/compare/v0.1.0...v0.1.1) - 2026-10-26

### Fixed

- *(text)* honor per-node generic font families

## [0.1.0](https://github.com/SunDoge/plico/releases/tag/v0.1.0) - 2026-10-25

### Added

- add synchronous component state and host tasks
- *(cli)* a bundle command for release application directories
- *(lvgl)* add host and ESP32-P4 experiments with CI
- *(cli)* pack multiline argument lists in component formatting
- initialize Plico immediate-mode GUI workspace

### Other

- [**breaking**] simplify app package names and rename terminal library
- *(deps)* bump tree-sitter from 0.25.10 to 0.27.1
- [**breaking**] name GUI backends and separate the web demo
