import { defineConfigWithVueTs, vueTsConfigs } from "@vue/eslint-config-typescript"
import prettier from "eslint-config-prettier/flat"
import vue from "eslint-plugin-vue"
import { globalIgnores } from "eslint/config"

export default defineConfigWithVueTs(
  globalIgnores(["dist", "src/api/schema.d.ts", "test-results", "playwright-report"]),
  vue.configs["flat/recommended"],
  vueTsConfigs.recommendedTypeChecked,
  { rules: { "@typescript-eslint/no-misused-promises": "off" } },
  prettier,
)
