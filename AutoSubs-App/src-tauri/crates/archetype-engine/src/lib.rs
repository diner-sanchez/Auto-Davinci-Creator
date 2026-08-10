use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::cmp::Ordering;
use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};
use std::fs::{self, File};
use std::io::Write;
use std::path::{Path, PathBuf};
use uuid::Uuid;

pub const ARCHETYPE_SCHEMA_VERSION: u32 = 1;
pub const SEQUENCE_SCHEMA_VERSION: u32 = 1;
pub const DEFAULT_DURATION_TOLERANCE: f32 = 0.2;
pub const PLANNER_VERSION: &str = "spanish-rules-v1";
const MAX_CANDIDATES_PER_SLOT: usize = 12;
const MAX_BEAM_WIDTH: usize = 64;

#[derive(Debug, thiserror::Error)]
pub enum ArchetypeError {
    #[error("{code}")]
    Typed {
        code: String,
        detail: Option<String>,
    },
    #[error("I/O error: {0}")]
    Io(#[from] std::io::Error),
    #[error("invalid JSON: {0}")]
    Json(#[from] serde_json::Error),
}

impl ArchetypeError {
    pub fn typed(code: impl Into<String>, detail: impl Into<Option<String>>) -> Self {
        Self::Typed {
            code: code.into(),
            detail: detail.into(),
        }
    }

    pub fn code(&self) -> &str {
        match self {
            Self::Typed { code, .. } => code,
            Self::Io(_) => "archetype_io_error",
            Self::Json(_) => "archetype_invalid_json",
        }
    }
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum AspectRatio {
    #[serde(rename = "16:9")]
    Landscape,
    #[serde(rename = "9:16")]
    Portrait,
    #[serde(rename = "1:1")]
    Square,
}

impl AspectRatio {
    pub const ALL: [Self; 3] = [Self::Landscape, Self::Portrait, Self::Square];
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, PartialOrd, Ord, Hash)]
#[serde(rename_all = "snake_case")]
pub enum NarrativeRole {
    Problem,
    Proposal,
    Evidence,
    Commitment,
    Benefit,
    Invitation,
    CallToAction,
    Context,
    Position,
    Impact,
    Hook,
    Closing,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, PartialOrd, Ord, Hash)]
#[serde(rename_all = "snake_case")]
pub enum VisualSignal {
    Location,
    Audience,
    Arrival,
    Movement,
    Reactions,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct ArchetypeSlot {
    pub id: String,
    pub role: NarrativeRole,
    pub required: bool,
    pub min_duration_seconds: f32,
    pub ideal_duration_seconds: f32,
    pub max_duration_seconds: f32,
    pub weight: f32,
    #[serde(default)]
    pub required_signals: Vec<NarrativeRole>,
    pub visual_signal: Option<VisualSignal>,
    pub max_cuts: u32,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct NarrativeTransition {
    pub from: NarrativeRole,
    pub to: NarrativeRole,
    pub weight: f32,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase", default)]
pub struct PlannerWeights {
    pub existing_score: f32,
    pub narrative_compatibility: f32,
    pub duration_fit: f32,
    pub source_diversity: f32,
    pub repetition_penalty: f32,
    pub approval_priority: f32,
}

impl Default for PlannerWeights {
    fn default() -> Self {
        Self {
            existing_score: 0.3,
            narrative_compatibility: 0.3,
            duration_fit: 0.15,
            source_diversity: 0.1,
            repetition_penalty: 0.1,
            approval_priority: 0.15,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct ArchetypeDefinition {
    pub schema_version: u32,
    pub id: String,
    pub name: String,
    pub description: String,
    #[serde(default)]
    pub built_in: bool,
    pub target_duration_seconds: f32,
    pub duration_tolerance: f32,
    pub default_format: AspectRatio,
    pub supported_formats: Vec<AspectRatio>,
    #[serde(default)]
    pub weights: PlannerWeights,
    pub max_total_cuts: u32,
    pub slots: Vec<ArchetypeSlot>,
    #[serde(default)]
    pub transitions: Vec<NarrativeTransition>,
}

impl ArchetypeDefinition {
    pub fn validate(&self) -> Result<(), ArchetypeError> {
        if self.schema_version != ARCHETYPE_SCHEMA_VERSION {
            return Err(ArchetypeError::typed(
                "archetype_schema_unsupported",
                Some(self.schema_version.to_string()),
            ));
        }
        if !valid_id(&self.id) || self.name.trim().is_empty() {
            return Err(ArchetypeError::typed("archetype_identity_invalid", None));
        }
        if !(10.0..=600.0).contains(&self.target_duration_seconds)
            || !(0.0..=0.5).contains(&self.duration_tolerance)
        {
            return Err(ArchetypeError::typed("archetype_duration_invalid", None));
        }
        let formats: BTreeSet<_> = self.supported_formats.iter().copied().collect();
        if formats.is_empty()
            || formats.len() != self.supported_formats.len()
            || !formats.contains(&self.default_format)
        {
            return Err(ArchetypeError::typed("archetype_formats_invalid", None));
        }
        if self.slots.is_empty() || self.max_total_cuts == 0 {
            return Err(ArchetypeError::typed("archetype_slots_required", None));
        }
        let mut ids = HashSet::new();
        for slot in &self.slots {
            if !valid_id(&slot.id) || !ids.insert(slot.id.as_str()) {
                return Err(ArchetypeError::typed("archetype_slot_id_invalid", None));
            }
            if slot.max_cuts == 0
                || slot.min_duration_seconds <= 0.0
                || slot.ideal_duration_seconds < slot.min_duration_seconds
                || slot.max_duration_seconds < slot.ideal_duration_seconds
                || slot.weight < 0.0
            {
                return Err(ArchetypeError::typed(
                    "archetype_slot_duration_invalid",
                    Some(slot.id.clone()),
                ));
            }
            if slot.visual_signal.is_some() && slot.required {
                return Err(ArchetypeError::typed(
                    "archetype_visual_slot_must_be_optional",
                    Some(slot.id.clone()),
                ));
            }
            if slot
                .required_signals
                .iter()
                .any(|signal| *signal != slot.role)
            {
                return Err(ArchetypeError::typed(
                    "archetype_slot_signal_invalid",
                    Some(slot.id.clone()),
                ));
            }
        }
        if self.max_total_cuts < self.slots.iter().filter(|slot| slot.required).count() as u32 {
            return Err(ArchetypeError::typed("archetype_cut_limit_invalid", None));
        }
        for transition in &self.transitions {
            if transition.weight < 0.0 || !transition.weight.is_finite() {
                return Err(ArchetypeError::typed("archetype_transition_invalid", None));
            }
        }
        let weights = &self.weights;
        if [
            weights.existing_score,
            weights.narrative_compatibility,
            weights.duration_fit,
            weights.source_diversity,
            weights.repetition_penalty,
            weights.approval_priority,
        ]
        .iter()
        .any(|value| !value.is_finite() || *value < 0.0)
        {
            return Err(ArchetypeError::typed("archetype_weights_invalid", None));
        }
        Ok(())
    }
}

fn valid_id(value: &str) -> bool {
    !value.is_empty()
        && value.len() <= 96
        && value.chars().all(|character| {
            character.is_ascii_alphanumeric() || matches!(character, '-' | '_' | '.')
        })
}

fn spoken_slot(
    id: &str,
    role: NarrativeRole,
    required: bool,
    min: f32,
    ideal: f32,
    max: f32,
) -> ArchetypeSlot {
    ArchetypeSlot {
        id: id.into(),
        role,
        required,
        min_duration_seconds: min,
        ideal_duration_seconds: ideal,
        max_duration_seconds: max,
        weight: if required { 1.0 } else { 0.6 },
        required_signals: vec![role],
        visual_signal: None,
        max_cuts: 1,
    }
}

fn visual_slot(id: &str, role: NarrativeRole, signal: VisualSignal) -> ArchetypeSlot {
    ArchetypeSlot {
        id: id.into(),
        role,
        required: false,
        min_duration_seconds: 1.0,
        ideal_duration_seconds: 3.0,
        max_duration_seconds: 6.0,
        weight: 0.25,
        required_signals: Vec::new(),
        visual_signal: Some(signal),
        max_cuts: 2,
    }
}

fn definition(
    id: &str,
    name: &str,
    description: &str,
    duration: f32,
    default_format: AspectRatio,
    slots: Vec<ArchetypeSlot>,
) -> ArchetypeDefinition {
    let transitions = slots
        .iter()
        .filter(|slot| slot.visual_signal.is_none())
        .map(|slot| slot.role)
        .collect::<Vec<_>>()
        .windows(2)
        .map(|roles| NarrativeTransition {
            from: roles[0],
            to: roles[1],
            weight: 1.0,
        })
        .collect();
    ArchetypeDefinition {
        schema_version: ARCHETYPE_SCHEMA_VERSION,
        id: id.into(),
        name: name.into(),
        description: description.into(),
        built_in: true,
        target_duration_seconds: duration,
        duration_tolerance: DEFAULT_DURATION_TOLERANCE,
        default_format,
        supported_formats: AspectRatio::ALL.to_vec(),
        weights: PlannerWeights::default(),
        max_total_cuts: slots.iter().map(|slot| slot.max_cuts).sum(),
        slots,
        transitions,
    }
}

pub fn builtin_archetypes() -> Vec<ArchetypeDefinition> {
    use NarrativeRole::*;
    use VisualSignal::*;
    vec![
        definition(
            "builtin.invitation",
            "Invitación o convocatoria",
            "Convoca a una actividad y cierra con una acción concreta.",
            45.0,
            AspectRatio::Landscape,
            vec![
                spoken_slot("hook", Hook, true, 3.0, 6.0, 10.0),
                spoken_slot("context", Context, true, 5.0, 9.0, 14.0),
                spoken_slot("invitation", Invitation, true, 6.0, 11.0, 16.0),
                spoken_slot("benefit", Benefit, false, 4.0, 8.0, 13.0),
                spoken_slot("call_to_action", CallToAction, true, 4.0, 7.0, 11.0),
                spoken_slot("closing", Closing, true, 3.0, 5.0, 9.0),
                visual_slot("location_visual", Context, Location),
            ],
        ),
        definition(
            "builtin.rally",
            "Lanzamiento regional o mitin",
            "Presenta el contexto regional, la propuesta y el compromiso ante el público.",
            90.0,
            AspectRatio::Landscape,
            vec![
                spoken_slot("hook", Hook, true, 5.0, 10.0, 16.0),
                spoken_slot("context", Context, true, 7.0, 13.0, 20.0),
                spoken_slot("problem", Problem, false, 7.0, 13.0, 20.0),
                spoken_slot("proposal", Proposal, true, 9.0, 17.0, 26.0),
                spoken_slot("commitment", Commitment, true, 8.0, 15.0, 23.0),
                spoken_slot("impact", Impact, true, 7.0, 13.0, 20.0),
                spoken_slot("call_to_action", CallToAction, true, 6.0, 10.0, 16.0),
                spoken_slot("closing", Closing, true, 4.0, 7.0, 12.0),
                visual_slot("audience_visual", Context, Audience),
            ],
        ),
        definition(
            "builtin.caravan",
            "Caravana o recorrido",
            "Conecta el recorrido territorial con beneficios y compromisos.",
            60.0,
            AspectRatio::Landscape,
            vec![
                spoken_slot("hook", Hook, true, 4.0, 7.0, 11.0),
                spoken_slot("context", Context, true, 6.0, 11.0, 17.0),
                spoken_slot("benefit", Benefit, true, 7.0, 13.0, 20.0),
                spoken_slot("commitment", Commitment, true, 7.0, 13.0, 20.0),
                spoken_slot("call_to_action", CallToAction, true, 5.0, 9.0, 14.0),
                spoken_slot("closing", Closing, false, 3.0, 6.0, 10.0),
                visual_slot("arrival_visual", Context, Arrival),
                visual_slot("movement_visual", Context, Movement),
            ],
        ),
        definition(
            "builtin.proposal",
            "Video de propuesta",
            "Expone un problema, una propuesta verificable y su beneficio.",
            60.0,
            AspectRatio::Landscape,
            vec![
                spoken_slot("hook", Hook, true, 4.0, 7.0, 11.0),
                spoken_slot("problem", Problem, true, 6.0, 11.0, 17.0),
                spoken_slot("proposal", Proposal, true, 8.0, 15.0, 23.0),
                spoken_slot("evidence", Evidence, true, 6.0, 11.0, 18.0),
                spoken_slot("benefit", Benefit, true, 6.0, 10.0, 16.0),
                spoken_slot("closing", Closing, true, 3.0, 6.0, 10.0),
            ],
        ),
        definition(
            "builtin.testimonial",
            "Testimonio o respaldo",
            "Construye credibilidad mediante contexto, evidencia e impacto personal.",
            60.0,
            AspectRatio::Landscape,
            vec![
                spoken_slot("hook", Hook, true, 4.0, 7.0, 11.0),
                spoken_slot("context", Context, true, 6.0, 11.0, 17.0),
                spoken_slot("evidence", Evidence, true, 8.0, 15.0, 23.0),
                spoken_slot("impact", Impact, true, 7.0, 13.0, 20.0),
                spoken_slot("commitment", Commitment, false, 5.0, 9.0, 15.0),
                spoken_slot("closing", Closing, true, 3.0, 6.0, 10.0),
                visual_slot("reactions_visual", Impact, Reactions),
            ],
        ),
        definition(
            "builtin.achievement",
            "Logro o gestión",
            "Demuestra una gestión con evidencia, impacto y beneficio ciudadano.",
            60.0,
            AspectRatio::Landscape,
            vec![
                spoken_slot("hook", Hook, true, 4.0, 7.0, 11.0),
                spoken_slot("context", Context, true, 5.0, 9.0, 15.0),
                spoken_slot("evidence", Evidence, true, 8.0, 15.0, 23.0),
                spoken_slot("impact", Impact, true, 7.0, 13.0, 20.0),
                spoken_slot("benefit", Benefit, true, 6.0, 11.0, 17.0),
                spoken_slot("closing", Closing, true, 3.0, 5.0, 9.0),
                visual_slot("location_visual", Context, Location),
            ],
        ),
        definition(
            "builtin.position",
            "Posición o respuesta",
            "Fija una posición, aporta evidencia y formula un compromiso.",
            60.0,
            AspectRatio::Landscape,
            vec![
                spoken_slot("hook", Hook, true, 4.0, 7.0, 11.0),
                spoken_slot("context", Context, true, 5.0, 9.0, 15.0),
                spoken_slot("position", Position, true, 8.0, 15.0, 23.0),
                spoken_slot("evidence", Evidence, true, 6.0, 11.0, 18.0),
                spoken_slot("commitment", Commitment, true, 7.0, 13.0, 20.0),
                spoken_slot("closing", Closing, true, 3.0, 5.0, 9.0),
            ],
        ),
        definition(
            "builtin.short_reel",
            "Reel corto",
            "Condensa un gancho, una idea central y una llamada a la acción.",
            30.0,
            AspectRatio::Portrait,
            vec![
                spoken_slot("hook", Hook, true, 2.0, 4.0, 7.0),
                spoken_slot("problem", Problem, false, 3.0, 6.0, 9.0),
                spoken_slot("proposal", Proposal, true, 5.0, 9.0, 14.0),
                spoken_slot("call_to_action", CallToAction, true, 3.0, 6.0, 9.0),
                spoken_slot("closing", Closing, true, 2.0, 4.0, 7.0),
                visual_slot("reactions_visual", Impact, Reactions),
            ],
        ),
    ]
}

pub fn builtin_archetype(id: &str) -> Option<ArchetypeDefinition> {
    builtin_archetypes().into_iter().find(|item| item.id == id)
}

#[derive(Debug, Clone)]
pub struct ArchetypeStore {
    directory: PathBuf,
}

impl ArchetypeStore {
    pub fn new(app_data_dir: impl AsRef<Path>) -> Result<Self, ArchetypeError> {
        let directory = app_data_dir.as_ref().join("analysis/v1/archetypes");
        fs::create_dir_all(&directory)?;
        Ok(Self { directory })
    }

    pub fn directory(&self) -> &Path {
        &self.directory
    }

    pub fn list(&self) -> Result<Vec<ArchetypeDefinition>, ArchetypeError> {
        let mut items = builtin_archetypes();
        let mut custom = Vec::new();
        for entry in fs::read_dir(&self.directory)? {
            let path = entry?.path();
            if path
                .extension()
                .is_some_and(|extension| extension == "json")
            {
                let definition: ArchetypeDefinition = serde_json::from_reader(File::open(path)?)?;
                definition.validate()?;
                if definition.built_in || builtin_archetype(&definition.id).is_some() {
                    return Err(ArchetypeError::typed("archetype_builtin_shadowed", None));
                }
                custom.push(definition);
            }
        }
        custom.sort_by(|left, right| {
            left.name
                .cmp(&right.name)
                .then_with(|| left.id.cmp(&right.id))
        });
        items.extend(custom);
        Ok(items)
    }

    pub fn get(&self, id: &str) -> Result<ArchetypeDefinition, ArchetypeError> {
        if let Some(definition) = builtin_archetype(id) {
            return Ok(definition);
        }
        if !valid_id(id) {
            return Err(ArchetypeError::typed("archetype_identity_invalid", None));
        }
        let path = self.path_for(id);
        if !path.is_file() {
            return Err(ArchetypeError::typed(
                "archetype_not_found",
                Some(id.into()),
            ));
        }
        let definition: ArchetypeDefinition = serde_json::from_reader(File::open(path)?)?;
        definition.validate()?;
        Ok(definition)
    }

    pub fn save(
        &self,
        mut definition: ArchetypeDefinition,
    ) -> Result<ArchetypeDefinition, ArchetypeError> {
        if definition.built_in || builtin_archetype(&definition.id).is_some() {
            return Err(ArchetypeError::typed("archetype_builtin_read_only", None));
        }
        definition.built_in = false;
        definition.validate()?;
        atomic_json(&self.path_for(&definition.id), &definition)?;
        Ok(definition)
    }

    pub fn duplicate(&self, id: &str, name: &str) -> Result<ArchetypeDefinition, ArchetypeError> {
        if name.trim().is_empty() {
            return Err(ArchetypeError::typed("archetype_name_required", None));
        }
        let mut definition = self.get(id)?;
        definition.id = format!("custom.{}", Uuid::new_v4());
        definition.name = name.trim().into();
        definition.built_in = false;
        self.save(definition)
    }

    pub fn import_json(&self, json: &str) -> Result<ArchetypeDefinition, ArchetypeError> {
        let mut definition: ArchetypeDefinition = serde_json::from_str(json)?;
        definition.validate()?;
        definition.id = format!("custom.{}", Uuid::new_v4());
        definition.built_in = false;
        self.save(definition)
    }

    pub fn export_json(&self, id: &str) -> Result<String, ArchetypeError> {
        let definition = self.get(id)?;
        Ok(format!("{}\n", serde_json::to_string_pretty(&definition)?))
    }

    pub fn delete(&self, id: &str) -> Result<(), ArchetypeError> {
        if builtin_archetype(id).is_some() {
            return Err(ArchetypeError::typed("archetype_builtin_read_only", None));
        }
        if !valid_id(id) {
            return Err(ArchetypeError::typed("archetype_identity_invalid", None));
        }
        let path = self.path_for(id);
        if !path.is_file() {
            return Err(ArchetypeError::typed(
                "archetype_not_found",
                Some(id.into()),
            ));
        }
        fs::remove_file(path)?;
        Ok(())
    }

    fn path_for(&self, id: &str) -> PathBuf {
        self.directory.join(format!("{id}.json"))
    }
}

fn atomic_json<T: Serialize>(path: &Path, value: &T) -> Result<(), ArchetypeError> {
    let parent = path
        .parent()
        .ok_or_else(|| ArchetypeError::typed("archetype_storage_path_invalid", None))?;
    fs::create_dir_all(parent)?;
    let temporary = parent.join(format!(
        ".{}.{}.tmp",
        path.file_name().unwrap_or_default().to_string_lossy(),
        Uuid::new_v4()
    ));
    {
        let mut file = File::create(&temporary)?;
        serde_json::to_writer_pretty(&mut file, value)?;
        file.write_all(b"\n")?;
        file.sync_all()?;
    }
    replace_file(&temporary, path)?;
    Ok(())
}

#[cfg(windows)]
fn replace_file(temporary: &Path, path: &Path) -> Result<(), ArchetypeError> {
    use std::os::windows::ffi::OsStrExt;
    use windows_sys::Win32::Storage::FileSystem::{
        MOVEFILE_REPLACE_EXISTING, MOVEFILE_WRITE_THROUGH, MoveFileExW,
    };
    let from: Vec<u16> = temporary.as_os_str().encode_wide().chain(Some(0)).collect();
    let to: Vec<u16> = path.as_os_str().encode_wide().chain(Some(0)).collect();
    let result = unsafe {
        MoveFileExW(
            from.as_ptr(),
            to.as_ptr(),
            MOVEFILE_REPLACE_EXISTING | MOVEFILE_WRITE_THROUGH,
        )
    };
    if result == 0 {
        return Err(std::io::Error::last_os_error().into());
    }
    Ok(())
}

#[cfg(not(windows))]
fn replace_file(temporary: &Path, path: &Path) -> Result<(), ArchetypeError> {
    fs::rename(temporary, path)?;
    Ok(())
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct ArchetypeSelection {
    pub archetype_id: String,
    pub target_duration_seconds: f32,
    pub format: AspectRatio,
}

impl ArchetypeSelection {
    pub fn validate(&self, definition: &ArchetypeDefinition) -> Result<(), ArchetypeError> {
        if self.archetype_id != definition.id {
            return Err(ArchetypeError::typed("sequence_archetype_mismatch", None));
        }
        let tolerance = definition.duration_tolerance;
        let minimum = definition.target_duration_seconds * (1.0 - tolerance);
        let maximum = definition.target_duration_seconds * (1.0 + tolerance);
        if self.target_duration_seconds < minimum || self.target_duration_seconds > maximum {
            return Err(ArchetypeError::typed(
                "sequence_duration_out_of_range",
                None,
            ));
        }
        if !definition.supported_formats.contains(&self.format) {
            return Err(ArchetypeError::typed("sequence_format_unsupported", None));
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum CandidateReviewStatus {
    Pending,
    Approved,
    Rejected,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct SequenceCandidate {
    pub id: String,
    pub asset_id: String,
    pub source_path: PathBuf,
    pub start: f64,
    pub end: f64,
    pub transcript: String,
    pub existing_score: f32,
    pub review_status: CandidateReviewStatus,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct RoleClassification {
    pub role: NarrativeRole,
    pub score: f32,
    pub reasons: Vec<String>,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum SequenceManualState {
    Automatic,
    Modified,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct SequenceItem {
    pub id: String,
    pub slot_id: String,
    pub candidate_id: String,
    pub asset_id: String,
    pub source_path: PathBuf,
    pub start: f64,
    pub end: f64,
    pub role: NarrativeRole,
    pub score: f32,
    #[serde(default)]
    pub reasons: Vec<String>,
    pub order: u32,
    pub manual_state: SequenceManualState,
    #[serde(default)]
    pub locked: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct SequenceWarning {
    pub code: String,
    pub slot_id: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct SequencePlan {
    pub schema_version: u32,
    pub id: String,
    pub planner_version: String,
    pub archetype_id: String,
    pub target_duration_seconds: f32,
    pub format: AspectRatio,
    pub language: String,
    pub revision: u32,
    pub complete: bool,
    pub total_duration_seconds: f64,
    #[serde(default)]
    pub warnings: Vec<SequenceWarning>,
    #[serde(default)]
    pub items: Vec<SequenceItem>,
}

pub fn language_is_spanish(language: &str) -> bool {
    let language = language.trim().to_ascii_lowercase();
    language == "es"
        || language == "spa"
        || language.starts_with("es-")
        || language.starts_with("es_")
}

pub fn classify_spanish(text: &str) -> Vec<RoleClassification> {
    let normalized = normalize_text(text);
    let tokens: HashSet<_> = normalized.split_whitespace().collect();
    let mut result = Vec::new();
    let rules: &[(NarrativeRole, &[&str], &str)] = &[
        (
            NarrativeRole::Problem,
            &[
                "problema",
                "crisis",
                "falta",
                "abandono",
                "inseguridad",
                "desempleo",
                "corrupcion",
                "dificultad",
                "necesitamos resolver",
            ],
            "sequence_reason_problem_signal",
        ),
        (
            NarrativeRole::Proposal,
            &[
                "proponemos",
                "propuesta",
                "vamos a crear",
                "crearemos",
                "plan",
                "solucion",
                "implementaremos",
                "construiremos",
            ],
            "sequence_reason_proposal_signal",
        ),
        (
            NarrativeRole::Evidence,
            &[
                "datos",
                "cifra",
                "por ciento",
                "logramos",
                "demostramos",
                "resultado",
                "segun",
                "hechos",
                "millones",
                "mil",
            ],
            "sequence_reason_evidence_signal",
        ),
        (
            NarrativeRole::Commitment,
            &[
                "me comprometo",
                "nos comprometemos",
                "cumpliremos",
                "garantizaremos",
                "no descansaremos",
                "vamos a cumplir",
                "mi compromiso",
            ],
            "sequence_reason_commitment_signal",
        ),
        (
            NarrativeRole::Benefit,
            &[
                "beneficio",
                "mejorara",
                "oportunidades",
                "bienestar",
                "calidad de vida",
                "para las familias",
                "para todos",
                "mas empleo",
            ],
            "sequence_reason_benefit_signal",
        ),
        (
            NarrativeRole::Invitation,
            &[
                "te invito",
                "los invito",
                "les invitamos",
                "acompananos",
                "ven",
                "asiste",
                "nos vemos",
                "este sabado",
                "este domingo",
            ],
            "sequence_reason_invitation_signal",
        ),
        (
            NarrativeRole::CallToAction,
            &[
                "vota",
                "voten",
                "unete",
                "participa",
                "comparte",
                "apoya",
                "acompana",
                "defiende",
                "hagamoslo",
                "juntos",
            ],
            "sequence_reason_call_to_action_signal",
        ),
        (
            NarrativeRole::Context,
            &[
                "hoy",
                "aqui",
                "durante",
                "desde",
                "en nuestro",
                "en esta",
                "municipio",
                "region",
                "departamento",
                "barrio",
                "comunidad",
            ],
            "sequence_reason_context_signal",
        ),
        (
            NarrativeRole::Position,
            &[
                "mi posicion",
                "nuestra posicion",
                "rechazo",
                "apoyo",
                "estoy de acuerdo",
                "no aceptamos",
                "defendemos",
                "sostengo",
                "frente a",
            ],
            "sequence_reason_position_signal",
        ),
        (
            NarrativeRole::Impact,
            &[
                "impacto",
                "cambio",
                "transformo",
                "beneficio a",
                "familias beneficiadas",
                "hizo posible",
                "antes y despues",
                "me cambio",
            ],
            "sequence_reason_impact_signal",
        ),
        (
            NarrativeRole::Hook,
            &[
                "sabias que",
                "imagina",
                "te has preguntado",
                "basta ya",
                "atencion",
                "esto tiene que cambiar",
                "quiero contarles",
                "escucha",
            ],
            "sequence_reason_hook_signal",
        ),
        (
            NarrativeRole::Closing,
            &[
                "gracias",
                "hasta pronto",
                "nos vemos",
                "cuenten conmigo",
                "seguimos adelante",
                "el futuro es nuestro",
                "vamos juntos",
            ],
            "sequence_reason_closing_signal",
        ),
    ];
    for (role, phrases, reason) in rules {
        let matches = phrases
            .iter()
            .filter(|phrase| phrase_matches(&normalized, &tokens, phrase))
            .count();
        if matches > 0 {
            result.push(RoleClassification {
                role: *role,
                score: (0.62 + 0.12 * (matches.saturating_sub(1) as f32)).min(1.0),
                reasons: vec![(*reason).into()],
            });
        }
    }
    if (text.trim_end().ends_with('?') || text.trim_start().starts_with(['¿', '¡']))
        && !result.iter().any(|item| item.role == NarrativeRole::Hook)
    {
        result.push(RoleClassification {
            role: NarrativeRole::Hook,
            score: 0.58,
            reasons: vec!["sequence_reason_hook_punctuation".into()],
        });
    }
    if result.is_empty() && normalized.split_whitespace().count() >= 4 {
        result.push(RoleClassification {
            role: NarrativeRole::Context,
            score: 0.42,
            reasons: vec!["sequence_reason_context_fallback".into()],
        });
    }
    result.sort_by(|left, right| {
        right
            .score
            .partial_cmp(&left.score)
            .unwrap_or(Ordering::Equal)
            .then_with(|| left.role.cmp(&right.role))
    });
    result
}

fn normalize_text(text: &str) -> String {
    text.to_lowercase()
        .chars()
        .map(|character| match character {
            'á' | 'à' | 'ä' | 'â' => 'a',
            'é' | 'è' | 'ë' | 'ê' => 'e',
            'í' | 'ì' | 'ï' | 'î' => 'i',
            'ó' | 'ò' | 'ö' | 'ô' => 'o',
            'ú' | 'ù' | 'ü' | 'û' => 'u',
            'ñ' => 'n',
            character if character.is_alphanumeric() => character,
            _ => ' ',
        })
        .collect::<String>()
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
}

fn phrase_matches(normalized: &str, tokens: &HashSet<&str>, phrase: &str) -> bool {
    let phrase = normalize_text(phrase);
    if phrase.contains(' ') {
        normalized.contains(&phrase)
    } else {
        tokens.contains(phrase.as_str())
    }
}

#[derive(Clone)]
struct CandidateProfile<'a> {
    candidate: &'a SequenceCandidate,
    classifications: BTreeMap<NarrativeRole, RoleClassification>,
}

#[derive(Clone)]
enum Choice {
    Candidate(usize, f32, Vec<String>),
    Locked(SequenceItem),
    Empty,
}

#[derive(Clone)]
struct BeamState {
    choices: Vec<Choice>,
    used_candidates: HashSet<String>,
    source_counts: HashMap<String, usize>,
    selected_texts: Vec<String>,
    score: f32,
    total_duration: f64,
    signature: String,
}

pub fn generate_sequence_plan(
    definition: &ArchetypeDefinition,
    selection: &ArchetypeSelection,
    language: &str,
    candidates: &[SequenceCandidate],
    previous: Option<&SequencePlan>,
) -> Result<SequencePlan, ArchetypeError> {
    definition.validate()?;
    selection.validate(definition)?;
    if !language_is_spanish(language) {
        return Err(ArchetypeError::typed(
            "sequence_language_unsupported",
            Some(language.into()),
        ));
    }
    let profiles: Vec<_> = candidates
        .iter()
        .filter(|candidate| candidate.review_status != CandidateReviewStatus::Rejected)
        .filter(|candidate| {
            candidate.end > candidate.start && !candidate.transcript.trim().is_empty()
        })
        .map(|candidate| CandidateProfile {
            candidate,
            classifications: classify_spanish(&candidate.transcript)
                .into_iter()
                .map(|classification| (classification.role, classification))
                .collect(),
        })
        .collect();
    let profile_by_id: HashMap<_, _> = profiles
        .iter()
        .enumerate()
        .map(|(index, profile)| (profile.candidate.id.as_str(), index))
        .collect();
    let previous_locked: HashMap<_, _> = previous
        .into_iter()
        .flat_map(|plan| &plan.items)
        .filter(|item| item.locked)
        .filter(|item| profile_by_id.contains_key(item.candidate_id.as_str()))
        .map(|item| (item.slot_id.as_str(), item.clone()))
        .collect();
    let scale = selection.target_duration_seconds / definition.target_duration_seconds;
    let mut beam = vec![BeamState {
        choices: Vec::new(),
        used_candidates: HashSet::new(),
        source_counts: HashMap::new(),
        selected_texts: Vec::new(),
        score: 0.0,
        total_duration: 0.0,
        signature: String::new(),
    }];

    for slot in &definition.slots {
        if slot.visual_signal.is_some() {
            for state in &mut beam {
                state.choices.push(Choice::Empty);
                state.signature.push_str("~visual|");
            }
            continue;
        }
        if let Some(item) = previous_locked.get(slot.id.as_str()) {
            for state in &mut beam {
                let mut item = item.clone();
                if !item
                    .reasons
                    .iter()
                    .any(|reason| reason == "sequence_reason_locked_preserved")
                {
                    item.reasons.push("sequence_reason_locked_preserved".into());
                }
                state.used_candidates.insert(item.candidate_id.clone());
                *state
                    .source_counts
                    .entry(item.asset_id.clone())
                    .or_default() += 1;
                state.selected_texts.push(
                    profiles[*profile_by_id
                        .get(item.candidate_id.as_str())
                        .expect("locked profile")]
                    .candidate
                    .transcript
                    .clone(),
                );
                state.total_duration += item.end - item.start;
                state.score += item.score;
                state.signature.push_str(&item.candidate_id);
                state.signature.push('|');
                state.choices.push(Choice::Locked(item));
            }
            continue;
        }

        let mut expanded = Vec::new();
        for state in &beam {
            let mut scored = profiles
                .iter()
                .enumerate()
                .filter(|(_, profile)| !state.used_candidates.contains(&profile.candidate.id))
                .filter_map(|(index, profile)| {
                    candidate_slot_score(definition, slot, scale, profile, state)
                        .map(|(score, reasons)| (index, score, reasons))
                })
                .collect::<Vec<_>>();
            scored.sort_by(|left, right| {
                right
                    .1
                    .partial_cmp(&left.1)
                    .unwrap_or(Ordering::Equal)
                    .then_with(|| {
                        profiles[left.0]
                            .candidate
                            .id
                            .cmp(&profiles[right.0].candidate.id)
                    })
            });
            scored.truncate(MAX_CANDIDATES_PER_SLOT);
            for (index, score, reasons) in scored {
                let profile = &profiles[index];
                let mut next = state.clone();
                next.used_candidates.insert(profile.candidate.id.clone());
                *next
                    .source_counts
                    .entry(profile.candidate.asset_id.clone())
                    .or_default() += 1;
                next.selected_texts
                    .push(profile.candidate.transcript.clone());
                next.score += score * slot.weight;
                next.total_duration += profile.candidate.end - profile.candidate.start;
                next.signature.push_str(&profile.candidate.id);
                next.signature.push('|');
                next.choices.push(Choice::Candidate(index, score, reasons));
                expanded.push(next);
            }
            let mut empty = state.clone();
            if slot.required {
                empty.score -= 1.0 * slot.weight;
            }
            empty.signature.push_str("~empty|");
            empty.choices.push(Choice::Empty);
            expanded.push(empty);
        }
        expanded.sort_by(compare_beam_states);
        expanded.truncate(MAX_BEAM_WIDTH);
        beam = expanded;
    }

    for state in &mut beam {
        let target = selection.target_duration_seconds as f64;
        let distance = ((state.total_duration - target).abs() / target.max(1.0)).min(1.0) as f32;
        state.score += (1.0 - distance) * definition.weights.duration_fit;
    }
    beam.sort_by(compare_beam_states);
    let best = beam.into_iter().next().unwrap_or(BeamState {
        choices: Vec::new(),
        used_candidates: HashSet::new(),
        source_counts: HashMap::new(),
        selected_texts: Vec::new(),
        score: 0.0,
        total_duration: 0.0,
        signature: String::new(),
    });
    let revision = previous.map_or(1, |plan| plan.revision.saturating_add(1));
    let mut plan = SequencePlan {
        schema_version: SEQUENCE_SCHEMA_VERSION,
        id: sequence_plan_id(definition, selection),
        planner_version: PLANNER_VERSION.into(),
        archetype_id: definition.id.clone(),
        target_duration_seconds: selection.target_duration_seconds,
        format: selection.format,
        language: language.into(),
        revision,
        complete: false,
        total_duration_seconds: 0.0,
        warnings: Vec::new(),
        items: Vec::new(),
    };
    for (slot, choice) in definition.slots.iter().zip(best.choices) {
        match choice {
            Choice::Candidate(index, score, reasons) => {
                let candidate = profiles[index].candidate;
                plan.items.push(SequenceItem {
                    id: sequence_item_id(&slot.id, &candidate.id),
                    slot_id: slot.id.clone(),
                    candidate_id: candidate.id.clone(),
                    asset_id: candidate.asset_id.clone(),
                    source_path: candidate.source_path.clone(),
                    start: candidate.start,
                    end: candidate.end,
                    role: slot.role,
                    score,
                    reasons,
                    order: 0,
                    manual_state: SequenceManualState::Automatic,
                    locked: false,
                });
            }
            Choice::Locked(item) => plan.items.push(item),
            Choice::Empty => {}
        }
    }
    normalize_sequence_plan(definition, &mut plan);
    validate_sequence_plan(definition, &plan, candidates)?;
    Ok(plan)
}

fn compare_beam_states(left: &BeamState, right: &BeamState) -> Ordering {
    right
        .score
        .partial_cmp(&left.score)
        .unwrap_or(Ordering::Equal)
        .then_with(|| left.signature.cmp(&right.signature))
}

fn candidate_slot_score(
    definition: &ArchetypeDefinition,
    slot: &ArchetypeSlot,
    scale: f32,
    profile: &CandidateProfile<'_>,
    state: &BeamState,
) -> Option<(f32, Vec<String>)> {
    let classification = profile.classifications.get(&slot.role).or_else(|| {
        related_roles(slot.role)
            .iter()
            .filter_map(|role| profile.classifications.get(role))
            .max_by(|left, right| {
                left.score
                    .partial_cmp(&right.score)
                    .unwrap_or(Ordering::Equal)
            })
    })?;
    let related = classification.role != slot.role;
    let narrative = classification.score * if related { 0.72 } else { 1.0 };
    if narrative < 0.4 {
        return None;
    }
    let duration = (profile.candidate.end - profile.candidate.start) as f32;
    let minimum = slot.min_duration_seconds * scale;
    let ideal = slot.ideal_duration_seconds * scale;
    let maximum = slot.max_duration_seconds * scale;
    if duration < minimum || duration > maximum {
        return None;
    }
    let duration_fit = triangular(duration, minimum, ideal, maximum);
    let source_diversity = if state
        .source_counts
        .contains_key(&profile.candidate.asset_id)
    {
        0.0
    } else {
        1.0
    };
    let repetition = state
        .selected_texts
        .iter()
        .map(|text| text_similarity(text, &profile.candidate.transcript))
        .fold(0.0_f32, f32::max);
    let approved = profile.candidate.review_status == CandidateReviewStatus::Approved;
    let approval_score = if approved { 1.0 } else { 0.0 };
    let weights = &definition.weights;
    let score = profile.candidate.existing_score.clamp(0.0, 1.0) * weights.existing_score
        + narrative * weights.narrative_compatibility
        + duration_fit * weights.duration_fit
        + source_diversity * weights.source_diversity
        + approval_score * weights.approval_priority
        - repetition * weights.repetition_penalty;
    let mut reasons = classification.reasons.clone();
    reasons.push(if approved {
        "sequence_reason_approved_priority".into()
    } else {
        "sequence_reason_pending_fill".into()
    });
    reasons.push("sequence_reason_duration_fit".into());
    if source_diversity > 0.0 {
        reasons.push("sequence_reason_source_diversity".into());
    }
    if related {
        reasons.push("sequence_reason_related_role".into());
    }
    Some((score, reasons))
}

fn related_roles(role: NarrativeRole) -> &'static [NarrativeRole] {
    use NarrativeRole::*;
    match role {
        Problem => &[Context, Position],
        Proposal => &[Commitment, Benefit],
        Evidence => &[Impact, Context],
        Commitment => &[Proposal, Position],
        Benefit => &[Impact, Proposal],
        Invitation => &[CallToAction, Context],
        CallToAction => &[Invitation, Closing],
        Context => &[Evidence, Problem],
        Position => &[Commitment, Problem],
        Impact => &[Benefit, Evidence],
        Hook => &[Problem, Position, Context],
        Closing => &[CallToAction, Commitment],
    }
}

fn triangular(value: f32, minimum: f32, ideal: f32, maximum: f32) -> f32 {
    if value < minimum || value > maximum {
        0.0
    } else if (maximum - minimum).abs() < f32::EPSILON {
        1.0
    } else if value <= ideal {
        if (ideal - minimum).abs() < f32::EPSILON {
            1.0
        } else {
            (value - minimum) / (ideal - minimum)
        }
    } else if (maximum - ideal).abs() < f32::EPSILON {
        1.0
    } else {
        (maximum - value) / (maximum - ideal)
    }
}

fn text_similarity(left: &str, right: &str) -> f32 {
    let left = normalize_text(left)
        .split_whitespace()
        .map(str::to_string)
        .collect::<HashSet<_>>();
    let right = normalize_text(right)
        .split_whitespace()
        .map(str::to_string)
        .collect::<HashSet<_>>();
    let union = left.union(&right).count();
    if union == 0 {
        0.0
    } else {
        left.intersection(&right).count() as f32 / union as f32
    }
}

fn sequence_plan_id(definition: &ArchetypeDefinition, selection: &ArchetypeSelection) -> String {
    let mut hash = Sha256::new();
    hash.update(definition.id.as_bytes());
    hash.update(selection.target_duration_seconds.to_le_bytes());
    hash.update(serde_json::to_vec(&selection.format).unwrap_or_default());
    format!("sequence-plan-{:x}", hash.finalize())
}

fn sequence_item_id(slot_id: &str, candidate_id: &str) -> String {
    let mut hash = Sha256::new();
    hash.update(slot_id.as_bytes());
    hash.update(candidate_id.as_bytes());
    format!("sequence-item-{:x}", hash.finalize())
}

pub fn normalize_sequence_plan(definition: &ArchetypeDefinition, plan: &mut SequencePlan) {
    plan.items.sort_by_key(|item| item.order);
    for (order, item) in plan.items.iter_mut().enumerate() {
        item.order = order as u32;
    }
    plan.total_duration_seconds = plan.items.iter().map(|item| item.end - item.start).sum();
    plan.warnings.clear();
    let populated: HashSet<_> = plan
        .items
        .iter()
        .map(|item| item.slot_id.as_str())
        .collect();
    for slot in &definition.slots {
        if slot.visual_signal.is_some() {
            plan.warnings.push(SequenceWarning {
                code: "visual_signal_pending".into(),
                slot_id: Some(slot.id.clone()),
            });
        } else if slot.required && !populated.contains(slot.id.as_str()) {
            plan.warnings.push(SequenceWarning {
                code: "sequence_required_slot_missing".into(),
                slot_id: Some(slot.id.clone()),
            });
        }
    }
    let minimum =
        plan.target_duration_seconds as f64 * (1.0 - definition.duration_tolerance as f64);
    let maximum =
        plan.target_duration_seconds as f64 * (1.0 + definition.duration_tolerance as f64);
    if plan.total_duration_seconds < minimum || plan.total_duration_seconds > maximum {
        plan.warnings.push(SequenceWarning {
            code: "sequence_duration_outside_tolerance".into(),
            slot_id: None,
        });
    }
    plan.complete = !plan
        .warnings
        .iter()
        .any(|warning| warning.code == "sequence_required_slot_missing");
}

pub fn validate_sequence_plan(
    definition: &ArchetypeDefinition,
    plan: &SequencePlan,
    candidates: &[SequenceCandidate],
) -> Result<(), ArchetypeError> {
    definition.validate()?;
    if plan.schema_version != SEQUENCE_SCHEMA_VERSION {
        return Err(ArchetypeError::typed("sequence_schema_unsupported", None));
    }
    ArchetypeSelection {
        archetype_id: plan.archetype_id.clone(),
        target_duration_seconds: plan.target_duration_seconds,
        format: plan.format,
    }
    .validate(definition)?;
    if !language_is_spanish(&plan.language) {
        return Err(ArchetypeError::typed("sequence_language_unsupported", None));
    }
    if plan.items.len() > definition.max_total_cuts as usize {
        return Err(ArchetypeError::typed("sequence_cut_limit_exceeded", None));
    }
    let slots: HashMap<_, _> = definition
        .slots
        .iter()
        .map(|slot| (slot.id.as_str(), slot))
        .collect();
    let candidates: HashMap<_, _> = candidates
        .iter()
        .map(|candidate| (candidate.id.as_str(), candidate))
        .collect();
    let mut item_ids = HashSet::new();
    let mut candidate_ids = HashSet::new();
    let mut slot_counts: HashMap<&str, u32> = HashMap::new();
    for (order, item) in plan.items.iter().enumerate() {
        if item.order != order as u32
            || !item_ids.insert(item.id.as_str())
            || !candidate_ids.insert(item.candidate_id.as_str())
        {
            return Err(ArchetypeError::typed(
                "sequence_order_or_identity_invalid",
                None,
            ));
        }
        let slot = slots.get(item.slot_id.as_str()).ok_or_else(|| {
            ArchetypeError::typed("sequence_slot_not_found", Some(item.slot_id.clone()))
        })?;
        if slot.visual_signal.is_some() {
            return Err(ArchetypeError::typed(
                "sequence_visual_signal_unverified",
                Some(item.slot_id.clone()),
            ));
        }
        let count = slot_counts.entry(item.slot_id.as_str()).or_default();
        *count += 1;
        if *count > slot.max_cuts {
            return Err(ArchetypeError::typed(
                "sequence_slot_cut_limit_exceeded",
                Some(item.slot_id.clone()),
            ));
        }
        let candidate = candidates.get(item.candidate_id.as_str()).ok_or_else(|| {
            ArchetypeError::typed(
                "sequence_candidate_not_found",
                Some(item.candidate_id.clone()),
            )
        })?;
        if candidate.review_status == CandidateReviewStatus::Rejected
            || candidate.asset_id != item.asset_id
            || candidate.source_path != item.source_path
            || !candidate.start.is_finite()
            || !candidate.end.is_finite()
            || !candidate.existing_score.is_finite()
            || !item.start.is_finite()
            || !item.end.is_finite()
            || (candidate.start - item.start).abs() > 0.001
            || (candidate.end - item.end).abs() > 0.001
            || item.end <= item.start
            || !item.score.is_finite()
        {
            return Err(ArchetypeError::typed(
                "sequence_candidate_invalid",
                Some(item.candidate_id.clone()),
            ));
        }
    }
    let total: f64 = plan.items.iter().map(|item| item.end - item.start).sum();
    if !plan.total_duration_seconds.is_finite()
        || !plan.target_duration_seconds.is_finite()
        || !total.is_finite()
        || (total - plan.total_duration_seconds).abs() > 0.001
    {
        return Err(ArchetypeError::typed(
            "sequence_duration_total_invalid",
            None,
        ));
    }
    Ok(())
}

pub fn replace_sequence_item(
    definition: &ArchetypeDefinition,
    candidates: &[SequenceCandidate],
    plan: &SequencePlan,
    item_id: &str,
) -> Result<SequencePlan, ArchetypeError> {
    validate_sequence_plan(definition, plan, candidates)?;
    let current = plan
        .items
        .iter()
        .find(|item| item.id == item_id)
        .ok_or_else(|| ArchetypeError::typed("sequence_item_not_found", None))?;
    if current.locked {
        return Err(ArchetypeError::typed("sequence_item_locked", None));
    }
    let slot = definition
        .slots
        .iter()
        .find(|slot| slot.id == current.slot_id)
        .ok_or_else(|| ArchetypeError::typed("sequence_slot_not_found", None))?;
    let used: HashSet<_> = plan
        .items
        .iter()
        .filter(|item| item.id != item_id)
        .map(|item| item.candidate_id.as_str())
        .collect();
    let state = BeamState {
        choices: Vec::new(),
        used_candidates: used.iter().map(|id| (*id).to_string()).collect(),
        source_counts: plan.items.iter().filter(|item| item.id != item_id).fold(
            HashMap::new(),
            |mut counts, item| {
                *counts.entry(item.asset_id.clone()).or_default() += 1;
                counts
            },
        ),
        selected_texts: plan
            .items
            .iter()
            .filter(|item| item.id != item_id)
            .filter_map(|item| {
                candidates
                    .iter()
                    .find(|candidate| candidate.id == item.candidate_id)
            })
            .map(|candidate| candidate.transcript.clone())
            .collect(),
        score: 0.0,
        total_duration: 0.0,
        signature: String::new(),
    };
    let scale = plan.target_duration_seconds / definition.target_duration_seconds;
    let mut alternatives = candidates
        .iter()
        .filter(|candidate| candidate.review_status != CandidateReviewStatus::Rejected)
        .filter(|candidate| {
            candidate.id != current.candidate_id && !used.contains(candidate.id.as_str())
        })
        .filter_map(|candidate| {
            let profile = CandidateProfile {
                candidate,
                classifications: classify_spanish(&candidate.transcript)
                    .into_iter()
                    .map(|classification| (classification.role, classification))
                    .collect(),
            };
            candidate_slot_score(definition, slot, scale, &profile, &state)
                .map(|(score, reasons)| (candidate, score, reasons))
        })
        .collect::<Vec<_>>();
    alternatives.sort_by(|left, right| {
        right
            .1
            .partial_cmp(&left.1)
            .unwrap_or(Ordering::Equal)
            .then_with(|| left.0.id.cmp(&right.0.id))
    });
    let (candidate, score, mut reasons) = alternatives
        .into_iter()
        .next()
        .ok_or_else(|| ArchetypeError::typed("sequence_alternative_not_found", None))?;
    reasons.push("sequence_reason_manual_replacement".into());
    let mut updated = plan.clone();
    let item = updated
        .items
        .iter_mut()
        .find(|item| item.id == item_id)
        .expect("validated item");
    *item = SequenceItem {
        id: sequence_item_id(&slot.id, &candidate.id),
        slot_id: slot.id.clone(),
        candidate_id: candidate.id.clone(),
        asset_id: candidate.asset_id.clone(),
        source_path: candidate.source_path.clone(),
        start: candidate.start,
        end: candidate.end,
        role: current.role,
        score,
        reasons,
        order: current.order,
        manual_state: SequenceManualState::Modified,
        locked: false,
    };
    updated.revision = updated.revision.saturating_add(1);
    normalize_sequence_plan(definition, &mut updated);
    validate_sequence_plan(definition, &updated, candidates)?;
    Ok(updated)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn candidate(
        id: &str,
        asset: &str,
        text: &str,
        score: f32,
        status: CandidateReviewStatus,
    ) -> SequenceCandidate {
        SequenceCandidate {
            id: id.into(),
            asset_id: asset.into(),
            source_path: PathBuf::from(format!("C:/media/{asset}.mp4")),
            start: 0.0,
            end: 7.0,
            transcript: text.into(),
            existing_score: score,
            review_status: status,
        }
    }

    fn candidate_with_duration(
        id: &str,
        asset: &str,
        text: &str,
        duration: f64,
    ) -> SequenceCandidate {
        let mut value = candidate(id, asset, text, 0.8, CandidateReviewStatus::Pending);
        value.end = duration;
        value
    }

    fn compact_definition() -> ArchetypeDefinition {
        definition(
            "builtin.test",
            "Prueba",
            "Prueba",
            20.0,
            AspectRatio::Landscape,
            vec![
                spoken_slot("problem", NarrativeRole::Problem, true, 4.0, 7.0, 10.0),
                spoken_slot("proposal", NarrativeRole::Proposal, true, 4.0, 7.0, 10.0),
                visual_slot("visual", NarrativeRole::Context, VisualSignal::Location),
            ],
        )
    }

    #[test]
    fn eight_builtins_are_valid_and_support_every_format() {
        let items = builtin_archetypes();
        assert_eq!(items.len(), 8);
        for item in items {
            item.validate().unwrap();
            assert!(item.built_in);
            assert_eq!(item.duration_tolerance, DEFAULT_DURATION_TOLERANCE);
            assert_eq!(item.supported_formats, AspectRatio::ALL);
        }
    }

    #[test]
    fn builtins_match_the_specified_duration_and_default_format() {
        let expected = [
            ("builtin.invitation", 45.0, AspectRatio::Landscape),
            ("builtin.rally", 90.0, AspectRatio::Landscape),
            ("builtin.caravan", 60.0, AspectRatio::Landscape),
            ("builtin.proposal", 60.0, AspectRatio::Landscape),
            ("builtin.testimonial", 60.0, AspectRatio::Landscape),
            ("builtin.achievement", 60.0, AspectRatio::Landscape),
            ("builtin.position", 60.0, AspectRatio::Landscape),
            ("builtin.short_reel", 30.0, AspectRatio::Portrait),
        ];
        for (id, duration, format) in expected {
            let definition = builtin_archetype(id).unwrap();
            assert_eq!(definition.target_duration_seconds, duration);
            assert_eq!(definition.default_format, format);
        }
    }

    #[test]
    fn schema_round_trip_preserves_slots_and_transitions() {
        let source = builtin_archetypes().remove(0);
        let json = serde_json::to_string_pretty(&source).unwrap();
        let restored: ArchetypeDefinition = serde_json::from_str(&json).unwrap();
        assert_eq!(source, restored);
        assert!(!restored.slots.is_empty());
        assert!(!restored.transitions.is_empty());
    }

    #[test]
    fn store_duplicates_imports_updates_and_deletes_custom_definitions() {
        let root = std::env::temp_dir().join(format!("archetype-engine-{}", Uuid::new_v4()));
        let store = ArchetypeStore::new(&root).unwrap();
        assert_eq!(store.list().unwrap().len(), 8);
        let duplicate = store
            .duplicate("builtin.invitation", "Convocatoria local")
            .unwrap();
        assert!(!duplicate.built_in);
        let mut updated = duplicate.clone();
        updated.description = "Actualizada".into();
        store.save(updated.clone()).unwrap();
        assert_eq!(store.get(&updated.id).unwrap().description, "Actualizada");
        let imported = store
            .import_json(&store.export_json(&updated.id).unwrap())
            .unwrap();
        assert_ne!(imported.id, updated.id);
        assert_eq!(store.list().unwrap().len(), 10);
        store.delete(&updated.id).unwrap();
        store.delete(&imported.id).unwrap();
        assert_eq!(store.list().unwrap().len(), 8);
        assert_eq!(
            store.delete("builtin.invitation").unwrap_err().code(),
            "archetype_builtin_read_only"
        );
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn planner_excludes_rejected_and_prioritizes_approved_candidates() {
        let definition = compact_definition();
        let selection = ArchetypeSelection {
            archetype_id: definition.id.clone(),
            target_duration_seconds: 20.0,
            format: AspectRatio::Landscape,
        };
        let candidates = vec![
            candidate(
                "rejected",
                "a",
                "El problema es la falta de empleo.",
                1.0,
                CandidateReviewStatus::Rejected,
            ),
            candidate(
                "pending",
                "a",
                "El problema es la falta de empleo.",
                0.9,
                CandidateReviewStatus::Pending,
            ),
            candidate(
                "approved",
                "b",
                "El problema es la inseguridad.",
                0.8,
                CandidateReviewStatus::Approved,
            ),
            candidate(
                "proposal",
                "c",
                "Proponemos un plan y construiremos soluciones.",
                0.8,
                CandidateReviewStatus::Pending,
            ),
        ];
        let plan =
            generate_sequence_plan(&definition, &selection, "es-CO", &candidates, None).unwrap();
        assert!(
            !plan
                .items
                .iter()
                .any(|item| item.candidate_id == "rejected")
        );
        assert!(
            plan.items
                .iter()
                .any(|item| item.candidate_id == "approved")
        );
        assert!(
            plan.warnings
                .iter()
                .any(|warning| warning.code == "visual_signal_pending")
        );
    }

    #[test]
    fn planner_is_deterministic_and_alternates_sources_on_ties() {
        let definition = compact_definition();
        let selection = ArchetypeSelection {
            archetype_id: definition.id.clone(),
            target_duration_seconds: 20.0,
            format: AspectRatio::Square,
        };
        let candidates = vec![
            candidate(
                "a-problem",
                "a",
                "El problema es la falta de empleo.",
                0.8,
                CandidateReviewStatus::Pending,
            ),
            candidate(
                "a-proposal",
                "a",
                "Proponemos un plan para crear oportunidades.",
                0.8,
                CandidateReviewStatus::Pending,
            ),
            candidate(
                "b-proposal",
                "b",
                "Proponemos un plan para crear oportunidades.",
                0.8,
                CandidateReviewStatus::Pending,
            ),
        ];
        let first =
            generate_sequence_plan(&definition, &selection, "spa", &candidates, None).unwrap();
        let second =
            generate_sequence_plan(&definition, &selection, "spa", &candidates, None).unwrap();
        assert_eq!(first, second);
        assert_eq!(first.items[0].asset_id, "a");
        assert_eq!(first.items[1].asset_id, "b");
    }

    #[test]
    fn regeneration_preserves_locked_editor_items() {
        let definition = compact_definition();
        let selection = ArchetypeSelection {
            archetype_id: definition.id.clone(),
            target_duration_seconds: 20.0,
            format: AspectRatio::Landscape,
        };
        let candidates = vec![
            candidate(
                "problem",
                "a",
                "El problema es la falta de empleo.",
                0.7,
                CandidateReviewStatus::Pending,
            ),
            candidate(
                "proposal",
                "b",
                "Proponemos un plan para crear oportunidades.",
                0.7,
                CandidateReviewStatus::Pending,
            ),
            candidate(
                "better",
                "c",
                "Proponemos una solucion y construiremos oportunidades.",
                1.0,
                CandidateReviewStatus::Approved,
            ),
        ];
        let mut initial =
            generate_sequence_plan(&definition, &selection, "es", &candidates, None).unwrap();
        let proposal = initial
            .items
            .iter_mut()
            .find(|item| item.slot_id == "proposal")
            .unwrap();
        proposal.locked = true;
        proposal.manual_state = SequenceManualState::Modified;
        let locked_id = proposal.candidate_id.clone();
        let regenerated =
            generate_sequence_plan(&definition, &selection, "es", &candidates, Some(&initial))
                .unwrap();
        let retained = regenerated
            .items
            .iter()
            .find(|item| item.slot_id == "proposal")
            .unwrap();
        assert_eq!(retained.candidate_id, locked_id);
        assert!(retained.locked);
        assert_eq!(retained.manual_state, SequenceManualState::Modified);
    }

    #[test]
    fn missing_required_slot_stays_empty_and_warns() {
        let definition = compact_definition();
        let selection = ArchetypeSelection {
            archetype_id: definition.id.clone(),
            target_duration_seconds: 20.0,
            format: AspectRatio::Landscape,
        };
        let candidates = vec![candidate(
            "problem",
            "a",
            "El problema es la falta de empleo.",
            0.8,
            CandidateReviewStatus::Pending,
        )];
        let plan =
            generate_sequence_plan(&definition, &selection, "es", &candidates, None).unwrap();
        assert!(!plan.complete);
        assert!(!plan.items.iter().any(|item| item.slot_id == "proposal"));
        assert!(plan.warnings.iter().any(|warning| {
            warning.code == "sequence_required_slot_missing"
                && warning.slot_id.as_deref() == Some("proposal")
        }));
    }

    #[test]
    fn planner_enforces_slot_duration_and_reports_total_tolerance() {
        let definition = compact_definition();
        let selection = ArchetypeSelection {
            archetype_id: definition.id.clone(),
            target_duration_seconds: 20.0,
            format: AspectRatio::Landscape,
        };
        let candidates = vec![
            candidate_with_duration("too-short", "a", "El problema es la falta de empleo.", 2.0),
            candidate_with_duration(
                "proposal",
                "b",
                "Proponemos un plan para crear oportunidades.",
                7.0,
            ),
        ];
        let plan =
            generate_sequence_plan(&definition, &selection, "es", &candidates, None).unwrap();
        assert!(
            !plan
                .items
                .iter()
                .any(|item| item.candidate_id == "too-short")
        );
        assert!(
            plan.warnings
                .iter()
                .any(|warning| warning.code == "sequence_required_slot_missing")
        );
        assert!(
            plan.warnings
                .iter()
                .any(|warning| warning.code == "sequence_duration_outside_tolerance")
        );
    }

    #[test]
    fn persisted_plan_rejects_reused_candidate_identity() {
        let definition = compact_definition();
        let selection = ArchetypeSelection {
            archetype_id: definition.id.clone(),
            target_duration_seconds: 20.0,
            format: AspectRatio::Landscape,
        };
        let candidates = vec![
            candidate(
                "problem",
                "a",
                "El problema es la falta de empleo.",
                0.8,
                CandidateReviewStatus::Pending,
            ),
            candidate(
                "proposal",
                "b",
                "Proponemos un plan para crear oportunidades.",
                0.8,
                CandidateReviewStatus::Pending,
            ),
        ];
        let mut plan =
            generate_sequence_plan(&definition, &selection, "es", &candidates, None).unwrap();
        let first = plan.items[0].clone();
        plan.items[1].candidate_id = first.candidate_id;
        plan.items[1].asset_id = first.asset_id;
        plan.items[1].source_path = first.source_path;
        plan.items[1].start = first.start;
        plan.items[1].end = first.end;
        let error = validate_sequence_plan(&definition, &plan, &candidates).unwrap_err();
        assert_eq!(error.code(), "sequence_order_or_identity_invalid");
    }

    #[test]
    fn unsupported_language_has_stable_error_code() {
        let definition = compact_definition();
        let selection = ArchetypeSelection {
            archetype_id: definition.id.clone(),
            target_duration_seconds: 20.0,
            format: AspectRatio::Landscape,
        };
        let error = generate_sequence_plan(&definition, &selection, "en", &[], None).unwrap_err();
        assert_eq!(error.code(), "sequence_language_unsupported");
    }

    #[test]
    fn best_unused_alternative_replaces_item_and_marks_it_modified() {
        let definition = compact_definition();
        let selection = ArchetypeSelection {
            archetype_id: definition.id.clone(),
            target_duration_seconds: 20.0,
            format: AspectRatio::Landscape,
        };
        let candidates = vec![
            candidate(
                "problem",
                "a",
                "El problema es la falta de empleo.",
                0.8,
                CandidateReviewStatus::Pending,
            ),
            candidate(
                "proposal",
                "b",
                "Proponemos un plan para crear oportunidades.",
                0.7,
                CandidateReviewStatus::Pending,
            ),
            candidate(
                "alternative",
                "c",
                "Proponemos una solucion y construiremos empleo.",
                0.9,
                CandidateReviewStatus::Approved,
            ),
        ];
        let plan =
            generate_sequence_plan(&definition, &selection, "es", &candidates, None).unwrap();
        let item = plan
            .items
            .iter()
            .find(|item| item.slot_id == "proposal")
            .unwrap();
        let updated = replace_sequence_item(&definition, &candidates, &plan, &item.id).unwrap();
        let replacement = updated
            .items
            .iter()
            .find(|item| item.slot_id == "proposal")
            .unwrap();
        assert_ne!(replacement.candidate_id, item.candidate_id);
        assert_eq!(replacement.manual_state, SequenceManualState::Modified);
    }
}
