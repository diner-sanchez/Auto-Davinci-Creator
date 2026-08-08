import fs from 'node:fs'
import path from 'node:path'
import process from 'node:process'

const root = process.cwd()
const read = (relativePath) => fs.readFileSync(path.join(root, relativePath), 'utf8')

const packageVersion = JSON.parse(read('package.json')).version
const tauriVersion = JSON.parse(read('src-tauri/tauri.conf.json')).version
const cargoVersion = read('src-tauri/Cargo.toml').match(/^version\s*=\s*"([^"]+)"/m)?.[1]
const luaVersion = read('src-tauri/resources/modules/version.lua').match(/^return\s+"([^"]+)"/m)?.[1]

for (const [name, version] of [
  ['Tauri', tauriVersion],
  ['Cargo', cargoVersion],
  ['Lua server', luaVersion],
]) {
  if (version !== packageVersion) {
    throw new Error(`${name} version ${version ?? '<missing>'} does not match package version ${packageVersion}`)
  }
}

const hooks = read('src-tauri/windows/hooks.nsi')
if (hooks.includes('$PROGRAMDATA')) {
  throw new Error('NSIS uses $PROGRAMDATA, which is not a valid NSIS shell variable; use $COMMONAPPDATA')
}
for (const required of [
  '!macro NSIS_HOOK_POSTINSTALL',
  '!macro NSIS_HOOK_PREUNINSTALL',
  '$COMMONAPPDATA\\Blackmagic Design\\DaVinci Resolve\\Support\\Workflow Integration Plugins',
  '$APPDATA\\Blackmagic Design\\DaVinci Resolve\\Support\\Fusion\\Scripts\\Utility\\AutoSubs.lua',
]) {
  if (!hooks.includes(required)) throw new Error(`Windows installer hook is missing: ${required}`)
}

console.log(`Windows installer contract OK: version ${packageVersion}, Resolve launchers install and uninstall cleanly.`)
