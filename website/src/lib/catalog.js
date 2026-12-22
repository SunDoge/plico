const documentedFamilies = [
  {
    name: 'Controls', slug: 'controls', description: 'Buttons, selection and value input.',
    components: [
      {
        slug: 'button', name: 'Button', description: 'Trigger an action with a standard, primary or ghost button.', usage: 'Read clicked() in the frame that declares the button. Set disabled(true) when the action is unavailable.',
        api: [
          ['button(label).show(ui)', 'Declare a button with a text label.'],
          ['.primary() / .ghost()', 'Use a filled primary action or a low-emphasis ghost action.'],
          ['.clicked()', 'Read whether the button was activated during this declaration.'],
        ],
      },
      {
        slug: 'checkbox', name: 'Checkbox', description: 'Toggle a labeled boolean option.', usage: 'Pass a mutable boolean. Plico updates the value when the checkbox is activated.',
        api: [
          ['checkbox(label, &mut value).show(ui)', 'Bind the checked state to a boolean. The label names the option.'],
          ['ui.local(|| false, |value, ui| { ... })', 'Keep the checked value local to the component across declarations.'],
        ],
      },
      {
        slug: 'select', name: 'Select', description: 'Pick one value from an anchored options menu.', usage: 'Store the selected value and give each SelectOption a stable key.',
        api: [
          ['SelectOption::new(key, value, label)', 'Give each option a stable key, a value stored by the application, and a visible label.'],
          ['select(label, &mut value, &options).show(ui)', 'Bind the selected value. Use the builder to set the trigger width.'],
        ],
      },
      {
        slug: 'slider', name: 'Slider', description: 'Adjust a numeric value across a bounded range.', usage: 'Pass the inclusive range and a mutable value. Arrow keys can adjust the focused slider.',
        api: [
          ['slider(label, &mut value, range).show(ui)', 'Bind the current value to a mutable number and define its inclusive range.'],
          ['.width(220.)', 'Set the slider’s width in logical pixels.'],
        ],
      },
      {
        slug: 'switch', name: 'Switch', description: 'Turn an immediately applied setting on or off.', usage: 'Bind the switch to a mutable boolean and use its label to name the setting.',
        api: [
          ['switch(label, &mut value).show(ui)', 'Declare a labeled switch and update the bound boolean when it is activated.'],
          ['ui.local(|| true, |value, ui| { ... })', 'Keep a local setting across declarations and give it an initial value.'],
        ],
      },
      {
        slug: 'text-input', name: 'Text Input', description: "Edit a single line of text.", usage: "Keep the text in application state.",
        api: [
          ["text_input(label, &mut value).show(ui)", "Bind a UTF-8 string to the text field."],
        ],
      },
      {
        slug: 'number-input', name: 'Number Input', description: "Enter or step through a bounded number.", usage: "Pass the minimum, maximum and increment.",
        api: [
          ["number_input(label, &mut value, range, step).show(ui)", "Bind a numeric value to its range and step."],
        ],
      },
      {
        slug: 'radio', name: 'Radio', description: "Choose one value in a group.", usage: "Keep the selected value in application state and use stable keys for dynamic options.",
        api: [
          ["radio_group(&mut selected, labels).show(ui)", "Group radio controls for keyboard navigation."],
        ],
      },
      {
        slug: 'form', name: 'Form', description: "Connect a label and help text to its control.", usage: "Use a field inside a form to associate the label, hint and input.",
        api: [
          ["field(label).description(hint).show(ui, content)", "Provide the label and description of a control."],
        ],
      },
      {
        slug: 'calendar', name: 'Calendar', tallPreview: true, description: "Browse months and choose a date.", usage: "Keep CalendarState between declarations.",
        api: [
          ["calendar(&mut state).locale(catalog).show(ui)", "Render the current month and update the selected date."],
        ],
      },
      {
        slug: 'combobox', name: 'Combobox', description: "Filter a list of choices while typing.", usage: "Keep the selected text in application state.",
        api: [
          ["combobox(label, &mut value, options).show(ui)", "Show matching options using an editable field."],
        ],
      },
      {
        slug: 'date-input', name: 'Date Input', tallPreview: true, description: "Edit an ISO date or pick it from a calendar.", usage: "Keep the selected date in application state.",
        api: [
          ["date_input(label, &mut date).show(ui)", "Bind the field and calendar popover to the same date."],
        ],
      },
      {
        slug: 'color-well', name: 'Color Well', tallPreview: true, description: "Open a picker and edit a selected color.", usage: "Keep the selected color in application state.",
        api: [
          ["color_well(label, &mut color).show(ui)", "Render a color swatch that opens the color picker."],
        ],
      },
      {
        slug: 'search', name: 'Search', description: "Edit and clear a search query.", usage: "Store the query and use it to filter the surrounding view.",
        api: [
          ["search_field(label, &mut query).show(ui)", "Build a search field with a clear control."],
        ],
      },
      {
        slug: 'split-button', name: 'Split Button', description: "Offer a primary action and a menu of alternatives.", usage: "Handle the main action separately from the menu items.",
        api: [
          ["split_button(label, &mut open).show(ui, alternatives)", "Render the action and its in-window menu."],
        ],
      },
      {
        slug: 'time-input', name: 'Time Input', description: "Edit a time of day.", usage: "Bind the field to a TimeOfDay value.",
        api: [
          ["time_input(label, &mut time).show(ui)", "Render a time editor that updates the bound value."],
        ],
      },
      {
        slug: 'token-field', name: 'Token Field', description: "Choose multiple values as removable tokens.", usage: "Keep the selected tokens in application state.",
        api: [
          ["token_field(label, &mut tokens, suggestions).show(ui)", "Show removable tokens with an editable entry."],
        ],
      },
    ],
  },
  {
    name: 'Navigation', slug: 'navigation', description: 'Move between related views.',
    components: [
      {
        slug: 'tabs', name: 'Tabs', description: 'Choose a view within a group of related pages.', usage: 'Use the selected index to decide which panel to declare. The tab bar handles arrow-key navigation.',
        api: [
          ['tabs(&mut selected, labels).show(ui)', 'Declare a tab bar and update the selected index.'],
          ['selected', 'Use the index to choose which panel content to declare.'],
        ],
      },
      {
        slug: 'segmented', name: 'Segmented Control', description: "Switch between a small set of mutually exclusive options.", usage: "Bind the selected segment index to application state.",
        api: [
          ["segmented(&mut selected, labels).show(ui)", "Render segments and update the selected index."],
        ],
      },
      {
        slug: 'pagination', name: 'Pagination', description: "Move through a numbered collection of pages.", usage: "Store the current page and pass the total page count.",
        api: [
          ["pagination(ui, &mut page, count)", "Draw page navigation and update the current index."],
        ],
      },
    ],
  },
  {
    name: 'Collections', slug: 'collections', description: 'Display and select rows of data.',
    components: [
      {
        slug: 'table', name: 'Table', description: 'Render aligned columns with selectable rows.', usage: 'Use the same column definitions for the header and rows. Scope each row with a stable data key.',
        api: [
          ['TableColumn::new(label, weight)', 'Define the heading and relative width of one column.'],
          ['table_header(ui, &columns)', 'Draw headings using the shared column definitions.'],
          ['table_row(ui, key, selected, &columns, cells)', 'Draw a row using the same column widths as its headings.'],
        ],
      },
      {
        slug: 'avatar', name: 'Avatar', description: "Display a profile image or initials.", usage: "Give the avatar a name so it can generate initials.",
        api: [
          ["avatar(name).size(size).show(ui)", "Build a circular avatar with a text fallback."],
        ],
      },
    ],
  },
  {
    name: 'Feedback', slug: 'feedback', description: 'Show concise labels and status.',
    components: [
      {
        slug: 'badge', name: 'Badge', description: 'Display a short status or category inside a compact pill.', usage: 'Choose a neutral or semantic tone to match the label.',
        api: [
          ['badge(label, tone).show(ui)', 'Display a label with a tone such as Neutral, Success or Warning.'],
        ],
      },
      {
        slug: 'progress', name: 'Progress', description: "Show measurable completion as a labeled bar.", usage: "Pass a fraction in the range 0 to 1.",
        api: [
          ["progress(ui, label, fraction)", "Draw a progress bar with an accessible current value."],
        ],
      },
      {
        slug: 'alert', name: 'Alert', description: "Display a message with a semantic tone.", usage: "Choose the tone that matches the message.",
        api: [
          ["alert(ui, tone, title, message)", "Render a title and message in an inline alert."],
        ],
      },
      {
        slug: 'chip', name: 'Chip', description: "Toggle a compact category filter.", usage: "Store the selected value and toggle it when the chip is activated.",
        api: [
          ["chip(label, selected).show(ui)", "Return whether the chip was activated."],
        ],
      },
      {
        slug: 'spinner', name: 'Spinner', description: "Show that work is in progress.", usage: "Use a spinner while waiting for work with no measured completion.",
        api: [
          ["spinner(ui, size)", "Draw an animated indeterminate indicator."],
        ],
      },
    ],
  },
  {
    name: 'Disclosure', slug: 'disclosure', description: 'Reveal related content.',
    components: [
      {
        slug: 'collapsible', name: 'Collapsible', description: "Reveal or hide a section of content.", usage: "Bind the expanded state and declare the panel contents in the closure.",
        api: [
          ["collapsible(label, &mut open).show(ui, content)", "Render a disclosure header and its expandable content."],
        ],
      },
    ],
  },
  {
    name: 'Overlays', slug: 'overlays', description: 'Show content near an anchor.',
    components: [
      {
        slug: 'popover', name: 'Popover', description: "Open an interactive surface anchored to a control.", usage: "Keep a boolean for the open state and declare the contents with the trigger.",
        api: [
          ["anchored_popover(label, &mut open).show(ui, content)", "Build a trigger and anchored content surface."],
        ],
      },
      {
        slug: 'menu', name: 'Menu', description: "Show a list of actions anchored to a trigger.", usage: "Handle the selected command returned by the menu.",
        api: [
          ["menu(label, &mut open).show(ui, &items)", "Build a trigger and its menu items."],
        ],
      },
      {
        slug: 'tooltip', name: 'Tooltip', description: "Explain a control on hover or focus.", usage: "Attach a tooltip to the trigger and keep its accessible label.",
        api: [
          ["button(label).tooltip(description).show(ui)", "Show an anchored tooltip for the enclosed trigger."],
        ],
      },
    ],
  },
  {
    name: 'Content', slug: 'content', components: [
      {
        slug: 'web-view', name: 'WebView', platform: 'desktop',
        description: 'Embed a host-owned browser view in a Plico desktop window.',
        usage: 'The desktop host creates and registers a web view, then passes its EmbeddedViewKey to the layout. The example uses WKWebView on macOS, WebView2 on Windows, and WebKitGTK on Linux/X11.',
        source: 'https://github.com/SunDoge/plico/blob/main/examples/web_view.rs',
        api: [
          ['web_view(key).show(ui, overlay)', 'Position the desktop view identified by the host-owned key.'],
          ['EmbeddedViewKey', 'Identify the native view registered for the window.'],
        ],
      },
    ],
  },
  {
    name: 'Materials', slug: 'materials', description: 'Render translucent surfaces over live content.',
    components: [
      {
        slug: 'liquid-glass', name: 'Liquid Glass', description: 'Sample the painted backdrop through a translucent surface.', usage: 'Use glass_surface with a LiquidGlass preset inside the layout. Paint the content to sample before declaring the glass surface.',
        api: [
          ['LiquidGlass::regular()', 'Create the regular glass material preset.'],
          ['glass_surface(ui, glass, radius, smoothing)', 'Draw glass over the painted backdrop using the supplied radius and corner smoothing.'],
        ],
      },
    ],
  },
];

const examples = new Map(__COMPONENT_EXAMPLES__.map((item) => [item.slug, item]));
export const systemMonitor = examples.get('system-monitor');
const grouped = new Map(documentedFamilies.map((family) => [family.name, {
  ...family,
  components: family.components.flatMap((item) => {
    const example = examples.get(item.slug);
    examples.delete(item.slug);
    if (item.platform === 'desktop') return [item];
    if (!example) return [];
    return [{ ...example, ...item }];
  }),
}]));

for (const { family = 'More components', ...item } of examples.values()) {
  if (!grouped.has(family)) {
    grouped.set(family, { name: family, slug: family.toLowerCase().replaceAll(' ', '-'), components: [] });
  }
  grouped.get(family).components.push(item);
}

export const families = [...grouped.values()].filter(({ components }) => components.length);
export const components = families.flatMap((family) => family.components);
