// ESLint flat config of the administration (docs/BACKOFFICE.md, "Code quality").
// Formatting is Prettier's job (`yarn format`); ESLint only reports code problems.
import js from "@eslint/js";
import solid from "eslint-plugin-solid/configs/v2";
import globals from "globals";
import tseslint from "typescript-eslint";
import { defineConfig } from "eslint/config";

/** Messages shared by the `no-restricted-imports` blocks (a later block replaces the rule, so each one repeats them). */
const tanstackQuery = {
  name: "@tanstack/solid-query",
  importNames: ["useQuery", "useInfiniteQuery", "createQuery", "createInfiniteQuery"],
  message: "Use `useQuery` / `useInfiniteQuery` from `@/api/query` (non-suspending `data`, see docs/BACKOFFICE.md).",
};

export default defineConfig(
  { ignores: ["dist/", "public/", "e2e/", "src/api/schema.d.ts"] },

  js.configs.recommended,
  ...tseslint.configs.strictTypeChecked,
  ...tseslint.configs.stylisticTypeChecked,
  solid,

  {
    languageOptions: {
      globals: { ...globals.browser },
      // eslint-disable-next-line @typescript-eslint/no-unsafe-assignment
      parserOptions: { projectService: true, tsconfigRootDir: import.meta.dirname },
    },
    linterOptions: { reportUnusedDisableDirectives: "error" },
    rules: {
      // ---- Solid 2: eslint-plugin-solid is written for Solid 1.
      // `reactivity` does not know the split effects of Solid 2 (`createEffect(compute, apply)`, `onSettled`) nor the
      // non-suspending query proxy: it reports correct code. The rules of docs/BACKOFFICE.md ("SolidJS 2") replace it.
      "solid/reactivity": "off",
      // Solid 2 drops `draggable={false}`: the attribute must be the string "false" (see below).
      "solid/no-react-specific-props": "error",

      // ---- TypeScript
      "@typescript-eslint/no-unused-vars": ["error", { argsIgnorePattern: "^_", varsIgnorePattern: "^_", caughtErrors: "none" }],
      "@typescript-eslint/consistent-type-imports": ["error", { fixStyle: "inline-type-imports" }],
      "@typescript-eslint/restrict-template-expressions": ["error", { allowNumber: true }],
      // Event handlers and fire-and-forget actions return promises on purpose; awaited calls stay checked.
      "@typescript-eslint/no-misused-promises": ["error", { checksVoidReturn: { attributes: false, arguments: false } }],
      // `a || b` on strings is intended in this code base (empty string = missing).
      "@typescript-eslint/prefer-nullish-coalescing": ["error", { ignorePrimitives: { string: true, boolean: true } }],
      // The comma operator hides control flow (`return e.preventDefault(), x()`).
      "no-sequences": ["error", { allowInParentheses: false }],
      // `x == null` (null or undefined) is the one accepted loose comparison.
      eqeqeq: ["error", "always", { null: "ignore" }],
      // `let x!: T` assigned once, after a closure that uses it (test doubles): not a `const` candidate.
      "prefer-const": ["error", { ignoreReadBeforeAssign: true }],
      // `onClick={() => setOpen(false)}` is idiomatic Solid.
      "@typescript-eslint/no-confusing-void-expression": ["error", { ignoreArrowShorthand: true }],
      "no-console": ["warn", { allow: ["warn", "error"] }],

      // ---- Project conventions (CLAUDE.md, docs/BACKOFFICE.md)
      "no-restricted-imports": ["error", { paths: [tanstackQuery] }],
      "no-restricted-globals": [
        "error",
        { name: "fetch", message: "Every network call goes through `@/api/client` (or `lib/upload.ts` for uploads)." },
      ],
      "no-restricted-syntax": [
        "error",
        {
          selector: "JSXAttribute[name.name='draggable'] > JSXExpressionContainer > Literal[value=false]",
          message: 'Solid 2 drops `draggable={false}`: write `draggable="false"`.',
        },
        {
          selector: "JSXAttribute[name.name='style'] > Literal",
          message: "No HTML `style` attribute (CSP `style-src 'self'`): use `style={{ … }}` (CSSOM) or a class.",
        },
      ],
    },
  },

  // A feature never imports another one: shared code lives in `components/`, `lib/` or `api/`.
  {
    files: ["src/features/**"],
    rules: {
      "no-restricted-imports": [
        "error",
        {
          paths: [tanstackQuery],
          patterns: [
            {
              group: ["@/features/*", "../*/**"],
              message: "A feature does not import another feature: move the shared code to components/, lib/ or api/.",
            },
          ],
        },
      ],
    },
  },

  // The query wrapper is the one place allowed to use the TanStack hooks directly.
  { files: ["src/api/query.ts"], rules: { "no-restricted-imports": "off" } },

  // The API client is the one place allowed to call `fetch`.
  { files: ["src/api/client.ts"], rules: { "no-restricted-globals": "off" } },

  // Tests: mocks, stubs and fixtures need looser typing.
  {
    files: ["src/**/*.test.{ts,tsx}", "src/test/**"],
    languageOptions: { globals: { ...globals.vitest, ...globals.node } },
    rules: {
      "@typescript-eslint/no-non-null-assertion": "off",
      "@typescript-eslint/no-unsafe-assignment": "off",
      "@typescript-eslint/no-unsafe-member-access": "off",
      "@typescript-eslint/no-unsafe-call": "off",
      "@typescript-eslint/no-unsafe-argument": "off",
      "@typescript-eslint/no-explicit-any": "off",
      "@typescript-eslint/no-floating-promises": "off",
      "@typescript-eslint/unbound-method": "off",
      "@typescript-eslint/no-empty-function": "off",
      "@typescript-eslint/require-await": "off",
      "@typescript-eslint/no-unnecessary-type-assertion": "off",
      // jsdom polyfills (`src/test/setup.ts`) check for APIs the DOM types declare as always present.
      "@typescript-eslint/no-unnecessary-condition": "off",
      "no-restricted-globals": "off",
    },
  },

  // Configuration files run in Node, outside the TypeScript project.
  {
    files: ["*.config.{js,ts}"],
    extends: [tseslint.configs.disableTypeChecked],
    languageOptions: { globals: { ...globals.node }, parserOptions: { projectService: false, project: false } },
  },
);
