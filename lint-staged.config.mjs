// Pre-commit checks (husky, `.husky/pre-commit`): staged files only, fixes added to the commit.
// The full checks (clippy, tests, typecheck) stay in CI: they take minutes. Skip in an emergency: `git commit --no-verify`.
import path from "node:path";

const root = import.meta.dirname;
const rel = (f) => path.relative(path.join(root, "backoffice"), f).replaceAll("\\", "/");
const args = (files) => files.map((f) => JSON.stringify(f)).join(" ");
// Run in the backoffice workspace so ESLint and Prettier find its configuration (the paths are absolute).
const inBackoffice = (tool, files) => `yarn workspace kura-cms-backoffice exec ${tool} ${args(files)}`;

/** Same files as `yarn format` in backoffice/ (src, configuration files, index.html). */
const formatted = (f) => /^(src\/|[^/]+\.config\.[^/]+$|index\.html$)/.test(rel(f));
const scripts = (f) => /\.(ts|tsx|js|mjs)$/.test(f);

export default {
  // One task per file set: ESLint then Prettier, one after the other (two globs would run them in parallel on the same file).
  "backoffice/**/*": (files) => {
    const lint = files.filter(scripts);
    const format = files.filter(formatted);
    return [
      // `--no-warn-ignored`: an ignored file (src/api/schema.d.ts, e2e/) would otherwise count as a warning.
      ...(lint.length ? [inBackoffice("eslint --fix --max-warnings 0 --no-warn-ignored", lint)] : []),
      ...(format.length ? [inBackoffice("prettier --ignore-path ../.prettierignore --ignore-unknown --write", format)] : []),
    ];
  },
  // rustfmt reads server/rustfmt.toml (2 spaces, edition 2024).
  "server/**/*.rs": (files) => `rustfmt --edition 2024 ${args(files)}`,
};
