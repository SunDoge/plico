import highlighter from 'highlight.js/lib/core';
import rust from 'highlight.js/lib/languages/rust';
import bash from 'highlight.js/lib/languages/bash';
import toml from 'highlight.js/lib/languages/ini';

for (const [name, grammar] of Object.entries({ rust, bash, toml })) {
  highlighter.registerLanguage(name, grammar);
}

export const highlight = (code, language = 'rust') => highlighter.highlight(code, { language }).value;
