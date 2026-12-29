import { error } from '@sveltejs/kit';
import { highlight } from '../../../lib/highlight.server.js';
import { release, repository } from '../../../lib/release.js';
import counter from '../../../../../examples/counter.rs?raw';
import material from '../../../../../crates/plico-material/README.md?raw';
import controls from '../../../../../crates/plico-ui/README.md?raw';
import shadcn from '../../../../../crates/plico-shadcn/README.md?raw';
import tree from '../../../../../docs/tree.md?raw';
import layout from '../../../../../docs/layout-api.md?raw';
import services from '../../../../../docs/host-services.md?raw';

function block(markdown, language, contains) {
  const chunk = markdown.split('```').find(part => part.startsWith(language) && part.includes(contains));
  if (!chunk) throw new Error('Missing documentation example for ' + contains);
  return chunk.slice(chunk.indexOf('\n') + 1).trimEnd();
}

const preview = slug => __COMPONENT_SOURCE__[slug];
const pages = [
  {
    slug: '', title: 'Get started',
    intro: 'Build a native counter with Plico ' + release + '. The counter and the browser demos use the same Rust UI tree.',
    sections: [
      {
        title: 'Run the counter',
        text: 'Start with Git, Cargo and the Rust toolchain specified by the repository. Run the following commands in a terminal with access to your desktop.',
        language: 'bash',
        code: 'git clone --branch ' + release + ' --depth 1 ' + repository + '.git\ncd plico\ncargo run --locked --example counter',
      },
      {
        title: 'Follow the state',
        text: 'Click + in Local A. Only its value changes. Click + in Global A and both global counters change because they borrow the same field. Application owns all three numbers. TreeSource retains the nodes, layout and paint caches between calls to show.',
        code: counter.trimEnd(), label: 'examples/counter.rs',
        link: ['/docs/components/', 'Extract your own component'],
      },
      {
        title: 'Explore the controls',
        text: 'Run the desktop Gallery to test native features. In the component library, select a variant to see its live preview and corresponding Rust source together.',
        language: 'bash', code: 'cargo run --locked -p gallery',
        link: ['/components/', 'Browse components'],
      },
    ],
  },
  {
    slug: 'components', title: 'Build a component',
    intro: 'Start with a Rust function. Borrow data for one frame, keep persistent state near its owner and return the action the caller should handle.',
    sections: [
      {
        title: 'Mount at the call site',
        text: 'Return a component with component_view, then call .show(ui) where it belongs in the parent. The #[component] macro gives the two readouts separate identities. Inside a loop, use a stable record ID with .key(id) or ui.keyed(id, …).',
        code: block(tree, 'rust', 'fn readout'),
      },
      {
        title: 'Return an action',
        text: 'A style helper can return a configured Flex. A component can return a result. Here the row’s .inner carries the button click back to the editor. For several actions, use an enum as the response and handle it in the caller.',
        code: block(layout, 'rust', 'fn actions'),
      },
      {
        title: 'Borrow props and retain state',
        text: 'DisclosureProps borrows the latest label and message. Only the expanded flag lives across frames. ui.local stores that state on the parent, without adding a wrapper to the layout. Move it into the application if it should survive leaving the page.',
        code: block(tree, 'rust', 'struct DisclosureProps'),
        link: ['/components/collapsible/', 'Try a collapsible section'],
      },
    ],
  },
  {
    slug: 'tree', title: 'State and layout',
    intro: 'Describe the current view in TreeView::show. Plico reconciles it with retained nodes and reuses clean layout and paint results.',
    sections: [
      {
        title: 'Component identity',
        text: 'Annotate the view with #[component] so ordinary .show(ui) calls get a stable identity at the call site. A reusable helper can return an impl Component through component_view. Mount it at the caller. Keep Rust if and match for branches and give changing collections stable business keys.',
      },
      {
        title: 'Local state',
        text: 'Put shared data in your application struct. Use ui.local for small values that belong to a particular view. The initializer runs on first use. The value lives alongside the parent node without inserting a wrapper into the layout.',
        code: preview('checkbox'), link: ['/components/checkbox/', 'Try Checkbox'],
      },
      {
        title: 'Reuse derived data',
        text: 'Use ui.derived for a calculation such as sorting. Include every input that changes the result. Updating names with names.update changes its revision. A matching revision and sort direction reuse the previous order. Use ui.memo when the work to skip is an entire subtree.',
        code: block(tree, 'rust', 'let order = ui.derived'),
      },
      {
        title: 'Fixed-height lists',
        text: 'Set the viewport height and row height on each() to limit work to visible rows and their neighbors. An index works for a fixed range. For data that can reorder, use a stable key from the record.',
        code: preview('virtual-list'), link: ['/components/virtual-list/', 'Try Virtual List'],
      },
      {
        title: 'Variable-height lists',
        text: 'When text wraps or rows expand, supply an estimate instead. Plico refines it as rows are measured. Start with the typical row height to reduce changes in the scrollbar thumb.',
        code: preview('variable-virtual-list'), link: ['/components/variable-virtual-list/', 'Try Variable Virtual List'],
      },
      {
        title: 'Observe interactions',
        text: 'Read ui.hover_within() for pointer entry and exit, or ui.pointer_within() for motion over a container and its children. Use scroll().track_offset().show_with_viewport_response() when the view needs the offset, scroll range and gesture response together.',
        link: ['/components/scroll--visibility/', 'Try viewport visibility thresholds'],
      },
    ],
  },
  {
    slug: 'design', title: 'Controls and themes',
    intro: 'Start with Tree controls and choose plico-ui for desktop conventions, plico-shadcn for Nova or plico-material for Material 3.',
    sections: [
      {
        title: 'shadcn/ui · Nova',
        text: 'Return plico_shadcn::theme(dark) from TreeView::theme for a neutral light or dark palette. Nova uses 32 logical pixels for controls, 14 for body text and 16 for icons. Its field wrapper keeps the text input’s editing behavior.',
        code: block(shadcn, 'rust', 'fn preferences'),
        link: ['/components/nova/', 'Edit a Nova settings card'],
      },
      {
        title: 'Dialogs and motion',
        text: 'Keep shadcn::dialog mounted while it closes. Changing the open flag lets the dialog reverse mid-animation and return focus to the trigger. The transition lasts 100 ms and respects reduced motion.',
        link: ['/components/nova--dialog/', 'Open a confirmation dialog'],
      },
      {
        title: 'Toast notifications',
        text: 'Mount one region after the page content. Pass a message only on the frame that created it. Saving again replaces the current message and restarts the animation. Hovering pauses the timer.',
        code: preview('nova--toast'), link: ['/components/nova--toast/', 'Try repeated notifications'],
      },
      {
        title: 'Desktop settings',
        text: 'For platform-sized controls, return plico_ui::desktop_theme(dark) from the view. A choice row binds directly to the selected value.',
        code: block(controls, 'rust', 'fn appearance'),
      },
      {
        title: 'Custom title bars',
        text: 'Enable WindowOptions::custom_header_bar(true) and mount plico_ui::header_bar() in a full-width row at the top. Its slot reserves space for the platform buttons. Use window_drag_region for draggable space and forward returned window commands to the host. Keep interactive tools outside the drag region.',
      },
      {
        title: 'Material 3',
        text: 'Keep MaterialTheme in application state. Supply its theme to TreeView and provide the palette around the Material controls. Rebuild the colors when the seed or contrast changes.',
        code: block(material, 'rust', 'struct Preferences'),
      },
      {
        title: 'Try the theme gallery',
        text: 'Change the seed color and switch between light and dark appearances in the example.',
        language: 'bash', code: 'cargo run --locked -p plico-material --example material_gallery',
      },
      {
        title: 'Liquid Glass',
        text: 'Paint the background before the glass surface so it has color and detail to sample. Place foreground text after the material to keep it sharp.',
        code: preview('liquid-glass'), link: ['/components/liquid-glass/', 'Try Liquid Glass'],
      },
    ],
  },
  {
    slug: 'desktop', title: 'Desktop services',
    intro: 'Choose which platform capabilities to compile and which ones to register for an event loop.',
    sections: [
      {
        title: 'Enable features',
        text: 'The plico-desktop defaults are wgpu, clipboard and open-url. The standard run_tree, run_source and run_windows entry points use DesktopServices::full() to register available services. For an app next to a Plico checkout, enable dialogs and notifications like this.',
        code: block(services, 'toml', 'plico-desktop'), language: 'toml',
      },
      {
        title: 'Limit a host',
        text: 'Cargo unifies features across dependencies. Start with DesktopServices::new() for an empty registry or interactive() for accessibility and system preferences. Select only the services you want to expose.',
        code: block(services, 'rust', 'run_tree_with_services'),
      },
      {
        title: 'Files, shortcuts and tray',
        text: 'Enable file-watch and create a watcher to follow files. Enable single-instance and acquire a lock to limit launches. Bind shortcuts with global-hotkeys. Configure a tray with desktop-integration, which also enables notifications. Registration alone does not start these operations.',
      },
      {
        title: 'Native notifications',
        text: 'macOS uses UserNotifications via objc2. Run from an app bundle with a CFBundleIdentifier and allow notifications in system settings. Keep permission handling and notification delivery in the host.',
      },
      {
        title: 'WebView is optional',
        text: 'Select windows-webview, macos-webview or linux-webview for the target platform. A regular GPU window does not need WebView2. The native view belongs to the host and the UI positions it using a key.',
        link: ['/components/web-view/', 'Read the WebView API'],
      },
      {
        title: 'Typed services',
        text: 'For a background worker, depend on plico-app-host directly or enable the app-host feature on plico-desktop. Implement TreeServiceApp for the view. It reads a snapshot and sends typed commands. TreeServiceView connects that view to the worker.',
        code: block(services, 'rust', 'impl TreeServiceApp'),
      },
      {
        title: 'Migrate from plico-dev',
        text: 'Plico 0.11 removed the plico-dev crate. For a plain window, implement TreeView and pass it to plico_desktop::run_tree. Clipboard and native dialogs use DesktopServices. Only opt into the typed host when you need snapshots and commands. The services demo shows a cancellable task.',
        language: 'bash', code: 'cargo run --locked -p services-demo',
      },
    ],
  },
  {
    slug: 'web', title: 'Web and WASM',
    intro: 'Component examples run the Rust renderer in a canvas. Static guides and the library index load without a WASM runtime.',
    sections: [
      {
        title: 'Try a live example',
        text: 'Every variant has a link to its own page and source. Toggle the moon to change the palette in the running view. Text and selections stay in place. Reset starts a fresh view. Open Gallery uses the current variant and appearance.',
        link: ['/components/nova--sidebar/', 'Try the Nova sidebar'],
      },
      {
        title: 'Build the website',
        text: 'Install the wasm32 target and a wasm-bindgen CLI matching Cargo.lock. Run Anvix from the workspace root. The preview task builds the static site and serves it on localhost.',
        language: 'bash', code: 'rustup target add wasm32-unknown-unknown\nanvix run //website:preview -- 8080',
      },
      {
        title: 'Choose a renderer',
        text: 'The browser checks for a WebGPU adapter first. A separate compatibility build supplies WebGL2 when WebGPU is unavailable. The full Gallery keeps the word-break dictionaries omitted from lightweight previews. To test a specific backend, open the Gallery with ?renderer=webgpu or ?renderer=webgl.',
      },
      {
        title: 'Add an example',
        text: 'Add a Rust file in apps/gallery/src/component_preview. Use a double underscore to separate a variant name, as in slider__stepped.rs. Rebuild to refresh the source and live preview. WebView and other host-only features have no simulated browser window.',
        code: preview('slider'), link: ['/components/slider/', 'Explore Slider variants'],
      },
    ],
  },
  {
    slug: 'testing', title: 'Test a view',
    intro: 'Check controls, input and animation using a virtual clock. Use the browser suite for the parts that depend on a real canvas.',
    sections: [
      {
        title: 'Test native behavior',
        text: 'TreeTester mounts a Rust view without a window. Use click_button for a named action or click_point for hit testing. Advance the clock to inspect intermediate frames. This suite reverses a Nova dialog during both entry and exit.',
        language: 'bash', code: 'cargo test --locked --profile ci -p plico-shadcn --test nova_motion',
        link: ['/components/nova--dialog/', 'Try the dialog'],
      },
      {
        title: 'Run Gallery interactions',
        text: 'From the workspace root, run the Tyle Gallery host against Rust views. Use GALLERY_MODULE to run one file, or omit it to run the complete interaction suite.',
        language: 'bash', code: 'GALLERY_MODULE=previews mise run test:gallery',
      },
      {
        title: 'Check browser rendering',
        text: 'Install Chromium through Playwright, then run the browser test with the WASM toolchain installed. It exercises the WebGL2 canvas, media controls and input routing.',
        language: 'bash', code: 'mise run setup:web-tests\nmise run playwright install chromium\nmise run test:browser-gallery',
        link: ['/docs/web/', 'Build the Web Gallery'],
      },
      {
        title: 'Check optional dependencies',
        text: 'A plain tag can render without an SVG. Calling .removable() binds the close icon. Keep optional drawing work behind the constructor or setter that enables it. On Linux, these checks link small apps separately and inspect their symbols with GNU binutils.',
        language: 'bash', code: 'python3 scripts/check-widget-linkage.py\npython3 scripts/check-desktop-services.py',
        link: ['/components/tag/', 'Try a removable tag'],
      },
    ],
  },
];

export function entries() {
  return pages.map(({ slug }) => slug ? { slug } : {});
}

export function load({ params }) {
  const index = pages.findIndex(page => page.slug === (params.slug ?? ''));
  if (index < 0) error(404, 'Guide not found');
  const { title, intro, sections } = pages[index];
  return {
    title, intro, index,
    guides: pages.map(({ slug, title }) => ({ title, href: slug ? '/docs/' + slug + '/' : '/docs/' })),
    sections: sections.map(section => ({
      ...section,
      id: section.title.toLowerCase().replace(/[^a-z0-9]+/g, '-'),
      html: section.code && highlight(section.code, section.language),
    })),
  };
}
