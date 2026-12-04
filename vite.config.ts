import { defineConfig } from 'vite-plus';

export default defineConfig({
  run: {
    tasks: {
      check: {
        // Cargo, SQLx, and generated-contract checks must run against current state.
        cache: false,
        command: [
          'vp run check:format',
          'vp run check:tooling',
          'vp run test:ci',
          'vp run test:tooling',
          'vp run check:rust-format',
          'vp run test:backend-boundaries',
          'vp run check:backend-boundaries',
          'vp run db:check',
          'vp run test:core',
          'vp run check:core',
          'vp run check:contracts',
          // The build depends on check:frontend; run that shared prerequisite once.
          'vp run build',
          'vp run test:frontend',
          'vp run check:unused',
          'vp run check:architecture',
          'vp run check:docs',
        ],
      },
    },
  },
  staged: {
    '*': 'vp check --fix --deny-warnings',
  },
  fmt: {
    singleQuote: true,
    sortImports: true,
    sortTailwindcss: {
      stylesheet: './apps/desktop/src/styles.css',
      functions: ['cn', 'clsx', 'cva'],
    },
    ignorePatterns: [
      '**/routeTree.gen.ts',
      '**/src-tauri/gen/**',
      '**/dist/**',
      '**/storybook-static/**',
      'packages/contracts/src/**',
      'docs/research/**',
      'docs/verification/**',
      '**/vendor/**',
      '.sqlx/**',
    ],
  },
  lint: {
    // An explicit list replaces Oxlint's defaults; retain their existing coverage.
    plugins: ['unicorn', 'typescript', 'oxc', 'react', 'jsx-a11y', 'import'],
    jsPlugins: [{ name: 'vite-plus', specifier: 'vite-plus/oxlint-plugin' }],
    ignorePatterns: [
      '**/routeTree.gen.ts',
      '**/src-tauri/**',
      '**/dist/**',
      '**/storybook-static/**',
      'packages/contracts/src/**',
    ],
    rules: {
      'vite-plus/prefer-vite-plus-imports': 'error',
      'react/rules-of-hooks': 'error',
      'react/exhaustive-deps': 'error',
      'react/only-export-components': ['error', { allowConstantExport: true }],
      // Keep Oxlint's experimental compiler-derived validation opt-in.
      'react/error-boundaries': 'off',
      'react/globals': 'off',
      'react/immutability': 'off',
      'react/incompatible-library': 'off',
      'react/preserve-manual-memoization': 'off',
      'react/purity': 'off',
      'react/refs': 'off',
      'react/set-state-in-effect': 'off',
      'react/set-state-in-render': 'off',
      'react/static-components': 'off',
      'react/use-memo': 'off',
      'react/void-use-memo': 'off',
      'jsx-a11y/alt-text': 'error',
      'jsx-a11y/aria-props': 'error',
      'jsx-a11y/aria-proptypes': 'error',
      'jsx-a11y/aria-unsupported-elements': 'error',
      'jsx-a11y/role-has-required-aria-props': 'error',
      'jsx-a11y/role-supports-aria-props': 'error',
      'jsx-a11y/click-events-have-key-events': 'error',
      'jsx-a11y/no-static-element-interactions': 'error',
      'jsx-a11y/label-has-associated-control': 'error',
      'jsx-a11y/control-has-associated-label': ['error', { depth: 4 }],
      // Named scroll regions must remain keyboard-scrollable.
      'jsx-a11y/no-noninteractive-tabindex': ['error', { roles: ['tabpanel', 'region'] }],
      // A live status is not necessarily a form calculation (`output`).
      'jsx-a11y/prefer-tag-over-role': 'off',
      'typescript/no-explicit-any': 'error',
      'typescript/no-unsafe-assignment': 'error',
      'typescript/no-unsafe-argument': 'error',
      'typescript/no-unsafe-call': 'error',
      'typescript/no-unsafe-member-access': 'error',
      'typescript/no-unsafe-return': 'error',
      'typescript/switch-exhaustiveness-check': 'error',
      'typescript/no-floating-promises': 'error',
      'typescript/no-misused-promises': 'error',
    },
    settings: {
      'jsx-a11y': {
        components: { Button: 'button', Input: 'input', NativeSelect: 'select' },
      },
    },
    overrides: [
      {
        files: ['apps/desktop/src/routes/**/*.tsx'],
        rules: {
          // TanStack's Vite plugin owns hot updates for the generated route export.
          'react/only-export-components': [
            'error',
            { allowConstantExport: true, allowExportNames: ['Route'] },
          ],
        },
      },
      {
        files: ['apps/desktop/src/**/*.{ts,tsx}', 'apps/desktop/.storybook/preview.ts'],
        excludeFiles: ['**/*.test.ts'],
        rules: {
          // Storybook's dependency types expose Node globals even in browser stories.
          'no-restricted-globals': [
            'error',
            {
              globals: [
                'process',
                'Buffer',
                'global',
                'gc',
                'setImmediate',
                'clearImmediate',
                '__dirname',
                '__filename',
                'require',
                'module',
                'exports',
              ],
              checkGlobalObject: true,
            },
          ],
          'import/no-nodejs-modules': 'error',
        },
      },
    ],
    options: { typeAware: true, typeCheck: true },
  },
});
