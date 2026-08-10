import { readFileSync } from "node:fs";
import { fileURLToPath } from "node:url";
import path from "node:path";

const appRoot = path.resolve(path.dirname(fileURLToPath(import.meta.url)), "..");
const read = (relativePath) => readFileSync(path.join(appRoot, relativePath), "utf8");

const endpoints = [
  "GetMediaPoolFolders",
  "GetFolderContents",
  "GetTimelines",
  "ValidateExplorerSelection",
];

const lua = read("src-tauri/resources/modules/autosubs_core.lua");
const api = read("src/api/resolve-api.ts");
for (const endpoint of endpoints) {
  if (!lua.includes(`function ${endpoint}(`)) {
    throw new Error(`Lua implementation missing for ${endpoint}`);
  }
  if (!lua.includes(`data.func == "${endpoint}"`)) {
    throw new Error(`Lua HTTP dispatcher missing for ${endpoint}`);
  }
  if (!api.includes(`func: '${endpoint}'`)) {
    throw new Error(`TypeScript wrapper missing for ${endpoint}`);
  }
}

const localeCodes = ["en", "es", "de", "fr", "ja", "ko", "ru", "zh"];
const leafPaths = (value, prefix = "") => Object.entries(value).flatMap(([key, child]) => {
  const next = prefix ? `${prefix}.${key}` : key;
  return child && typeof child === "object" ? leafPaths(child, next) : [next];
});
const locales = Object.fromEntries(localeCodes.map((code) => [
  code,
  JSON.parse(read(`src/i18n/locales/${code}/translation.json`)),
]));
const expectedKeys = [
  ...leafPaths(locales.en.navigation, "navigation"),
  ...leafPaths(locales.en.mediaExplorer, "mediaExplorer"),
].sort();
for (const code of localeCodes) {
  const actualKeys = [
    ...leafPaths(locales[code].navigation, "navigation"),
    ...leafPaths(locales[code].mediaExplorer, "mediaExplorer"),
  ].sort();
  if (JSON.stringify(actualKeys) !== JSON.stringify(expectedKeys)) {
    throw new Error(`Media explorer translations are out of sync for ${code}`);
  }
}

const explorer = read("src/components/media-pool/media-pool-explorer.tsx");
if (explorer.includes("127.0.0.1") || explorer.includes("56002")) {
  throw new Error("Frontend must not call the Lua HTTP server directly");
}

console.log(`Media explorer contract OK: ${endpoints.length} endpoints, ${localeCodes.length} locales.`);
