import fs from 'node:fs'
import path from 'node:path'
import process from 'node:process'

const root = process.cwd()
const read = (relative) => fs.readFileSync(path.join(root, relative), 'utf8')

const cargo = read('src-tauri/Cargo.toml')
const main = read('src-tauri/src/main.rs')
const backend = read('src-tauri/src/analysis_jobs.rs')
const api = read('src/api/analysis-api.ts')
const explorer = read('src/components/media-pool/media-pool-explorer.tsx')
const panel = read('src/components/media-pool/sequence-planner-panel.tsx')
const engine = read('src-tauri/crates/archetype-engine/src/lib.rs')
const timelineEngine = read('src-tauri/crates/timeline-engine/src/lib.rs')
const lua = read('src-tauri/resources/modules/autosubs_core.lua')

if (!cargo.includes('crates/archetype-engine')) throw new Error('archetype-engine is not a workspace member')
if (!cargo.includes('archetype-engine = { path = "crates/archetype-engine" }')) {
  throw new Error('archetype-engine is not wired as a local dependency')
}
if (!cargo.includes('timeline-engine = { path = "crates/timeline-engine" }')) {
  throw new Error('timeline-engine is not wired as a local dependency')
}

const commands = [
  'list_archetypes', 'save_archetype', 'duplicate_archetype',
  'import_archetype', 'export_archetype', 'delete_archetype',
  'generate_sequence_plan', 'update_sequence_plan', 'replace_sequence_item',
  'preflight_sequence_timeline', 'publish_sequence_timeline',
]
for (const command of commands) {
  if (!main.includes(`analysis_jobs::${command}`)) throw new Error(`Tauri command not registered: ${command}`)
  if (!backend.includes(`fn ${command}`)) throw new Error(`Rust command missing: ${command}`)
  if (!api.includes(`'${command}'`)) throw new Error(`Frontend invoke missing: ${command}`)
}

if (api.includes('127.0.0.1') || panel.includes('127.0.0.1') || panel.includes('56002')) {
  throw new Error('Sequence frontend must use Tauri IPC, never the Lua HTTP server')
}
if (!explorer.includes('<SequencePlannerPanel')) throw new Error('Sequence planner is not mounted in review')

const editorCapabilities = [
  ['JSON.parse', 'JSON import/validation'],
  ['exportArchetype', 'archetype export'],
  ['importArchetype', 'archetype import'],
  ['analysis.sequence.moveUp', 'reordering'],
  ['locked:', 'locking'],
  ['role:', 'role editing'],
  ['items.filter', 'removal'],
  ['replaceSequenceItem', 'replacement'],
  ['updateSequencePlan', 'Rust-backed persistence'],
  ['preflightSequenceTimeline', 'timeline preflight'],
  ['publishSequenceTimeline', 'confirmed Resolve publication'],
]
for (const [token, capability] of editorCapabilities) {
  if (!panel.includes(token)) throw new Error(`Sequence editor lacks ${capability}`)
}

for (const [token, invariant] of [
  ['TimelineWriteMode', 'explicit new/duplicate mode'],
  ['timeline_preflight_stale', 'stale preflight protection'],
  ['timeline_sequence_incomplete', 'non-blocking incomplete warning'],
  ['Sha256', 'deterministic preflight token'],
]) {
  const combined = `${timelineEngine}\n${backend}`
  if (!combined.includes(token)) throw new Error(`Timeline engine lacks ${invariant}`)
}
for (const token of [
  'CreateSequenceTimeline', 'find_media_pool_item_by_id', 'AppendToTimeline',
  'DeleteTimelines', 'GetSourceStartFrame', 'GetSourceEndFrame',
  'timeline_range_verification_failed', 'rollback_sequence_timeline',
]) {
  if (!lua.includes(token)) throw new Error(`Resolve timeline writer lacks ${token}`)
}
for (const token of [
  'source_duration_seconds', 'timeline_source_range_out_of_bounds', 'timeline_writes',
  'timeline_receipt_verification_failed', 'timeline_preflight_already_published',
]) {
  const combined = `${timelineEngine}\n${backend}`
  if (!combined.includes(token)) throw new Error(`Timeline hardening lacks ${token}`)
}

const invariants = [
  ['ARCHETYPE_SCHEMA_VERSION', 'versioned archetype schema'],
  ['SEQUENCE_SCHEMA_VERSION', 'versioned sequence schema'],
  ['DEFAULT_DURATION_TOLERANCE', 'default duration tolerance'],
  ['visual_signal_pending', 'visual signal warning'],
  ['sequence_required_slot_missing', 'incomplete required-slot warning'],
  ['MAX_CANDIDATES_PER_SLOT', 'bounded search'],
  ['atomic_json', 'atomic persistence'],
]
for (const [token, invariant] of invariants) {
  if (!engine.includes(token)) throw new Error(`Engine lacks ${invariant}`)
}

const localeCodes = ['en', 'es', 'de', 'fr', 'ja', 'ko', 'ru', 'zh']
const leafPaths = (value, prefix = '') => Object.entries(value).flatMap(([key, child]) => {
  const next = prefix ? `${prefix}.${key}` : key
  return child && typeof child === 'object' ? leafPaths(child, next) : [next]
}).sort()
const canonical = JSON.parse(read('src/i18n/locales/en/translation.json')).analysis.sequence
const expected = leafPaths(canonical)
for (const code of localeCodes) {
  const sequence = JSON.parse(read(`src/i18n/locales/${code}/translation.json`)).analysis.sequence
  if (JSON.stringify(leafPaths(sequence)) !== JSON.stringify(expected)) {
    throw new Error(`Sequence translations differ in ${code}`)
  }
}

const operationalDocs = [
  '../README.md', '../CONTRIBUTING.md', '../Resolve-Integration/README.md',
  '../docs/phase-6/archetypes-sequencing.md', '../docs/phase-6/vibevoice-asr-evaluation.md',
].filter((relative) => fs.existsSync(path.join(root, relative)))
for (const relative of operationalDocs) {
  const content = read(relative)
  if (/\b(macOS|Linux)\b/i.test(content)) {
    throw new Error(`Unsupported platform instructions found in operational documentation: ${relative}`)
  }
}

console.log(`Sequencing contract OK: ${commands.length} commands, ${editorCapabilities.length} editor capabilities, ${localeCodes.length} locales.`)
