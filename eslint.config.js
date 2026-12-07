import tseslint from "typescript-eslint";

// Konfigurasi ESLint (flat config). Folder generated dan hasil build diabaikan.
export default tseslint.config(
  {
    ignores: [
      "dist/**",
      "node_modules/**",
      "src-tauri/**",
      "crates/**",
      "target/**",
      "ui/src/bindings/**",
    ],
  },
  ...tseslint.configs.recommended,
  {
    files: ["ui/src/**/*.{ts,tsx}", "vite.config.ts"],
    languageOptions: {
      ecmaVersion: 2022,
      sourceType: "module",
      parserOptions: { ecmaFeatures: { jsx: true } },
    },
    rules: {
      "@typescript-eslint/no-unused-vars": [
        "error",
        { argsIgnorePattern: "^_", varsIgnorePattern: "^_" },
      ],
    },
  },
);
