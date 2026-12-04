// Compiles the Tailwind CSS of the bundled themes to server/themes/<name>/assets/style.css (versioned files).
//   yarn css:watch   recompiles on every change (with THEME_RELOAD=true on the server side)
//   yarn css:build   compiles once (CI); both produce the same minified output, to be committed
import path from 'node:path';
import { concurrently } from 'concurrently';

const root = path.resolve(import.meta.dirname, '..');
const build = process.argv.includes('--build');

const themes = [
  { name: 'admin', prefixColor: '#37966E' },
  { name: 'default', prefixColor: '#AF4B91' },
];

const { result } = concurrently(
  themes.map(({ name, prefixColor }) => {
    const input = path.join(root, 'themes', name, 'theme.css');
    const output = path.join(root, 'server', 'themes', name, 'assets', 'style.css');
    // `yarn tailwindcss`: local binary of the workspace (never downloaded, unlike `npx`).
    return {
      name,
      // Always minified, even with `--watch`: the output is versioned and the CI compares it with `css:build`.
      command: `yarn tailwindcss -i "${input}" -o "${output}" --minify${build ? '' : ' --watch'}`,
      prefixColor,
    };
  }),
  { killOthersOn: build ? ['failure'] : [] },
);

result.catch(() => process.exit(1));
