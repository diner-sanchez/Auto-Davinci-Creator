import { SupportedUiLanguage } from '@/i18n';

// Error message interface
export interface ErrorMsg {
    title: string;
    desc: string;
}

// Resolve Interfaces
export interface AudioInfo {
    path: string;
    markIn: number;
    markOut: number;
    offset: number;
}

export interface Template {
    value: string;
    label: string;
}
export interface Track {
    value: string;
    label: string;
}

export interface TimelineInfo {
    name: string;
    timelineId: string;
    templates: Template[];
    inputTracks: Track[];
    outputTracks: Track[];
    projectName: string;
}

export interface MediaPoolFolder {
    id: string;
    parentId: string;
    name: string;
    path: string;
    clipCount: number;
    stale: boolean;
    children: MediaPoolFolder[];
}

export interface MediaPoolFoldersResponse {
    projectId: string;
    projectName: string;
    currentFolderId: string;
    root: MediaPoolFolder;
}

export interface ResolveMarker {
    frame: number;
    color: string;
    name: string;
    note: string;
    duration: number;
    customData: string;
}

export type MediaPoolItemKind =
    | 'video'
    | 'audio'
    | 'image'
    | 'timeline'
    | 'compound'
    | 'unknown';

export interface MediaPoolItem {
    id: string;
    name: string;
    folderId: string;
    folderPath: string;
    kind: MediaPoolItemKind;
    eligible: boolean;
    offline: boolean;
    filePath: string;
    duration: string;
    frameRate: string;
    resolution: string;
    codec: string;
    audioChannels: string;
    dateCreated: string;
    startTimecode: string;
    clipColor: string;
    markers: ResolveMarker[];
    metadata: Record<string, unknown>;
    properties: Record<string, unknown>;
}

export interface FolderContentsResponse {
    folderId: string;
    folderName: string;
    folderPath: string;
    includeSubfolders: boolean;
    items: MediaPoolItem[];
}

export interface ResolveTrackInfo {
    index: number;
    name: string;
    enabled: boolean;
    locked: boolean;
    subtype: string;
}

export interface ResolveTimeline {
    id: string;
    name: string;
    current: boolean;
    startFrame: number;
    endFrame: number;
    startTimecode: string;
    frameRate: string;
    resolution: string;
    tracks: {
        video: ResolveTrackInfo[];
        audio: ResolveTrackInfo[];
        subtitle: ResolveTrackInfo[];
    };
}

export interface TimelinesResponse {
    projectId: string;
    projectName: string;
    currentTimelineId: string;
    timelines: ResolveTimeline[];
}

export type ExplorerValidationCode =
    | 'folder_not_found'
    | 'timeline_not_found'
    | 'folder_empty'
    | 'no_eligible_media'
    | 'contains_offline_media'
    | 'no_unlocked_video_track';

export interface ExplorerValidation {
    valid: boolean;
    errors: ExplorerValidationCode[];
    warnings: ExplorerValidationCode[];
    eligibleCount: number;
    totalCount: number;
}

export type AnalysisStage =
    | 'DISCOVERED' | 'QUEUED' | 'PREPROCESSING' | 'TRANSCRIBING'
    | 'SHOT_DETECTION' | 'AUDIO_ANALYSIS' | 'SEMANTIC_SEGMENTATION'
    | 'HIGHLIGHT_SCORING'
    | 'READY_FOR_REVIEW' | 'FAILED' | 'CANCELLED';

export interface AnalysisConfig {
    model: string;
    language?: string;
    enableGpu: boolean;
    enableDiarization: boolean;
    shotThreshold: number;
    audioWindowMs: number;
    silenceThresholdDb: number;
    minimumSilenceMs: number;
    minimumSegmentSeconds: number;
    maximumSegmentSeconds: number;
    segmentMarginMs: number;
    force: boolean;
}

export interface AnalysisAssetSnapshot {
    id: string;
    resolveId: string;
    name: string;
    path: string;
    folderId: string;
    folderPath: string;
    kind: MediaPoolItemKind;
    online: boolean;
    durationSeconds: number;
    frameRate?: number;
    properties: Record<string, unknown>;
}

export interface SemanticSegment {
    start: number;
    end: number;
    text: string;
    reasons: string[];
}

export interface HighlightWeights {
    text: number;
    audio: number;
    quality: number;
    penalties: number;
}

export interface HighlightConfig {
    maximumCandidates: number;
    minimumScore: number;
    duplicateSimilarity: number;
    weights: HighlightWeights;
}

export type HighlightReviewStatus = 'pending' | 'approved' | 'rejected';

export interface HighlightCandidate {
    id: string;
    assetId: string;
    sourcePath: string;
    start: number;
    end: number;
    transcript: string;
    totalScore: number;
    textScore: number;
    audioScore: number;
    qualityScore: number;
    confidence: number;
    reasons: string[];
    penalties: string[];
    reviewStatus: HighlightReviewStatus;
}

export type AspectRatio = '16:9' | '9:16' | '1:1';

export type NarrativeRole =
    | 'problem' | 'proposal' | 'evidence' | 'commitment' | 'benefit' | 'invitation'
    | 'call_to_action' | 'context' | 'position' | 'impact' | 'hook' | 'closing';

export type VisualSignal = 'location' | 'audience' | 'arrival' | 'movement' | 'reactions';

export interface ArchetypeSlot {
    id: string;
    role: NarrativeRole;
    required: boolean;
    minDurationSeconds: number;
    idealDurationSeconds: number;
    maxDurationSeconds: number;
    weight: number;
    requiredSignals: NarrativeRole[];
    visualSignal: VisualSignal | null;
    maxCuts: number;
}

export interface ArchetypeDefinition {
    schemaVersion: number;
    id: string;
    name: string;
    description: string;
    builtIn: boolean;
    targetDurationSeconds: number;
    durationTolerance: number;
    defaultFormat: AspectRatio;
    supportedFormats: AspectRatio[];
    weights: {
        existingScore: number;
        narrativeCompatibility: number;
        durationFit: number;
        sourceDiversity: number;
        repetitionPenalty: number;
        approvalPriority: number;
    };
    maxTotalCuts: number;
    slots: ArchetypeSlot[];
    transitions: Array<{ from: NarrativeRole; to: NarrativeRole; weight: number }>;
}

export interface ArchetypeSelection {
    archetypeId: string;
    targetDurationSeconds: number;
    format: AspectRatio;
}

export interface SequenceItem {
    id: string;
    slotId: string;
    candidateId: string;
    assetId: string;
    sourcePath: string;
    start: number;
    end: number;
    role: NarrativeRole;
    score: number;
    reasons: string[];
    order: number;
    manualState: 'automatic' | 'modified';
    locked: boolean;
}

export interface SequencePlan {
    schemaVersion: number;
    id: string;
    plannerVersion: string;
    archetypeId: string;
    targetDurationSeconds: number;
    format: AspectRatio;
    language: string;
    revision: number;
    complete: boolean;
    totalDurationSeconds: number;
    warnings: Array<{ code: string; slotId: string | null }>;
    items: SequenceItem[];
}

export type TimelineWriteMode = 'NEW' | 'DUPLICATE';

export interface ResolvedTimelineClip {
    order: number;
    sequenceItemId: string;
    mediaPoolItemId: string;
    sourceName: string;
    startFrame: number;
    endFrame: number;
    recordFrame: number;
    durationFrames: number;
}

export interface TimelinePreflight {
    token: string;
    timelineName: string;
    mode: TimelineWriteMode;
    sourceTimelineId: string | null;
    timelineFrameRate: number;
    sequenceRevision: number;
    sequenceComplete: boolean;
    totalFrames: number;
    clips: ResolvedTimelineClip[];
    warnings: string[];
}

export interface TimelineWriteReceipt {
    preflightToken: string;
    timelineId: string;
    timelineName: string;
    status: 'COMPLETED' | 'INCOMPLETE';
    appendedItems: number;
    expectedItems: number;
    markerCount: number;
    clips: TimelineWrittenClip[];
    publishedAt?: string;
    detail?: string;
}

export interface TimelineWrittenClip {
    sequenceItemId: string;
    mediaPoolItemId: string;
    timelineItemId: string;
    startFrame: number;
    endFrame: number;
    recordFrame: number;
    markerFrame: number;
}

export interface TimelineWriteRecord {
    preflightToken: string;
    timelineId: string;
    timelineName: string;
    mode: TimelineWriteMode;
    sequenceRevision: number;
    appendedItems: number;
    markerCount: number;
    createdAt: string;
}

export interface AssetAnalysis {
    asset: AnalysisAssetSnapshot;
    stage: AnalysisStage;
    progress: number;
    errorCode?: string;
    errorDetail?: string;
    results: {
        transcript?: { language?: string; spans: Array<{ text: string; start: number; end: number }> };
        shots?: Array<{ time: number; score: number }>;
        audio?: { windows: unknown[]; silences: Array<{ start: number; end: number }> };
        segments?: SemanticSegment[];
        highlights?: HighlightCandidate[];
    };
}

export interface AnalysisJob {
    id: string;
    folderId: string;
    folderName: string;
    timelineId: string;
    timelineName: string;
    timelineFrameRate?: number;
    sourceSelection?: {
        folderId: string;
        folderName: string;
        includeSubfolders: boolean;
        assetIds: string[];
    };
    health?: 'HEALTHY' | 'REPAIRING' | 'REPAIR_REQUIRED' | 'FAILED';
    includeSubfolders: boolean;
    config: AnalysisConfig;
    highlightConfig: HighlightConfig;
    archetypeSelection?: ArchetypeSelection;
    sequencePlan?: SequencePlan;
    timelineWrites: TimelineWriteRecord[];
    stage: AnalysisStage;
    progress: number;
    attempts: number;
    cancelRequested: boolean;
    isSaved: boolean;
    savedAt: string | null;
    assets: AssetAnalysis[];
    createdAt: string;
    updatedAt: string;
    completedAt?: string;
}

export interface AnalysisJobSummary {
    id: string;
    folderName: string;
    timelineName: string;
    health?: 'HEALTHY' | 'REPAIRING' | 'REPAIR_REQUIRED' | 'FAILED';
    stage: AnalysisStage;
    progress: number;
    assetCount: number;
    readyAssetCount: number;
    failedAssetCount: number;
    createdAt: string;
    updatedAt: string;
    isSaved: boolean;
    savedAt: string | null;
}

export interface AnalysisJobEvent {
    jobId: string;
    assetId?: string;
    stage: AnalysisStage;
    progress: number;
    kind: 'transition' | 'progress' | 'warning' | 'failure' | 'completed' | 'cancelled';
    code: string;
    technicalDetail?: string;
}

// Subtitle Interfaces
export interface Word {
    word: string;
    start: number;
    end: number;
    line_number: number;
    probability?: number;
}
export interface Subtitle {
    id: number;
    start: number;
    end: number;
    text: string;
    words: Array<Word>;
    speaker_id?: string;
}

/**
 * Which pipeline stage last touched a segment. Mirrors the Rust `SegmentStage`.
 * The same segment index can be emitted twice per run, so this distinguishes
 * new text from refined word timings.
 */
export type SegmentStage = 'transcribe' | 'translate' | 'align';

/**
 * A segment in the live preview, before formatting has run. Unlike `Subtitle`
 * these are not display-ready: they carry no id, may be far longer than the
 * user's configured line length, and may still be untranslated.
 */
export type DraftSubtitle = Omit<Subtitle, 'id'> & {
    id?: number;
    stage?: SegmentStage;
};

export interface Sample {
    start: number;
    end: number;
}
export interface Speaker {
    name: string;
    style: "Fill" | "Outline" | "None";
    color: string; // hex
    sample: Sample;
    track?: string;
}

// Model Interface
export interface Model {
    value: string
    label: string
    description: string
    size: string
    /** Peak memory at load. A hard constraint: below this, the model won't run. */
    ramMb: number
    image: string
    details: string
    badge: string
    engine: string
    languageSupport:
    | { kind: "multilingual" }
    | { kind: "single_language"; language: string }
    | { kind: "restricted"; languages: string[] }
    accuracy: number // 1-5 in steps of 0.5, 5 = best in class
    speed: number // 1-5 in steps of 0.5, 5 = fastest
    /**
     * Languages this model is a proven strong choice for, which promote it
     * within its accuracy tier. Resolved from the manifest — absent there means
     * "every language it supports"; empty here means "fallback only".
     */
    bestFor: string[]
    isDownloaded: boolean
    repositoryUrl?: string
    license?: {
        spdx: string
        url: string
        attribution: string
        commercialUse: boolean
    }
}

// Settings Interface
export interface Settings {
    // Mode
    // UI settings
    uiLanguage: SupportedUiLanguage;
    onboardingCompleted: boolean;
    tourCompleted: boolean;
    lastSeenVersion: string;
    showEnglishOnlyModels: boolean;
    lastWorkspace: "subtitles" | "media-pool";
    selectedAnalysisJobId: string;

    // Survey notification settings
    timesDismissedSurvey: number;
    lastSurveyDate: string;

    // Milestone tracking
    transcriptionsCompleted: number;
    subSlateMilestoneShown: boolean;

    // Processing settings
    model: number; // index of model in models array
    language: string,
    translate: boolean,
    targetLanguage: string,
    enableDiarize: boolean,
    maxSpeakers: number | null,
    enableDTW: boolean,
    enableForcedAlignment: boolean,
    enableGpu: boolean,

    // Text settings
    textDensity: "less" | "standard" | "more" | "single" | "custom",
    maxLinesPerSubtitle: number,
    splitOnPunctuation: boolean,
    textCase: "none" | "uppercase" | "lowercase" | "titlecase";
    removePunctuation: boolean,
    enableCensor: boolean,
    censoredWords: Array<string>,
    activeCensorLists: Array<string>,  // IDs of CensorWordLists toggled on
    exportRange?: "entire" | "inout",
    customPrompt: string,
    customMaxCharsPerLine: number,

    // Resolve integration
    selectedInputTracks: string[];
    selectedOutputTrack: string;
    selectedTemplate: Template;
    selectedMediaPoolFolderId: string;
    selectedMediaPoolFolderName: string;
    selectedTargetTimelineId: string;
    selectedTargetTimelineName: string;
    includeMediaPoolSubfolders: boolean;

    // AutoSubs Caption settings
    presetId: string;
    captionMode: "regular" | "animated";

    // Animation settings
    animationType: string;
    highlightType: string;
    highlightColor: string;
}

// Caption preset for the custom AutoSubs animated caption macro.
// `macroSettings` is an opaque table round-tripped through the Fusion macro's
// built-in GetInputValues / SetInputValues helpers.
export interface CaptionPreset {
    id: string;            // "builtin:<slug>" for shipped presets, uuid for user presets
    name: string;
    description?: string;
    builtIn: boolean;
    version: number;       // schema version (starts at 1)
    createdAt: string;
    updatedAt: string;
    macroSettings: Record<string, unknown>;
    /**
     * Filename of this preset's preview thumbnail, relative to the app data
     * `caption-previews/` directory. Absent until a preview has been captured,
     * in which case the picker shows a placeholder.
     */
    previewImage?: string;
}

// A named list of censored words that can be toggled on/off as a group.
// Built-in lists are shipped with the app; user lists are persisted to settings.
export interface CensorWordList {
    id: string;            // "builtin:<slug>" for shipped lists, uuid for user-created
    name: string;
    description?: string;
    builtIn: boolean;
    words: string[];
}

export interface TranscriptionOptions {
    audioPath: string,
    offset: number,
    model: string,
    lang: string,
    translate: boolean,
    targetLanguage: string,
    enableDtw: boolean,
    enableForcedAlignment: boolean,
    enableGpu: boolean,
    enableDiarize: boolean,
    maxSpeakers: number | null,
    density: "less" | "standard" | "more" | "single" | "custom",
    maxLines: number,
    customMaxCharsPerLine?: number | undefined,
    // Content formatting applied in the Rust backend.
    textCase: "none" | "uppercase" | "lowercase" | "titlecase",
    removePunctuation: boolean,
    censoredWords: string[],
    customPrompt?: string,
    // Pre-resolved model paths from ensure_models.
    asrModelPath?: string,
    vadModelPath?: string,
    diarizeSegmentPath?: string,
    diarizeEmbeddingPath?: string,
    alignerModelDir?: string,
}

export interface EnsureModelsRequest {
    model: string,
    enable_vad: boolean,
    enable_diarize: boolean,
    enable_forced_alignment: boolean,
}

export interface EnsureModelsResponse {
    asr_model_path: string,
    vad_model_path?: string,
    diarize_segment_path?: string,
    diarize_embedding_path?: string,
    aligner_dir?: string,
}

// Formatting options for reformatting subtitles without re-transcribing
export interface FormattingOptions {
    maxLines?: number,
    textDensity?: "less" | "standard" | "more" | "single" | "custom",
    customMaxCharsPerLine?: number,
    language?: string,
    // Content formatting (applied by Rust backend after structural line wrapping).
    textCase?: "none" | "uppercase" | "lowercase" | "titlecase",
    removePunctuation?: boolean,
    censoredWords?: string[],
}

// Segment format expected by the backend reformat command
export interface BackendSegment {
    start: number,
    end: number,
    text: string,
    speaker_id?: string,
    words?: Array<{
        word: string,
        start: number,
        end: number,
        probability?: number,
    }>,
}
