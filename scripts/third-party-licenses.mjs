#!/usr/bin/env node
// Collects the licenses of every third-party dependency that ships with kura-cms into one folder:
//   README.md     index: name, version, declared license, source, and links to its license files;
//   texts/        each distinct license or notice text **once** (`<hash>-<original name>`): most packages share the same
//                 Apache-2.0 text, for instance.
// Covered: the crates linked into `kura-cms-server` (Linux arm64 and amd64 images) and the packages bundled into the
// administration (and the theme CSS). Development-only dependencies (test, build and lint tools) are not distributed.
//
//   yarn licenses                       writes THIRD_PARTY_LICENSES/ at the root (ignored by git, for inspection)
//   node scripts/third-party-licenses.mjs --out DIR
//
// Not committed: the Docker build runs it and copies the result to /app/licenses/third-party (see `Dockerfile`).
// Needs `cargo` (reads `cargo metadata`, which downloads the crate sources if missing) and an installed `node_modules`.

import { execFileSync } from "node:child_process";
import { createHash } from "node:crypto";
import { existsSync, mkdirSync, readFileSync, readdirSync, rmSync, statSync, writeFileSync } from "node:fs";
import { dirname, join, relative, resolve } from "node:path";
import { fileURLToPath } from "node:url";

const ROOT = join(dirname(fileURLToPath(import.meta.url)), "..");
const SERVER_BINARY = "kura-cms-server";
/** Targets of the published Docker images (the binary is the only Rust code distributed). */
const TARGETS = ["aarch64-unknown-linux-gnu", "x86_64-unknown-linux-gnu"];
/** The administration bundle: its runtime dependencies, recursively. */
const BUNDLED_WORKSPACE = "backoffice";
/** Development dependencies whose code still ends up in shipped files: Tailwind's base styles in every built stylesheet. */
const EMBEDDED_DEV_PACKAGES = ["tailwindcss"];
/** Files that carry license terms or attribution notices, at the root of a package. */
const LICENSE_FILE = /^(licen[cs]e|copying|notice|copyright|unlicense|patents)([-._].*)?$/i;

// ---------------------------------------------------------------------------------------------------------------------
// Rust

function cargoMetadata(target) {
  const out = execFileSync(
    "cargo",
    ["metadata", "--format-version", "1", "--locked", "--filter-platform", target, "--manifest-path", join(ROOT, "server", "Cargo.toml")],
    { encoding: "utf8", maxBuffer: 256 * 1024 * 1024, stdio: ["ignore", "pipe", "inherit"] },
  );
  return JSON.parse(out);
}

/** Crates linked into the server binary: normal dependencies (not dev nor build) reachable from it. */
function rustPackages() {
  const found = new Map();
  for (const target of TARGETS) {
    const meta = cargoMetadata(target);
    const packages = new Map(meta.packages.map((p) => [p.id, p]));
    const nodes = new Map(meta.resolve.nodes.map((n) => [n.id, n]));
    const members = new Set(meta.workspace_members);
    const start = meta.packages.find((p) => p.name === SERVER_BINARY && members.has(p.id));
    if (!start) throw new Error(`package ${SERVER_BINARY} not found in the Cargo workspace`);
    const stack = [start.id];
    const seen = new Set();
    while (stack.length) {
      const id = stack.pop();
      if (seen.has(id)) continue;
      seen.add(id);
      for (const dep of nodes.get(id)?.deps ?? []) {
        if (dep.dep_kinds.some((k) => k.kind === null)) stack.push(dep.pkg);
      }
    }
    for (const id of seen) {
      if (members.has(id)) continue; // our own crates
      const p = packages.get(id);
      const key = `${p.name}-${p.version}`;
      if (!found.has(key)) {
        found.set(key, {
          name: p.name,
          version: p.version,
          license: p.license ?? (p.license_file ? `see ${p.license_file}` : "not declared"),
          source: p.repository ?? `https://crates.io/crates/${p.name}`,
          authors: p.authors ?? [],
          dir: dirname(p.manifest_path),
          extra: p.license_file ? [join(dirname(p.manifest_path), p.license_file)] : [],
        });
      }
    }
  }
  return [...found.values()];
}

// ---------------------------------------------------------------------------------------------------------------------
// npm (node_modules layout: `nodeLinker: node-modules`)

function readJson(path) {
  return JSON.parse(readFileSync(path, "utf8"));
}

/** Node's lookup: `node_modules/<name>` in `from`, then in each parent folder up to the repository root. */
function packageDir(name, from) {
  for (let dir = from; ; dir = dirname(dir)) {
    const candidate = join(dir, "node_modules", name);
    if (existsSync(join(candidate, "package.json"))) return candidate;
    if (dir === ROOT || dirname(dir) === dir) return null;
  }
}

function licenseOf(pkg) {
  if (typeof pkg.license === "string") return pkg.license;
  if (pkg.license?.type) return pkg.license.type;
  if (Array.isArray(pkg.licenses)) return pkg.licenses.map((l) => l.type ?? l).join(" OR ");
  return "not declared";
}

function authorsOf(pkg) {
  const name = (a) => (typeof a === "string" ? a : a?.name);
  return [pkg.author, ...(pkg.contributors ?? [])].map(name).filter(Boolean);
}

function sourceOf(pkg) {
  const repo = typeof pkg.repository === "string" ? pkg.repository : pkg.repository?.url;
  return (repo ?? pkg.homepage ?? `https://www.npmjs.com/package/${pkg.name}`).replace(/^git\+/, "").replace(/\.git$/, "");
}

function npmPackages() {
  const found = new Map();
  const workspace = join(ROOT, BUNDLED_WORKSPACE);
  const roots = Object.keys(readJson(join(workspace, "package.json")).dependencies ?? {}).map((name) => [name, workspace]);
  roots.push(...EMBEDDED_DEV_PACKAGES.map((name) => [name, ROOT]));
  const stack = [...roots];
  while (stack.length) {
    const [name, from] = stack.pop();
    const dir = packageDir(name, from);
    if (!dir) {
      // An optional dependency for another platform is simply not installed.
      continue;
    }
    const pkg = readJson(join(dir, "package.json"));
    const key = `${pkg.name}@${pkg.version}`;
    if (found.has(key)) continue;
    found.set(key, { name: pkg.name, version: pkg.version, license: licenseOf(pkg), source: sourceOf(pkg), authors: authorsOf(pkg), dir, extra: [] });
    for (const dep of Object.keys({ ...pkg.dependencies, ...pkg.optionalDependencies })) stack.push([dep, dir]);
  }
  return [...found.values()];
}

// ---------------------------------------------------------------------------------------------------------------------
// Output

/** Text files with LF endings, so that the result is the same on Windows and Linux. */
function normalized(bytes) {
  return bytes.includes(0) ? bytes : Buffer.from(bytes.toString("utf8").replace(/\r\n?/g, "\n"));
}

function licenseFiles(entry) {
  const files = readdirSync(entry.dir)
    .filter((f) => LICENSE_FILE.test(f) && statSync(join(entry.dir, f)).isFile())
    .map((f) => join(entry.dir, f));
  for (const f of entry.extra) if (existsSync(f) && !files.includes(f)) files.push(f);
  return files.sort();
}

const byName = (a, b) => a.name.localeCompare(b.name) || a.version.localeCompare(b.version, undefined, { numeric: true });

/**
 * Stores each distinct text once in `texts/` and returns, for every package, the names of its texts there.
 * The name starts with a hash of the content: identical texts collapse, different ones never collide.
 */
function store(outDir, texts, entries) {
  return entries.sort(byName).map((e) => {
    const files = licenseFiles(e).map((f) => {
      const content = normalized(readFileSync(f));
      const hash = createHash("sha256").update(content).digest("hex").slice(0, 12);
      if (!texts.has(hash)) {
        const name = `${hash}-${relative(e.dir, f).replace(/[\\/]/g, "__")}`;
        writeFileSync(join(outDir, "texts", name), content);
        texts.set(hash, name);
      }
      return { label: relative(e.dir, f).replace(/\\/g, "/"), name: texts.get(hash) };
    });
    return { ...e, files };
  });
}

const cell = (s) => String(s).replace(/\|/g, "\\|").replace(/\s+/g, " ");

function table(rows) {
  const lines = ["| Name | Version | License | Files | Source |", "| --- | --- | --- | --- | --- |"];
  for (const r of rows) {
    // Without a license file, the declared authors are the only copyright notice available.
    const authors = r.authors.length ? ` (authors: ${r.authors.map((a) => a.replace(/\s*<[^>]*>/g, "")).join(", ")})` : "";
    const files = r.files.length ? r.files.map((f) => `[${cell(f.label)}](texts/${encodeURI(f.name)})`).join(", ") : `**none shipped**${authors}`;
    lines.push(`| ${cell(r.name)} | ${cell(r.version)} | ${cell(r.license)} | ${files} | ${cell(r.source)} |`);
  }
  return lines.join("\n");
}

function generate(outDir) {
  rmSync(outDir, { recursive: true, force: true });
  mkdirSync(join(outDir, "texts"), { recursive: true });
  const stored = new Map(); // content hash → file name in texts/, shared by both ecosystems
  const rust = store(outDir, stored, rustPackages());
  const npm = store(outDir, stored, npmPackages());
  const missing = [...rust, ...npm].filter((r) => !r.files.length).length;
  const texts = stored.size;
  const readme = `# Third-party licenses

kura-cms is distributed under the GNU Affero General Public License v3.0 or later (\`LICENSE\`, next to this folder in the image).
It includes the third-party software listed below, each under its own license. \`texts/\` holds the license and notice files
those packages ship (${texts} distinct texts: a text shared by several packages is stored once); the table gives the license they declare.

Generated by \`scripts/third-party-licenses.mjs\` when the image is built.

- **Server** (Rust): the ${rust.length} crates linked into \`${SERVER_BINARY}\` (Linux arm64 and amd64), without the development and build-only ones.
- **Administration** (npm): the ${npm.length} packages bundled into the administration interface, and Tailwind CSS, whose base styles
  are part of every built stylesheet.
${missing ? `\n${missing} package(s) declare a license but ship no license file ("none shipped" below): their declared license applies,
with their declared authors as copyright holders.\n` : ""}
## Server (Rust)

${table(rust)}

## Administration (npm)

${table(npm)}
`;
  writeFileSync(join(outDir, "README.md"), readme);
  return { rust: rust.length, npm: npm.length, missing, texts };
}

const outFlag = process.argv.indexOf("--out");
const out = outFlag > 0 && process.argv[outFlag + 1] ? resolve(process.argv[outFlag + 1]) : join(ROOT, "THIRD_PARTY_LICENSES");
const { rust, npm, missing, texts } = generate(out);
console.log(`${out}: ${rust} crates, ${npm} npm packages, ${texts} license texts${missing ? `, ${missing} package(s) without a license file` : ""}.`);
