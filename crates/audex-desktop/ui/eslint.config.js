import js from "@eslint/js";
import reactHooks from "eslint-plugin-react-hooks";
import tseslint from "typescript-eslint";

export default tseslint.config(
  { ignores: ["dist", "node_modules"] },
  js.configs.recommended,
  ...tseslint.configs.recommended,
  {
    files: ["src/**/*.{ts,tsx}"],
    plugins: {
      "react-hooks": reactHooks
    },
    rules: {
      ...reactHooks.configs.recommended.rules,
      "@typescript-eslint/no-unused-vars": [
        "error",
        { argsIgnorePattern: "^_", varsIgnorePattern: "^_" }
      ]
    }
  },
  {
    files: ["src/**/*.{ts,tsx}"],
    ignores: ["src/services/**", "src/tests/**"],
    rules: {
      "no-restricted-imports": [
        "error",
        {
          patterns: [
            {
              group: ["@tauri-apps/*", "@tauri-apps/**"],
              message: "Solo src/services/ puede importar APIs de Tauri."
            },
            {
              group: ["**/backendDtos", "**/backendDtos.*", "**/mappers", "**/mappers.*"],
              message: "Solo src/services/ puede conocer DTOs y mapeadores internos."
            }
          ]
        }
      ]
    }
  }
);
