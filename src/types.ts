export type SessionPhase = "idle" | "loading" | "listening" | "finalizing";

export type PasteMethod = "shift_insert" | "ctrl_v" | "ctrl_shift_v" | "none";

export type OverlayStyle = "none" | "handy_pill" | "hex_hud";

export type RecordingRetention =
  | "never"
  | "preserve_limit"
  | "days3"
  | "weeks2"
  | "months3";

export type ShortcutMode = "auto" | "hold" | "toggle";

export type ClipboardHandling = "dont_modify" | "copy_to_clipboard";

export type AutoSubmitKey = "enter" | "ctrl_enter" | "super_enter";

export type OverlayPosition = "bottom" | "top";

export type KeyboardImplementation = "tauri" | "handy_keys";

export type ModelUnloadTimeout =
  | "never"
  | "immediately"
  | "min1"
  | "min2"
  | "min5"
  | "min10"
  | "min15"
  | "hour1";

export type SoundTheme =
  | "builtin"
  | "handy_marimba"
  | "handy_pop"
  | "hex_signature"
  | "hex_classic"
  | "hex_click"
  | "hex_soft"
  | "hex_wood"
  | "hex_analog"
  | "hex_thock"
  | "hex_rise_and_fall";

export type UpdateChannel = "stable" | "canary";

export interface VocabularyEntry {
  term: string;
  soundsLike: string[];
}

export interface AppSettings {
  activePackId: string | null;
  language: string;
  autoLanguage: boolean;
  minLidConfidence: number;
  historyEnabled: boolean;
  historyLimit: number;
  recordingRetentionPeriod: RecordingRetention;
  pasteMethod: PasteMethod;
  clipboardHandling: ClipboardHandling;
  autoSubmit: boolean;
  autoSubmitKey: AutoSubmitKey;
  appendTrailingSpace: boolean;
  soundEffects: boolean;
  soundTheme: SoundTheme;
  audioFeedbackVolume: number;
  selectedOutputDevice: string | null;
  muteWhileRecording: boolean;
  updateChannel: UpdateChannel;
  autoUpdateCheck: boolean;
  keepRecordings: boolean;
  shortcutMode: ShortcutMode;
  holdThresholdMs: number;
  cancelShortcut: string;
  keyboardImplementation: KeyboardImplementation;
  lowCpu: boolean;
  computeDevice: string;
  vocabulary: VocabularyEntry[];
  showOverlayText: boolean;
  overlayPosition: OverlayPosition;
  mixedLanguages: boolean;
  secondaryPackId: string | null;
  secondaryLanguage: string | null;
  overlayStyle: OverlayStyle;
  overlayX: number | null;
  overlayY: number | null;
  idleUnloadSecs: number;
  modelUnloadTimeout: ModelUnloadTimeout;
  threads: number;
  shortcut: string;
  autostart: boolean;
  closeToTray: boolean;
  startHidden: boolean;
  showTrayIcon: boolean;
  inputDevice: string | null;
  appLanguage: string;
  fillerWordRemovalEnabled: boolean;
  customFillerWords: string[] | null;
}

export interface OverlayConfig {
  style: OverlayStyle;
  language: string;
  showOverlayText: boolean;
  secondaryLanguage?: string | null;
  hexTop?: boolean;
}

export interface StatusSnapshot {
  phase: SessionPhase;
  workerAlive: boolean;
  workerPid: number | null;
  installedLanguages: string[];
  requiredInstalled: boolean;
  lidInstalled: boolean;
  activePackId: string | null;
  activeLanguage: string;
  modelsDir: string;
  shortcutError: string | null;
  shortcutActive: boolean;
  actionError: string | null;
}

export interface CatalogItemView {
  id: string;
  kind: "required" | "optional" | "pack";
  displayName: string;
  filename: string;
  languages: string[];
  bytes: number;
  installed: boolean;
}

export interface PasteToolReport {
  sessionType: string;
  desktop: string;
  wlCopy: boolean;
  wtypeUsable: boolean;
  dotool: boolean;
  ydotool: boolean;
  portalReady: boolean;
  portalSavedToken: boolean;
  kdeAutoShortcut: boolean;
  recommendedFallback: string;
}

export interface PasteOutcome {
  inserted: boolean;
  copiedToClipboard: boolean;
  message: string;
}

export interface TimedWord {
  text: string;
  startMs: number;
  endMs: number;
  join: boolean;
}

export interface HistoryEntry {
  id: number;
  timestampMs: number;
  language: string;
  source: string;
  text: string;
  audioFile?: string | null;
  audioMs?: number | null;
  words?: TimedWord[] | null;
}

export interface DownloadProgress {
  id: string;
  downloaded: number;
  total: number;
  done: boolean;
  error: string | null;
}

export interface FileProgress {
  progress: number;
  text: string | null;
  words?: TimedWord[] | null;
  done: boolean;
  canceled: boolean;
  error: string | null;
}

export interface UpdateInfo {
  version: string;
  tag: string;
  name: string;
  notes: string;
  url: string;
  publishedAt: string;
  prerelease: boolean;
  assetName: string | null;
  assetUrl: string | null;
  assetSize: number;
}

export interface UpdateProgress {
  downloaded: number;
  total: number;
  done: boolean;
  error: string | null;
  path: string | null;
}

export interface UpdateState {
  checking: boolean;
  info: UpdateInfo | null;
  downloading: boolean;
  progress: { downloaded: number; total: number } | null;
  ready: boolean;
  path: string | null;
  error: string | null;
  lastCheckedMs: number | null;
  channel: string;
}

export interface HistoryPlaybackEvent {
  id: number;
  playing: boolean;
  paused?: boolean;
  positionMs?: number;
  durationMs?: number;
}
