import {configDefaults,defineConfig} from "vitest/config";
// The OCR observation check uses node:test. Run it with `node --test`, not Vitest.
export default defineConfig({test:{environment:"jsdom",clearMocks:true,css:{include:[/tokens\.css/]},exclude:[...configDefaults.exclude,"scripts/check-ocr-observation.test.mjs"]}});
