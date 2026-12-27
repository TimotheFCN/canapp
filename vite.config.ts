import { defineConfig } from 'vite-plus'

const generated = ['packages/api/openapi.json', 'packages/api/src/schema.ts']

export default defineConfig({
  fmt: {
    printWidth: 120,
    semi: false,
    singleQuote: true,
    sortPackageJson: true,
    ignorePatterns: [...generated, 'pnpm-lock.yaml', '**/*.toml', '**/dist/**', 'target/**'],
  },
  lint: {
    plugins: ['typescript', 'react', 'oxc', 'unicorn', 'import'],
    jsPlugins: [{ name: 'vite-plus', specifier: 'vite-plus/oxlint-plugin' }],
    options: { typeAware: true, typeCheck: true },
    ignorePatterns: [...generated, '**/dist/**', 'target/**'],
    rules: {
      'vite-plus/prefer-vite-plus-imports': 'error',
    },
  },
})
