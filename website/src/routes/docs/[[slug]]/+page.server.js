import { error } from '@sveltejs/kit';
import { highlight } from '../../../lib/highlight.server.js';
import counter from '../../../../../examples/counter.rs?raw';
import material from '../../../../../crates/plico-material/README.md?raw';
import services from '../../../../../docs/host-services.md?raw';

function block(markdown, language, contains) {
  const chunk = markdown.split('```').find(part => part.startsWith(language) && part.includes(contains));
  if (!chunk) throw new Error('Missing documentation example for ' + contains);
  return chunk.slice(chunk.indexOf('\n') + 1).trimEnd();
}

const preview = slug => __COMPONENT_SOURCE__[slug].trimEnd();
const pages = [
  {
    slug: '', title: 'Get started',
    intro: 'Open a native window, change a value and see how Plico keeps the view in sync. These guides follow the source checkout.',
    sections: [
      {
        title: 'Run the counter',
        text: 'Start with Git, Cargo and the Rust toolchain specified by the repository. Run the following commands in a terminal with access to your desktop.',
        language: 'bash',
        code: 'git clone https://github.com/SunDoge/plico.git\ncd plico\ncargo run --locked --example counter',
      },
      {
        title: 'Follow the state',
        text: 'Click + in Local A. Only that number changes. Click + in Global A and both global counters change because they borrow the same field. Application owns the numbers. TreeSource keeps the nodes, layout and paint caches between declarations.',
        code: counter.trimEnd(), label: 'examples/counter.rs',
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
        title: 'Fixed-height lists',
        text: 'Give each a viewport height and the exact row height to limit work to the visible area and nearby rows. An index works for a fixed range. For data that can reorder, use a stable key from the record.',
        code: preview('virtual-list'), link: ['/components/virtual-list/', 'Try Virtual List'],
      },
      {
        title: 'Variable-height lists',
        text: 'When text wraps or rows expand, supply an estimate instead. Plico refines it as rows are measured. Start with the typical row height to reduce changes in the scrollbar thumb.',
        code: preview('variable-virtual-list'), link: ['/components/variable-virtual-list/', 'Try Variable Virtual List'],
      },
    ],
  },
  {
    slug: 'design', title: 'Controls and themes',
    intro: 'Use the Tree controls for foundations, plico-ui for desktop conventions and plico-material for a Material 3 palette.',
    sections: [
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
        title: 'Background work',
        text: 'Let the host own tasks and network clients. The view reads a snapshot and sends typed commands. Run the services example to start and cancel a worker without blocking the UI.',
        language: 'bash', code: 'cargo run --locked -p services-demo',
      },
    ],
  },
  {
    slug: 'web', title: 'Web and WASM',
    intro: 'Component examples run the Rust renderer in a canvas. Static guides and the library index load without a WASM runtime.',
    sections: [
      {
        title: 'Build the website',
        text: 'Install the wasm32 target and the wasm-bindgen CLI version matching Cargo.lock. Run Anvix from the workspace root. The preview task builds the site and serves it on localhost.',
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
