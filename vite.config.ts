import { defineConfig } from 'vite-plus';

export default defineConfig({
  fmt: {
    singleQuote: true,
    ignorePatterns: [
      '**/routeTree.gen.ts',
      '**/src-tauri/**',
      '**/dist/**',
      '**/storybook-static/**',
      'packages/contracts/src/**',
      'docs/**',
      '.sqlx/**',
    ],
  },
  lint: {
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
      'typescript/no-floating-promises': 'error',
      'typescript/no-misused-promises': 'error',
    },
    options: { typeAware: true, typeCheck: true },
  },
});
