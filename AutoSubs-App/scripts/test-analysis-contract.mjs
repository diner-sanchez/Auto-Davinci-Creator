import fs from 'node:fs'
import path from 'node:path'
import process from 'node:process'

const root = process.cwd()
const main = fs.readFileSync(path.join(root, 'src-tauri/src/main.rs'), 'utf8')
const backend = fs.readFileSync(path.join(root, 'src-tauri/src/analysis_jobs.rs'), 'utf8')
const frontend = fs.readFileSync(path.join(root, 'src/api/analysis-api.ts'), 'utf8')
const explorer = fs.readFileSync(path.join(root, 'src/components/media-pool/media-pool-explorer.tsx'), 'utf8')
const commands = [
  'start_analysis_job', 'list_analysis_jobs', 'get_analysis_job', 'save_analysis_job',
  'cancel_analysis_job', 'retry_analysis_job', 'delete_analysis_job',
  'rescore_analysis_job', 'review_highlight_candidate',
  'review_all_highlight_candidates',
  'list_archetypes', 'save_archetype', 'duplicate_archetype',
  'import_archetype', 'export_archetype', 'delete_archetype',
  'generate_sequence_plan', 'update_sequence_plan', 'replace_sequence_item',
  'preflight_sequence_timeline', 'publish_sequence_timeline',
]

for (const command of commands) {
  if (!main.includes(`analysis_jobs::${command}`)) throw new Error(`Tauri command not registered: ${command}`)
  if (!backend.includes(`fn ${command}`)) throw new Error(`Backend command missing: ${command}`)
  if (!frontend.includes(`'${command}'`)) throw new Error(`Frontend invoke missing: ${command}`)
}
if (!backend.includes('"analysis-job-event"')) throw new Error('Analysis event is not emitted')
if (frontend.includes('127.0.0.1:56002')) throw new Error('Analysis frontend must not call the Lua server')
if (!explorer.includes('saveCurrentAnalysis')) throw new Error('Explicit analysis save action is missing')
if (!explorer.includes('deleteConfirmationOpen')) throw new Error('Analysis deletion must require confirmation')
if (!explorer.includes('selectedAssetIds')) throw new Error('Explicit media selection is missing')
const audioPreprocess = fs.readFileSync(path.join(root, 'src-tauri/src/audio_preprocess.rs'), 'utf8')
const analysisEngine = fs.readFileSync(path.join(root, 'src-tauri/crates/analysis-engine/src/lib.rs'), 'utf8')
if (audioPreprocess.includes('.stdout(')) throw new Error('Raw PCM must never travel through shell stdout events')
if (!analysisEngine.includes('repair_non_finite_audio_jobs')) throw new Error('Legacy non-finite repair is missing')
if (!analysisEngine.includes('validate_finite_numbers')) throw new Error('Finite-number persistence guard is missing')

const localesDir = path.join(root, 'src/i18n/locales')
const locales = fs.readdirSync(localesDir).filter((name) => fs.existsSync(path.join(localesDir, name, 'translation.json')))
if (locales.length !== 8) throw new Error(`Expected 8 locales, found ${locales.length}`)
const canonical = JSON.parse(fs.readFileSync(path.join(localesDir, 'en/translation.json'), 'utf8')).analysis
const shape = (value, prefix = '') => Object.entries(value).flatMap(([key, item]) =>
  item && typeof item === 'object' ? shape(item, `${prefix}${key}.`) : [`${prefix}${key}`]).sort()
const expected = shape(canonical)
for (const locale of locales) {
  const value = JSON.parse(fs.readFileSync(path.join(localesDir, locale, 'translation.json'), 'utf8')).analysis
  if (JSON.stringify(shape(value)) !== JSON.stringify(expected)) throw new Error(`Analysis translations differ in ${locale}`)
}

console.log(`Analysis contract OK: ${commands.length} commands, one event, ${locales.length} locales.`)
