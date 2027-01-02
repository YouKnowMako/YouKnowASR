import { useCallback, useEffect, useMemo, useRef, useState } from "react";
import { getVersion } from "@tauri-apps/api/app";
import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import { open } from "@tauri-apps/plugin-dialog";
import { openUrl } from "@tauri-apps/plugin-opener";
import {
  BookOpen,
  Check,
  ChevronDown,
  ChevronUp,
  Copy,
  Cpu,
  Download,
  ExternalLink,
  FileAudio,
  FolderOpen,
  History,
  Info,
  Languages,
  Mic,
  Loader2,
  Package,
  Pause,
  Play,
  RefreshCw,
  Search,
  Settings,
  ShieldCheck,
  Trash2,
  Upload,
  X,
} from "lucide-react";
import YouKnowASRMark from "./components/icons/YouKnowASRMark";
import ShortcutRecorder from "./components/ShortcutRecorder";
import OverlayPicker from "./components/OverlayPicker";
import Select, { type SelectOption } from "./components/Select";
import Tooltip from "./components/Tooltip";
import TimedText from "./components/TimedText";
import HistoryScrubber from "./components/HistoryScrubber";
import { Segmented, Toggle } from "./components/Controls";
import type {
  AppSettings,
  CatalogItemView,
  DownloadProgress,
  FileProgress,
  HistoryEntry,
  HistoryPlaybackEvent,
  HistoryRetention,
  PasteMethod,
  PasteOutcome,
  PasteToolReport,
  ShortcutMode,
  SoundTheme,
  StatusSnapshot,
  UpdateChannel,
  UpdateState,
  VocabularyEntry,
} from "./types";

type Tab =
  | "dictate"
  | "models"
  | "file"
  | "history"
  | "vocabulary"
  | "settings"
  | "about";

const LANGUAGE_NAMES: Record<string, string> = {
  en: "English",
  ml: "Malayalam",
  ta: "Tamil",
  te: "Telugu",
  kn: "Kannada",
  hi: "Hindi",
  bn: "Bengali",
  ur: "Urdu",
  mr: "Marathi",
  gu: "Gujarati",
  pa: "Punjabi",
  es: "Spanish",
  fr: "French",
  de: "German",
  it: "Italian",
  pt: "Portuguese",
  nl: "Dutch",
  sv: "Swedish",
  no: "Norwegian",
  da: "Danish",
  fi: "Finnish",
  pl: "Polish",
  cs: "Czech",
  sk: "Slovak",
  hu: "Hungarian",
  ro: "Romanian",
  bg: "Bulgarian",
  el: "Greek",
  tr: "Turkish",
  ru: "Russian",
  uk: "Ukrainian",
  be: "Belarusian",
  sr: "Serbian",
  hr: "Croatian",
  bs: "Bosnian",
  sl: "Slovenian",
  mk: "Macedonian",
  sq: "Albanian",
  lt: "Lithuanian",
  lv: "Latvian",
  et: "Estonian",
  ar: "Arabic",
  fa: "Persian",
  he: "Hebrew",
  am: "Amharic",
  sw: "Swahili",
  ha: "Hausa",
  yo: "Yoruba",
  ig: "Igbo",
  zu: "Zulu",
  af: "Afrikaans",
  zh: "Chinese",
  ja: "Japanese",
  ko: "Korean",
  vi: "Vietnamese",
  th: "Thai",
  id: "Indonesian",
  ms: "Malay",
  tl: "Filipino",
  my: "Burmese",
  km: "Khmer",
  lo: "Lao",
  ne: "Nepali",
  si: "Sinhala",
  kk: "Kazakh",
  uz: "Uzbek",
  az: "Azerbaijani",
  ka: "Georgian",
  hy: "Armenian",
  mn: "Mongolian",
};

function languageName(code: string): string {
  const key = code.toLowerCase();
  return LANGUAGE_NAMES[key] ?? code.toUpperCase();
}

function formatLanguages(codes: string[]): string {
  return codes.map(languageName).join(" · ");
}

function otherLanguageForPack(
  pack: CatalogItemView | undefined,
  primary: string,
): string | null {
  if (!pack) return null;
  const key = primary.toLowerCase();
  return pack.languages.find((l) => l.toLowerCase() !== key) ?? null;
}

function formatBytes(bytes: number): string {
  if (bytes >= 1024 * 1024) {
    return `${(bytes / (1024 * 1024)).toFixed(1)} MiB`;
  }
  return `${Math.max(1, Math.round(bytes / 1024))} KiB`;
}

function formatTimestamp(ms: number): string {
  const date = new Date(ms);
  if (Number.isNaN(date.getTime())) return "";
  const now = new Date();
  const time = date.toLocaleTimeString([], {
    hour: "2-digit",
    minute: "2-digit",
  });
  const sameDay =
    date.getFullYear() === now.getFullYear() &&
    date.getMonth() === now.getMonth() &&
    date.getDate() === now.getDate();
  if (sameDay) return `Today, ${time}`;
  const yesterday = new Date(now);
  yesterday.setDate(now.getDate() - 1);
  const isYesterday =
    date.getFullYear() === yesterday.getFullYear() &&
    date.getMonth() === yesterday.getMonth() &&
    date.getDate() === yesterday.getDate();
  if (isYesterday) return `Yesterday, ${time}`;
  const day = date.toLocaleDateString([], {
    month: "short",
    day: "numeric",
    year: date.getFullYear() === now.getFullYear() ? undefined : "numeric",
  });
  return `${day}, ${time}`;
}

function isHoldShortcut(accel: string): boolean {
  const parts = accel.split("+").map((p) => p.trim().toLowerCase());
  return parts.includes("space") && parts.length > 1;
}

export default function App() {
  const [tab, setTab] = useState<Tab>("dictate");
  const [status, setStatus] = useState<StatusSnapshot | null>(null);
  const [settings, setSettings] = useState<AppSettings | null>(null);
  const settingsRef = useRef<AppSettings | null>(null);
  const saveQueueRef = useRef<Promise<void>>(Promise.resolve());
  const [catalog, setCatalog] = useState<CatalogItemView[]>([]);
  const [devices, setDevices] = useState<string[]>([]);
  const [computeDevices, setComputeDevices] = useState<string[]>([]);
  const [pasteTools, setPasteTools] = useState<PasteToolReport | null>(null);
  const [history, setHistory] = useState<HistoryEntry[]>([]);

  const [partial, setPartial] = useState<{
    committed: string;
    tentative: string;
  }>({ committed: "", tentative: "" });
  const latestPartialRef = useRef({ committed: "", tentative: "" });
  const partialRafRef = useRef<number | null>(null);
  const [finalText, setFinalText] = useState("");
  const [lastOutcome, setLastOutcome] = useState<PasteOutcome | null>(null);
  const [notice, setNotice] = useState<string | null>(null);
  const [copiedKey, setCopiedKey] = useState<string | null>(null);
  const [expandedHistory, setExpandedHistory] = useState<number | null>(null);

  const [modelSearch, setModelSearch] = useState("");
  const [downloads, setDownloads] = useState<Record<string, DownloadProgress>>(
    {},
  );
  const [downloadStarting, setDownloadStarting] = useState<
    Record<string, boolean>
  >({});

  const [filePath, setFilePath] = useState<string | null>(null);
  const [fileProgress, setFileProgress] = useState<FileProgress | null>(null);
  const [appVersion, setAppVersion] = useState("0.4.0");
  const [vocabTerm, setVocabTerm] = useState("");
  const [vocabSounds, setVocabSounds] = useState("");
  const [playingId, setPlayingId] = useState<number | null>(null);
  const [playbackProgress, setPlaybackProgress] = useState<{
    id: number;
    positionMs: number;
    durationMs: number;
  } | null>(null);
  const [updateState, setUpdateState] = useState<UpdateState | null>(null);
  const [installingUpdate, setInstallingUpdate] = useState(false);
  const [dismissedUpdate, setDismissedUpdate] = useState<string | null>(null);

  useEffect(() => {
    settingsRef.current = settings;
  }, [settings]);

  const refreshAll = useCallback(async () => {
    const [st, cfg, cat, devs, tools, hist, gpus, upd] = await Promise.all([
      invoke<StatusSnapshot>("get_status"),
      invoke<AppSettings>("get_settings"),
      invoke<CatalogItemView[]>("list_catalog"),
      invoke<string[]>("list_devices"),
      invoke<PasteToolReport>("probe_paste_tools"),
      invoke<HistoryEntry[]>("list_history"),
      invoke<string[]>("list_compute_devices").catch(() => []),
      invoke<UpdateState>("get_update_state").catch(() => null),
    ]);
    setStatus(st);
    setSettings(cfg);
    settingsRef.current = cfg;
    setCatalog(cat);
    setDevices(devs);
    setPasteTools(tools);
    setHistory(hist);
    setComputeDevices(gpus);
    if (upd) setUpdateState(upd);
  }, []);

  useEffect(() => {
    if (status?.actionError) {
      setNotice(status.actionError);
    }
  }, [status?.actionError]);

  useEffect(() => {
    void refreshAll();
    void getVersion()
      .then((v) => setAppVersion(v))
      .catch(() => {});
    const unlisteners: Array<() => void> = [];

    const setup = async () => {
      unlisteners.push(
        await listen<StatusSnapshot>("youknowasr://status", (e) => {
          setStatus(e.payload);
        }),
      );
      unlisteners.push(
        await listen<{ committed: string; tentative: string }>(
          "youknowasr://partial",
          (e) => {
            latestPartialRef.current = e.payload;
            if (partialRafRef.current === null) {
              partialRafRef.current = window.requestAnimationFrame(() => {
                partialRafRef.current = null;
                setPartial(latestPartialRef.current);
              });
            }
          },
        ),
      );
      unlisteners.push(
        await listen<{
          text: string;
          language: string;
          outcome: PasteOutcome;
        }>("youknowasr://final", (e) => {
          setFinalText(e.payload.text);
          setLastOutcome(e.payload.outcome);
          latestPartialRef.current = { committed: "", tentative: "" };
          if (partialRafRef.current !== null) {
            window.cancelAnimationFrame(partialRafRef.current);
            partialRafRef.current = null;
          }
          setPartial({ committed: "", tentative: "" });
          void invoke<HistoryEntry[]>("list_history").then(setHistory);
        }),
      );
      unlisteners.push(
        await listen<string>("youknowasr://notice", (e) => {
          setNotice(e.payload);
        }),
      );
      unlisteners.push(
        await listen<DownloadProgress>("youknowasr://download-progress", (e) => {
          const p = e.payload;
          setDownloadStarting((prev) => {
            if (!(p.id in prev)) return prev;
            const next = { ...prev };
            delete next[p.id];
            return next;
          });
          setDownloads((prev) => {
            if (p.done) {
              const next = { ...prev };
              delete next[p.id];
              return next;
            }
            return { ...prev, [p.id]: p };
          });
          if (p.done) {
            if (p.error) {
              setNotice(`Download failed (${p.id}): ${p.error}`);
            } else {
              setNotice(`Installed ${p.id} (SHA-256 verified).`);
            }
            void invoke<CatalogItemView[]>("list_catalog").then(setCatalog);
            void invoke<StatusSnapshot>("get_status").then(setStatus);
          }
        }),
      );
      unlisteners.push(
        await listen<UpdateState>("youknowasr://update-state", (e) => {
          setUpdateState(e.payload);
        }),
      );
      unlisteners.push(
        await listen<HistoryPlaybackEvent>(
          "youknowasr://history-playback",
          (e) => {
            const { id, playing, positionMs, durationMs } = e.payload;
            if (playing) {
              setPlayingId(id);
              setPlaybackProgress({
                id,
                positionMs: positionMs ?? 0,
                durationMs: durationMs ?? 0,
              });
            } else {
              setPlayingId((prev) => (prev === id ? null : prev));
              setPlaybackProgress((prev) =>
                prev && prev.id === id ? null : prev,
              );
            }
          },
        ),
      );
      unlisteners.push(
        await listen<FileProgress>("youknowasr://file-progress", (e) => {
          setFileProgress(e.payload);
          if (e.payload.done && e.payload.text) {
            void invoke<HistoryEntry[]>("list_history").then(setHistory);
          }
          if (e.payload.error) {
            setNotice(`File transcription error: ${e.payload.error}`);
          }
        }),
      );
    };
    void setup();
    return () => {
      for (const fn of unlisteners) fn();
    };
  }, [refreshAll]);

  const saveSettings = useCallback(
    (patch: Partial<AppSettings>): Promise<void> => {
      const current = settingsRef.current;
      if (!current) return Promise.resolve();
      const candidate: AppSettings = { ...current, ...patch };
      settingsRef.current = candidate;
      setSettings(candidate);
      const run = async () => {
        try {
          const saved = await invoke<AppSettings>("update_settings", {
            next: candidate,
          });
          if (settingsRef.current === candidate) {
            settingsRef.current = saved;
            setSettings(saved);
          }
          if ("historyEnabled" in patch || "historyRetention" in patch) {
            const hist = await invoke<HistoryEntry[]>("list_history");
            setHistory(hist);
          }
          setNotice(null);
        } catch (err) {
          setNotice(String(err));
          try {
            const fresh = await invoke<AppSettings>("get_settings");
            if (settingsRef.current === candidate) {
              settingsRef.current = fresh;
              setSettings(fresh);
            }
          } catch {
            // ignore refresh failures
          }
        }
      };
      const task = saveQueueRef.current.then(run);
      saveQueueRef.current = task.catch(() => {});
      return task;
    },
    [],
  );

  const handleCopyWithKey = async (text: string, key: string) => {
    try {
      await invoke("copy_text", { text });
      setCopiedKey(key);
      setTimeout(() => setCopiedKey((prev) => (prev === key ? null : prev)), 1500);
    } catch (err) {
      setNotice(String(err));
    }
  };

  const handleDeleteHistory = async (id: number) => {
    try {
      if (playingId === id) {
        await invoke("stop_history_audio").catch(() => {});
        setPlayingId(null);
        setPlaybackProgress(null);
      }
      await invoke("delete_history_entry", { id });
      setHistory((prev) => prev.filter((entry) => entry.id !== id));
      if (expandedHistory === id) setExpandedHistory(null);
    } catch (err) {
      setNotice(String(err));
    }
  };

  const handleStart = async () => {
    setNotice(null);
    setLastOutcome(null);
    try {
      await invoke("start_dictation");
    } catch (err) {
      setNotice(String(err));
    }
  };

  const handleCancel = async () => {
    try {
      await invoke("cancel_dictation");
      setPartial({ committed: "", tentative: "" });
    } catch (err) {
      setNotice(String(err));
    }
  };

  const handleDownload = async (id: string) => {
    setNotice(null);
    setDownloadStarting((prev) => ({ ...prev, [id]: true }));
    try {
      await invoke("download_asset", { id });
    } catch (err) {
      setNotice(String(err));
      setDownloadStarting((prev) => {
        const next = { ...prev };
        delete next[id];
        return next;
      });
    }
  };

  const handleDelete = async (id: string) => {
    try {
      await invoke("delete_asset", { id });
      setCatalog(await invoke<CatalogItemView[]>("list_catalog"));
      setStatus(await invoke<StatusSnapshot>("get_status"));
    } catch (err) {
      setNotice(String(err));
    }
  };

  const handleImport = async (id: string) => {
    const selected = await open({
      multiple: false,
      title: `Select local archive/model for ${id}`,
    });
    if (typeof selected !== "string") return;
    try {
      await invoke("import_local_file", { id, sourcePath: selected });
      setCatalog(await invoke<CatalogItemView[]>("list_catalog"));
      setStatus(await invoke<StatusSnapshot>("get_status"));
      setNotice(`Imported and verified ${id}.`);
    } catch (err) {
      setNotice(String(err));
    }
  };

  const handlePickAudio = async () => {
    const selected = await open({
      multiple: false,
      filters: [{ name: "WAV Audio", extensions: ["wav"] }],
    });
    if (typeof selected === "string") {
      setFilePath(selected);
      setFileProgress(null);
    }
  };

  const handleTranscribeFile = async () => {
    if (!filePath) return;
    setNotice(null);
    setFileProgress({
      progress: 0,
      text: null,
      done: false,
      canceled: false,
      error: null,
    });
    try {
      await invoke("transcribe_file", { path: filePath });
    } catch (err) {
      setNotice(String(err));
      setFileProgress(null);
    }
  };

  const saveVocabulary = async (vocabulary: VocabularyEntry[]) => {
    await saveSettings({ vocabulary });
  };

  const addVocabularyEntry = async () => {
    if (!settings) return;
    const term = vocabTerm.trim();
    if (!term) return;
    const soundsLike = vocabSounds
      .split(",")
      .map((part) => part.trim())
      .filter(Boolean);
    const existing = settings.vocabulary ?? [];
    const without = existing.filter(
      (entry) => entry.term.toLowerCase() !== term.toLowerCase(),
    );
    await saveVocabulary([...without, { term, soundsLike }]);
    setVocabTerm("");
    setVocabSounds("");
  };

  const removeVocabularyEntry = async (term: string) => {
    if (!settings) return;
    await saveVocabulary(
      (settings.vocabulary ?? []).filter((entry) => entry.term !== term),
    );
  };

  const toggleHistoryAudio = async (entry: HistoryEntry) => {
    try {
      if (playingId === entry.id) {
        await invoke("stop_history_audio");
        setPlayingId(null);
        setPlaybackProgress(null);
      } else {
        setPlaybackProgress({
          id: entry.id,
          positionMs: 0,
          durationMs: entry.audioMs ?? 0,
        });
        await invoke("play_history_audio", { id: entry.id, startMs: 0 });
      }
    } catch (err) {
      setPlaybackProgress(null);
      setNotice(String(err));
    }
  };

  const playHistoryFrom = async (entry: HistoryEntry, positionMs: number) => {
    const position = Math.max(0, Math.round(positionMs));
    setPlayingId(entry.id);
    setPlaybackProgress({
      id: entry.id,
      positionMs: position,
      durationMs: entry.audioMs ?? 0,
    });
    try {
      await invoke("play_history_audio", {
        id: entry.id,
        startMs: position,
      });
    } catch (err) {
      setPlayingId((prev) => (prev === entry.id ? null : prev));
      setPlaybackProgress((prev) =>
        prev && prev.id === entry.id ? null : prev,
      );
      setNotice(String(err));
    }
  };

  const seekHistoryTo = async (entry: HistoryEntry, positionMs: number) => {
    if (playingId !== entry.id) {
      await playHistoryFrom(entry, positionMs);
      return;
    }
    const position = Math.max(0, Math.round(positionMs));
    setPlaybackProgress({
      id: entry.id,
      positionMs: position,
      durationMs: entry.audioMs ?? 0,
    });
    try {
      await invoke("seek_history_audio", {
        id: entry.id,
        positionMs: position,
      });
    } catch (err) {
      setNotice(String(err));
    }
  };

  const checkUpdate = useCallback(async (channel: UpdateChannel) => {
    try {
      await invoke("check_for_update", { channel });
    } catch (err) {
      setNotice(String(err));
    }
  }, []);

  const handleInstallUpdate = async () => {
    setInstallingUpdate(true);
    try {
      await invoke("install_update");
    } catch (err) {
      setInstallingUpdate(false);
      setNotice(String(err));
    }
  };

  const installedPacks = useMemo(
    () => catalog.filter((c) => c.kind === "pack" && c.installed),
    [catalog],
  );

  const pasteMethodOptions = useMemo<SelectOption[]>(() => {
    const options: SelectOption[] = [];
    options.push({
      value: "ctrl_v",
      label: "Ctrl+V",
      description: "Paste the finished transcript",
    });
    options.push({
      value: "shift_insert",
      label: "Shift+Insert",
      description: "Paste with the Shift+Insert shortcut",
    });
    options.push({
      value: "ctrl_shift_v",
      label: "Ctrl+Shift+V",
      description: "Paste using the terminal-style shortcut",
    });
    options.push({
      value: "copy_only",
      label: "Copy only",
      description: "Copy the transcript without pasting",
    });
    return options;
  }, []);

  const soundThemeOptions: SelectOption[] = [
    {
      value: "builtin",
      label: "YouKnowASR chimes",
      description: "Original soft synthesized start, stop, and cancel tones",
    },
    {
      value: "handy_marimba",
      label: "Handy — Marimba",
      description: "Warm marimba start and stop cues from Handy",
    },
    {
      value: "handy_pop",
      label: "Handy — Pop",
      description: "Crisp pop start and stop cues from Handy",
    },
    {
      value: "hex_signature",
      label: "Hex — Signature",
      description: "Hex’s kalimba signature motif",
    },
    {
      value: "hex_classic",
      label: "Hex — Classic",
      description: "The original Hex start, stop, and cancel tones",
    },
    {
      value: "hex_click",
      label: "Hex — Click",
      description: "Minimal click start, stop, and cancel cues from Hex",
    },
    {
      value: "hex_soft",
      label: "Hex — Soft",
      description: "Soft start with Hex’s rise-and-fall stop",
    },
    {
      value: "hex_wood",
      label: "Hex — Wood",
      description: "Warm wooden start, stop, and cancel cues",
    },
    {
      value: "hex_analog",
      label: "Hex — Analog",
      description: "Analog-style synth cues",
    },
    {
      value: "hex_thock",
      label: "Hex — Thock",
      description: "One mechanical key’s thock",
    },
    {
      value: "hex_rise_and_fall",
      label: "Hex — Rise & Fall",
      description: "Rising start and a stop an octave lower",
    },
  ];

  const retentionOptions: SelectOption[] = [
    {
      value: "day",
      label: "Last 24 hours",
      description: "Older transcripts and recordings are deleted",
    },
    {
      value: "week",
      label: "Last 7 days",
      description: "Keep one week of history",
    },
    {
      value: "month",
      label: "Last 30 days",
      description: "Keep one month of history",
    },
    {
      value: "forever",
      label: "Keep forever",
      description: "Never prune automatically",
    },
  ];

  const filteredCatalog = useMemo(() => {
    const q = modelSearch.trim().toLowerCase();
    if (!q) return catalog;
    return catalog.filter(
      (item) =>
        item.id.toLowerCase().includes(q) ||
        item.displayName.toLowerCase().includes(q) ||
        item.languages.some((l) => l.toLowerCase().includes(q)),
    );
  }, [catalog, modelSearch]);

  const activePack = installedPacks.find(
    (p) => p.id === settings?.activePackId,
  );
  const secondaryPack = installedPacks.find(
    (p) => p.id === settings?.secondaryPackId,
  );
  const activeOtherLanguage = otherLanguageForPack(
    activePack,
    settings?.language ?? "en",
  );
  const canAutoMixSamePack = Boolean(activeOtherLanguage);
  const resolvedSecondaryLanguage = (() => {
    const primary = (settings?.language ?? "").toLowerCase();
    if (
      settings?.secondaryLanguage &&
      settings.secondaryLanguage.toLowerCase() !== primary
    ) {
      return settings.secondaryLanguage;
    }
    if (secondaryPack) {
      const other = otherLanguageForPack(secondaryPack, settings?.language ?? "en");
      if (other) return other;
    }
    return settings?.secondaryLanguage ?? null;
  })();
  const enableAutoMix = () => {
    if (!settings) return;
    const primary = settings.language;
    const activeOther = otherLanguageForPack(activePack, primary);
    if (activePack && activeOther) {
      void saveSettings({
        mixedLanguages: true,
        secondaryPackId: activePack.id,
        secondaryLanguage: activeOther,
      });
      return;
    }
    const fallbackPack = installedPacks.find((p) => {
      if (p.id === settings.activePackId) return false;
      return Boolean(otherLanguageForPack(p, primary));
    });
    const fallbackLang = fallbackPack
      ? otherLanguageForPack(fallbackPack, primary)
      : null;
    if (fallbackPack && fallbackLang) {
      void saveSettings({
        mixedLanguages: true,
        secondaryPackId: fallbackPack.id,
        secondaryLanguage: fallbackLang,
      });
    } else {
      void saveSettings({
        mixedLanguages: false,
        secondaryPackId: null,
        secondaryLanguage: null,
      });
    }
  };
  const selectPrimaryPack = (packId: string) => {
    const pack = installedPacks.find((p) => p.id === packId);
    const primary = pack?.languages[0] ?? settings?.language ?? "en";
    const other = otherLanguageForPack(pack, primary);
    const patch: Partial<AppSettings> = {
      activePackId: packId || null,
      language: primary,
    };
    if (pack && other && pack.languages.length === 2) {
      patch.mixedLanguages = true;
      patch.secondaryPackId = pack.id;
      patch.secondaryLanguage = other;
    } else if (settings?.mixedLanguages && pack && other) {
      if (
        settings.secondaryPackId === pack.id ||
        settings.secondaryPackId === settings.activePackId ||
        (settings.secondaryLanguage ?? "").toLowerCase() === primary.toLowerCase()
      ) {
        patch.secondaryPackId = pack.id;
        patch.secondaryLanguage = other;
      }
    } else if (settings?.secondaryPackId === packId) {
      patch.mixedLanguages = false;
      patch.secondaryPackId = null;
      patch.secondaryLanguage = null;
    }
    void saveSettings(patch);
  };
  const selectPrimaryLanguage = (value: string) => {
    const patch: Partial<AppSettings> = { language: value };
    if (settings?.mixedLanguages) {
      const samePack = settings.secondaryPackId === settings.activePackId || !settings.secondaryPackId;
      const secondaryClash = (settings.secondaryLanguage ?? "").toLowerCase() === value.toLowerCase();
      if (samePack || secondaryClash) {
        const other = otherLanguageForPack(activePack, value);
        if (other) {
          patch.secondaryPackId = activePack?.id ?? settings.activePackId;
          patch.secondaryLanguage = other;
        }
      }
    }
    void saveSettings(patch);
  };
  const selectSecondaryPack = (value: string) => {
    const pack = installedPacks.find((p) => p.id === value);
    const primary = settings?.language ?? "en";
    const other = pack ? otherLanguageForPack(pack, primary) ?? pack.languages[0] ?? null : null;
    void saveSettings({ secondaryPackId: value || null, secondaryLanguage: other });
  };
  const hasMlEnPair = useMemo(() => {
    const hasMl = installedPacks.some(
      (p) => p.id === "ta-te-kn-ml" && p.languages.includes("ml"),
    );
    const hasEn = installedPacks.some(
      (p) => p.id === "en-ru-uk" && p.languages.includes("en"),
    );
    return hasMl && hasEn;
  }, [installedPacks]);
  const isMlEnMixed = Boolean(
    settings?.mixedLanguages &&
      ((settings.language === "ml" && settings.secondaryLanguage === "en") ||
        (settings.language === "en" && settings.secondaryLanguage === "ml")),
  );
  const toggleMlEnMix = () => {
    if (!settings) return;
    if (isMlEnMixed) {
      void saveSettings({ mixedLanguages: false });
      return;
    }
    const primaryIsMl = settings.activePackId === "ta-te-kn-ml";
    void saveSettings({
      mixedLanguages: true,
      activePackId: primaryIsMl ? "ta-te-kn-ml" : "en-ru-uk",
      language: primaryIsMl ? "ml" : "en",
      secondaryPackId: primaryIsMl ? "en-ru-uk" : "ta-te-kn-ml",
      secondaryLanguage: primaryIsMl ? "en" : "ml",
    });
  };
  const phase = status?.phase ?? "idle";
  const isBusy = phase !== "idle";
  const holdMode = (settings?.shortcutMode ?? "toggle") === "hold";
  const shortcutLabel = settings?.shortcut || "None";
  const shortcutParts = shortcutLabel
    .split("+")
    .map((part) => part.trim())
    .filter(Boolean);
  const updateInfo = updateState?.info ?? null;
  const updateProgress = updateState?.progress ?? null;
  const updatePct =
    updateProgress && updateProgress.total > 0
      ? Math.min(
          100,
          Math.round((updateProgress.downloaded / updateProgress.total) * 100),
        )
      : 0;
  const bannerVisible = Boolean(
    updateInfo && dismissedUpdate !== updateInfo.version,
  );
  const modelReady = Boolean(status?.vadInstalled && installedPacks.length > 0);

  const navItems: Array<{ id: Tab; label: string; icon: typeof Mic }> = [
    { id: "dictate", label: "Dictate", icon: Mic },
    { id: "models", label: "Models", icon: Package },
    { id: "file", label: "Transcribe File", icon: FileAudio },
    { id: "history", label: "History", icon: History },
    { id: "vocabulary", label: "Vocabulary", icon: BookOpen },
    { id: "settings", label: "Settings", icon: Settings },
    { id: "about", label: "About", icon: Info },
  ];

  return (
    <div className="flex h-screen w-screen overflow-hidden bg-[#0b0c0e] text-zinc-100">
      {/* Sidebar */}
      <aside className="flex w-56 shrink-0 flex-col border-r border-zinc-800/80 bg-[#0e0f12] p-3">
        <div className="mb-5 flex items-center gap-2.5 px-2 pt-1">
          <YouKnowASRMark width={28} height={28} />
          <div>
            <div className="text-sm font-semibold tracking-tight text-zinc-50">
              YouKnowASR
            </div>
            <div className="text-[11px] text-zinc-500">Offline dictation</div>
          </div>
        </div>

        <nav className="flex flex-1 flex-col gap-1">
          {navItems.map(({ id, label, icon: Icon }) => {
            const active = tab === id;
            return (
              <button
                key={id}
                onClick={() => setTab(id)}
                className={`flex items-center gap-2.5 rounded-lg px-3 py-2 text-left text-sm font-medium transition ${
                  active
                    ? "bg-zinc-800/90 text-white"
                    : "text-zinc-400 hover:bg-zinc-900 hover:text-zinc-200"
                }`}
              >
                <Icon className="h-4 w-4 shrink-0" />
                {label}
              </button>
            );
          })}
        </nav>

        <button
          type="button"
          onClick={() => setTab("models")}
          className="mt-3 rounded-lg border border-zinc-800/80 bg-[#121318] p-2.5 text-left transition hover:border-zinc-700"
        >
          <div className="flex items-center justify-between text-[11px] uppercase tracking-wider text-zinc-500">
            <span>Model</span>
            <span
              className={`h-1.5 w-1.5 rounded-full ${
                status?.workerAlive
                  ? "bg-emerald-400 shadow-[0_0_6px_rgba(52,211,153,0.6)]"
                  : "bg-zinc-600"
              }`}
            />
          </div>
          {activePack ? (
            <>
              <div className="mt-1 truncate text-xs font-medium text-zinc-100">
                {formatLanguages(
                  activePack.languages.length > 0
                    ? activePack.languages
                    : [activePack.id],
                )}
              </div>
              <div className="mt-0.5 truncate text-[10px] text-zinc-500">
                {status?.workerAlive ? "Model loaded" : "Model not loaded"}
              </div>
            </>
          ) : (
            <>
              <div className="mt-1 text-xs font-medium text-zinc-300">
                No model selected
              </div>
              <div className="mt-0.5 text-[10px] text-zinc-500">
                Open Models to install
              </div>
            </>
          )}
        </button>
      </aside>

      {/* Main Content */}
      <main className="flex flex-1 flex-col overflow-hidden">
        {bannerVisible && updateInfo && (
          <div className="flex items-center gap-3 border-b border-sky-500/25 bg-sky-500/10 px-5 py-2 text-xs text-sky-100">
            <RefreshCw
              className={`h-3.5 w-3.5 shrink-0 ${updateState?.checking ? "animate-spin" : ""}`}
            />
            <div className="flex min-w-0 flex-1 items-center gap-3">
              <span className="truncate">
                {updateState?.ready
                  ? `YouKnowASR ${updateInfo.version} is ready to install`
                  : updateState?.downloading
                    ? `Downloading YouKnowASR ${updateInfo.version} in the background…`
                    : `YouKnowASR ${updateInfo.version} is available`}
              </span>
              {updateState?.downloading && (
                <div className="h-1 w-32 shrink-0 overflow-hidden rounded-full bg-sky-500/20">
                  <div
                    className="h-full rounded-full bg-sky-300 transition-[width] duration-200"
                    style={{
                      width: updateProgress ? `${updatePct}%` : "10%",
                    }}
                  />
                </div>
              )}
              {updateState?.downloading && updateProgress && (
                <span className="shrink-0 font-mono text-[11px] tabular-nums text-sky-200/80">
                  {updatePct}%
                </span>
              )}
            </div>
            {updateState?.ready ? (
              <button
                type="button"
                disabled={installingUpdate}
                onClick={() => void handleInstallUpdate()}
                className="shrink-0 rounded-md bg-sky-100 px-2.5 py-1 text-[11px] font-semibold text-sky-950 transition hover:bg-white disabled:opacity-60"
              >
                {installingUpdate ? "Restarting…" : "Restart to update"}
              </button>
            ) : !updateState?.downloading ? (
              <button
                type="button"
                onClick={() =>
                  void checkUpdate(
                    (settings?.updateChannel ?? "stable") as UpdateChannel,
                  )
                }
                className="shrink-0 rounded-md border border-sky-300/40 px-2.5 py-1 text-[11px] font-medium text-sky-100 transition hover:bg-sky-500/20"
              >
                Download
              </button>
            ) : null}
            <button
              type="button"
              onClick={() => setDismissedUpdate(updateInfo.version)}
              className="shrink-0 rounded p-1 text-sky-200/70 hover:bg-sky-500/20 hover:text-white"
              aria-label="Dismiss update banner"
            >
              <X className="h-3.5 w-3.5" />
            </button>
          </div>
        )}

        {notice && (
          <div className="flex items-center justify-between gap-3 border-b border-zinc-800 bg-zinc-900/90 px-5 py-2.5 text-xs text-zinc-200">
            <span>{notice}</span>
            <button
              onClick={() => setNotice(null)}
              className="rounded p-1 text-zinc-400 hover:bg-zinc-800 hover:text-white"
            >
              <X className="h-3.5 w-3.5" />
            </button>
          </div>
        )}

        <div className="flex-1 overflow-y-auto p-6">
          {tab === "dictate" && (
            <div className="mx-auto flex max-w-2xl flex-col gap-4">
              <div className="flex flex-wrap items-start justify-between gap-3">
                <div>
                  <h1 className="text-xl font-semibold tracking-tight">
                    Dictate
                  </h1>
                  <p className="mt-1 text-xs text-zinc-500">
                    Offline · TinyASR v10 · {languageName(settings?.language ?? "en")}
                  </p>
                </div>
                <div className="flex flex-wrap items-center gap-2">
                  <Select
                    label="Language pack"
                    value={settings?.activePackId ?? ""}
                    placeholder="Select pack…"
                    options={installedPacks.map((p) => ({
                      value: p.id,
                      label: formatLanguages(p.languages),
                      description: p.displayName,
                    }))}
                    onChange={(value) => selectPrimaryPack(value)}
                  />
                  <Select
                    label="Dictation language"
                    value={settings?.language ?? "en"}
                    options={(
                      activePack?.languages ?? [settings?.language ?? "en"]
                    ).map((l) => ({ value: l, label: languageName(l) }))}
                    onChange={(value) => selectPrimaryLanguage(value)}
                  />
                </div>
              </div>

              {!modelReady && (
                <div className="flex items-center justify-between gap-3 rounded-xl border border-amber-500/25 bg-amber-500/8 px-3.5 py-2.5 text-xs text-amber-200/90">
                  <span>
                    Download a language pack to start dictating. Required
                    voice detection, language ID, and paragraphing install
                    automatically in the background.
                  </span>
                  <button
                    onClick={() => setTab("models")}
                    className="shrink-0 rounded-md border border-amber-400/30 px-2 py-1 text-[11px] font-medium hover:bg-amber-500/15"
                  >
                    Open Models
                  </button>
                </div>
              )}

              <div className="rounded-2xl border border-zinc-800/90 bg-[#111216] p-5">
                <div className="flex items-center justify-between gap-4">
                  <div className="min-w-0">
                    <div className="flex items-center gap-2 text-[11px] font-medium uppercase tracking-[0.14em] text-zinc-500">
                      <span
                        className={`h-1.5 w-1.5 rounded-full ${
                          phase === "listening"
                            ? "animate-pulse bg-red-400"
                            : phase === "idle"
                              ? "bg-emerald-400"
                              : "animate-pulse bg-sky-400"
                        }`}
                      />
                      {phase === "idle"
                        ? "Ready"
                        : phase === "loading"
                          ? "Loading model"
                          : phase === "listening"
                            ? "Listening"
                            : "Transcribing"}
                    </div>
                    <div className="mt-2.5 flex flex-wrap items-center gap-1.5">
                      {shortcutParts.length === 0 ? (
                        <span className="text-sm text-zinc-400">No shortcut set</span>
                      ) : (
                        shortcutParts.map((part, i) => (
                          <span key={`${part}-${i}`} className="flex items-center gap-1.5">
                            {i > 0 && <span className="text-xs text-zinc-600">+</span>}
                            <kbd className="rounded-lg border border-zinc-700/80 bg-zinc-900/90 px-2.5 py-1 font-mono text-xs font-medium text-zinc-100 shadow-[inset_0_1px_0_rgba(255,255,255,0.06)]">
                              {part}
                            </kbd>
                          </span>
                        ))
                      )}
                    </div>
                    <p className="mt-2 text-xs text-zinc-500">
                      {holdMode
                        ? "Hold to talk, release to insert"
                        : "Press to start, press again to insert"}{" "}
                      · Esc cancels
                    </p>
                  </div>
                  <div className="flex shrink-0 items-center gap-2">
                    {isBusy ? (
                      <button
                        onClick={() => void handleCancel()}
                        disabled={phase === "finalizing"}
                        className="rounded-lg border border-zinc-700 px-3 py-1.5 text-xs text-zinc-200 transition hover:bg-zinc-800 disabled:opacity-40"
                      >
                        Cancel
                      </button>
                    ) : (
                      <Tooltip
                        text={
                          !modelReady
                            ? "Install a model pack first"
                            : holdMode
                              ? "Hold your shortcut to speak"
                              : "Start listening from here"
                        }
                      >
                        <button
                          onClick={() => void handleStart()}
                          disabled={!modelReady}
                          className="flex items-center gap-1.5 rounded-lg border border-zinc-700 bg-zinc-900 px-3 py-1.5 text-xs font-medium text-zinc-100 transition hover:border-zinc-500 hover:bg-zinc-800 disabled:opacity-40"
                        >
                          <Mic className="h-3.5 w-3.5" /> Start
                        </button>
                      </Tooltip>
                    )}
                  </div>
                </div>

                {(hasMlEnPair || canAutoMixSamePack || settings?.mixedLanguages) && (
                  <div className="mt-4 flex items-center justify-between gap-3 border-t border-zinc-800/70 pt-3">
                    <div className="flex min-w-0 items-center gap-2 text-xs text-zinc-300">
                      <Languages className="h-3.5 w-3.5 shrink-0 text-zinc-500" />
                      <span className="shrink-0">Auto-mix</span>
                      {settings?.mixedLanguages ? (
                        <span className="flex items-center gap-1">
                          <span className="rounded-md bg-zinc-800 px-1.5 py-0.5 text-[10px] font-semibold uppercase text-zinc-200">
                            {settings.language}
                          </span>
                          <span className="text-zinc-600">⇄</span>
                          <span className="rounded-md bg-zinc-800 px-1.5 py-0.5 text-[10px] font-semibold uppercase text-zinc-200">
                            {resolvedSecondaryLanguage ?? activeOtherLanguage ?? secondaryPack?.languages[0] ?? "—"}
                          </span>
                        </span>
                      ) : (
                        <span className="text-zinc-500">Off</span>
                      )}
                    </div>
                    {settings?.mixedLanguages ? (
                      <button
                        type="button"
                        onClick={() => void saveSettings({ mixedLanguages: false })}
                        className="rounded-md border border-zinc-700 px-2.5 py-1 text-[11px] font-medium text-zinc-300 hover:border-zinc-500 hover:text-white"
                      >
                        Turn off
                      </button>
                    ) : hasMlEnPair && !canAutoMixSamePack ? (
                      <button
                        type="button"
                        onClick={toggleMlEnMix}
                        className="rounded-md border border-zinc-700 px-2.5 py-1 text-[11px] font-medium text-zinc-300 hover:border-zinc-500 hover:text-white"
                      >
                        Turn on
                      </button>
                    ) : canAutoMixSamePack ? (
                      <button
                        type="button"
                        onClick={enableAutoMix}
                        className="rounded-md border border-zinc-700 px-2.5 py-1 text-[11px] font-medium text-zinc-300 hover:border-zinc-500 hover:text-white"
                      >
                        Turn on
                      </button>
                    ) : null}
                  </div>
                )}
              </div>

              {/* Live preview & Final transcript */}
              <div className="rounded-xl border border-zinc-800/90 bg-[#111216] p-4">
                <div className="mb-2 flex items-center justify-between">
                  <span className="text-xs font-medium uppercase tracking-wider text-zinc-500">
                    {isBusy ? "Live preview" : "Last transcript"}
                  </span>
                  {!isBusy && finalText && (
                    <Tooltip text={copiedKey === "dictate" ? "Copied" : "Copy transcript"}>
                      <button
                        onClick={() => void handleCopyWithKey(finalText, "dictate")}
                        className="flex items-center gap-1 rounded-md border border-zinc-700 px-2 py-1 text-xs text-zinc-200 hover:bg-zinc-800"
                      >
                        {copiedKey === "dictate" ? (
                          <Check className="h-3.5 w-3.5 text-emerald-400" />
                        ) : (
                          <Copy className="h-3.5 w-3.5" />
                        )}
                        {copiedKey === "dictate" ? "Copied" : "Copy"}
                      </button>
                    </Tooltip>
                  )}
                </div>
                <div className="min-h-[84px] whitespace-pre-wrap text-sm leading-relaxed text-zinc-100">
                  {isBusy ? (
                    <>
                      <span>{partial.committed}</span>
                      <span className="text-zinc-400">{partial.tentative}</span>
                      {!partial.committed && !partial.tentative && (
                        <span className="text-zinc-600">
                          Speak into your microphone…
                        </span>
                      )}
                    </>
                  ) : finalText ? (
                    finalText
                  ) : (
                    <span className="text-zinc-600">
                      Final text appears here when dictation stops. Audio never
                      leaves your device.
                    </span>
                  )}
                </div>
                {lastOutcome && (
                  <div className="mt-3 border-t border-zinc-800/70 pt-2 text-[11px] text-zinc-400">
                    {lastOutcome.message}
                  </div>
                )}
              </div>
            </div>
          )}

          {tab === "models" && (
            <div className="mx-auto flex max-w-3xl flex-col gap-4">
              <div className="flex flex-wrap items-center justify-between gap-3">
                <div>
                  <h1 className="text-xl font-semibold tracking-tight">
                    Models
                  </h1>
                  <p className="text-xs text-zinc-400">
                    38 pinned TinyASR v10 packs · SHA-256 verified · 128 MiB
                    decompression cap
                  </p>
                </div>
                <button
                  onClick={() => void invoke("open_models_dir")}
                  className="flex items-center gap-1.5 rounded-lg border border-zinc-800 bg-[#131418] px-3 py-1.5 text-xs text-zinc-300 hover:bg-zinc-800"
                >
                  <FolderOpen className="h-3.5 w-3.5" /> Open folder
                </button>
              </div>

              <div className="relative">
                <Search className="absolute left-3 top-2.5 h-4 w-4 text-zinc-500" />
                <input
                  value={modelSearch}
                  onChange={(e) => setModelSearch(e.target.value)}
                  placeholder="Search by language code (en, ml, ta, hi, es…) or pack ID"
                  className="w-full rounded-lg border border-zinc-800 bg-[#111216] py-2 pl-9 pr-3 text-sm text-zinc-100 outline-none placeholder:text-zinc-600 focus:border-zinc-600"
                />
              </div>

              <div className="flex flex-col gap-2">
                {filteredCatalog.map((item) => {
                  const dl = downloads[item.id];
                  const starting = Boolean(downloadStarting[item.id]) && !dl;
                  const pct =
                    dl && dl.total > 0
                      ? Math.min(
                        100,
                        Math.round((dl.downloaded / dl.total) * 100),
                      )
                      : 0;
                  const isActive =
                    item.kind === "pack" && settings?.activePackId === item.id;
                  return (
                    <div
                      key={item.id}
                      className="flex flex-col gap-2 rounded-xl border border-zinc-800/80 bg-[#111216] p-3.5"
                    >
                      <div className="flex items-center justify-between gap-3">
                        <div className="min-w-0">
                          <div className="flex items-center gap-2">
                            <span className="truncate text-sm font-medium text-zinc-100">
                              {item.displayName}
                            </span>
                            <span className="rounded bg-zinc-800 px-1.5 py-0.5 text-[10px] uppercase text-zinc-400">
                              {item.kind}
                            </span>
                            {item.installed && (
                              <span className="rounded bg-emerald-500/15 px-1.5 py-0.5 text-[10px] text-emerald-300">
                                Installed
                              </span>
                            )}
                          </div>
                          <div className="mt-0.5 text-xs text-zinc-500">
                            {formatBytes(item.bytes)}
                            {item.languages.length > 0 &&
                              ` · ${formatLanguages(item.languages)}`}
                          </div>
                        </div>

                        <div className="flex shrink-0 items-center gap-2">
                          {dl ? (
                            <button
                              onClick={() =>
                                void invoke("cancel_download", { id: item.id })
                              }
                              className="rounded-lg border border-zinc-700 px-2.5 py-1 text-xs text-zinc-300 hover:bg-zinc-800"
                            >
                              Cancel ({pct}%)
                            </button>
                          ) : item.installed ? (
                            <>
                              {item.kind === "pack" && (
                                <button
                                  onClick={() => selectPrimaryPack(item.id)}
                                  className={`rounded-lg px-2.5 py-1 text-xs font-medium ${
                                    isActive
                                      ? "bg-zinc-100 text-zinc-950"
                                      : "border border-zinc-700 text-zinc-200 hover:bg-zinc-800"
                                  }`}
                                >
                                  {isActive ? "Active" : "Use"}
                                </button>
                              )}
                              <Tooltip text="Delete model files">
                                <button
                                  onClick={() => void handleDelete(item.id)}
                                  className="rounded-lg border border-zinc-800 p-1.5 text-zinc-400 hover:border-red-500/40 hover:text-red-300"
                                >
                                  <Trash2 className="h-3.5 w-3.5" />
                                </button>
                              </Tooltip>
                            </>
                          ) : (
                            <>
                              <Tooltip text="Import a downloaded model file">
                                <button
                                  onClick={() => void handleImport(item.id)}
                                  disabled={starting}
                                  className="flex items-center gap-1 rounded-lg border border-zinc-800 px-2.5 py-1 text-xs text-zinc-300 transition hover:bg-zinc-800 disabled:opacity-40"
                                >
                                  <Upload className="h-3.5 w-3.5" /> Import
                                </button>
                              </Tooltip>
                              <button
                                onClick={() => void handleDownload(item.id)}
                                disabled={starting}
                                className="flex items-center gap-1 rounded-lg bg-zinc-100 px-2.5 py-1 text-xs font-medium text-zinc-950 transition hover:bg-white disabled:opacity-70"
                              >
                                {starting ? (
                                  <Loader2 className="h-3.5 w-3.5 animate-spin" />
                                ) : (
                                  <Download className="h-3.5 w-3.5" />
                                )}
                                {starting ? "Starting…" : "Download"}
                              </button>
                            </>
                          )}
                        </div>
                      </div>
                      <div
                        className={`h-1.5 overflow-hidden rounded-full bg-zinc-800/70 transition-opacity duration-200 ${dl || starting ? "opacity-100" : "opacity-0"}`}
                      >
                        <div
                          className={`h-full rounded-full bg-zinc-100 transition-[width] duration-200 ${starting ? "animate-pulse" : ""}`}
                          style={{ width: dl ? `${pct}%` : starting ? "12%" : "0%" }}
                        />
                      </div>
                    </div>
                  );
                })}
              </div>
            </div>
          )}

          {tab === "file" && (
            <div className="mx-auto flex max-w-2xl flex-col gap-4">
              <div>
                <h1 className="text-xl font-semibold tracking-tight">
                  Transcribe File
                </h1>
                <p className="text-xs text-zinc-400">
                  Offline WAV transcription (16 / 44.1 / 48 kHz mono or stereo,
                  plus generic resample fallback).
                </p>
              </div>
              <div className="flex items-center gap-3 rounded-xl border border-zinc-800 bg-[#111216] p-4">
                <button
                  onClick={() => void handlePickAudio()}
                  className="rounded-lg border border-zinc-700 px-3 py-1.5 text-xs text-zinc-200 hover:bg-zinc-800"
                >
                  Choose WAV file
                </button>
                <span className="min-w-0 flex-1 truncate text-xs text-zinc-400">
                  {filePath ?? "No file selected"}
                </span>
                {fileProgress && !fileProgress.done ? (
                  <button
                    onClick={() => void invoke("cancel_file_job")}
                    className="rounded-lg border border-zinc-700 px-3 py-1.5 text-xs text-zinc-200 hover:bg-zinc-800"
                  >
                    Cancel
                  </button>
                ) : (
                  <button
                    onClick={() => void handleTranscribeFile()}
                    disabled={!filePath}
                    className="rounded-lg bg-zinc-100 px-3.5 py-1.5 text-xs font-medium text-zinc-950 hover:bg-white disabled:opacity-40"
                  >
                    Transcribe
                  </button>
                )}
              </div>
              {fileProgress && !fileProgress.done && (
                <div className="h-2 overflow-hidden rounded-full bg-zinc-800">
                  <div
                    className="h-full bg-zinc-100 transition-all"
                    style={{
                      width: `${Math.round(fileProgress.progress * 100)}%`,
                    }}
                  />
                </div>
              )}
              {fileProgress?.text && (
                <div className="rounded-xl border border-zinc-800 bg-[#111216] p-4">
                  <div className="mb-2 flex items-center justify-between">
                    <span className="text-xs uppercase tracking-wider text-zinc-500">
                      Result
                    </span>
                    <Tooltip text={copiedKey === "file" ? "Copied" : "Copy result"}>
                      <button
                        onClick={() => void handleCopyWithKey(fileProgress.text!, "file")}
                        className="flex items-center gap-1 rounded border border-zinc-700 px-2 py-1 text-xs text-zinc-200 hover:bg-zinc-800"
                      >
                        {copiedKey === "file" ? (
                          <Check className="h-3.5 w-3.5 text-emerald-400" />
                        ) : (
                          <Copy className="h-3.5 w-3.5" />
                        )}
                        {copiedKey === "file" ? "Copied" : "Copy"}
                      </button>
                    </Tooltip>
                  </div>
                  {fileProgress.words && fileProgress.words.length > 0 ? (
                    <div className="max-h-[420px] overflow-y-auto pr-1">
                      <TimedText words={fileProgress.words} />
                    </div>
                  ) : (
                    <p className="whitespace-pre-wrap text-sm leading-relaxed text-zinc-100">
                      {fileProgress.text}
                    </p>
                  )}
                </div>
              )}
            </div>
          )}

          {tab === "history" && (
            <div className="mx-auto flex max-w-2xl flex-col gap-4">
              <div className="flex flex-wrap items-start justify-between gap-3">
                <div>
                  <h1 className="text-xl font-semibold tracking-tight">
                    History
                  </h1>
                  <p className="text-xs text-zinc-400">
                    Off by default for privacy. Stored only locally when turned
                    on.
                  </p>
                </div>
                <div className="flex flex-wrap items-center gap-3">
                  <div className="flex items-center gap-2 text-xs text-zinc-300">
                    <Toggle
                      label="Enable history"
                      checked={settings?.historyEnabled ?? false}
                      onChange={(next) =>
                        void saveSettings({ historyEnabled: next })
                      }
                    />
                    Enable history
                  </div>
                  <div className="flex items-center gap-2 text-xs text-zinc-300">
                    <Toggle
                      label="Keep recordings"
                      checked={settings?.keepRecordings ?? true}
                      onChange={(next) =>
                        void saveSettings({ keepRecordings: next })
                      }
                    />
                    Keep recordings
                  </div>
                  {history.length > 0 && (
                    <button
                      onClick={async () => {
                        try {
                          await invoke("stop_history_audio");
                        } catch {
                          // ignore
                        }
                        setPlayingId(null);
                        setPlaybackProgress(null);
                        await invoke("clear_history");
                        setHistory([]);
                      }}
                      className="rounded-lg border border-zinc-700 px-2.5 py-1 text-xs text-zinc-300 hover:bg-zinc-800"
                    >
                      Clear all
                    </button>
                  )}
                </div>
              </div>

              <div className="flex items-center justify-between gap-4 rounded-xl border border-zinc-800 bg-[#111216] px-4 py-3">
                <div>
                  <div className="text-sm font-medium">Keep history for</div>
                  <div className="text-xs text-zinc-500">
                    Older transcripts and saved recordings are pruned
                    automatically
                  </div>
                </div>
                <Select
                  label="History retention"
                  value={settings?.historyRetention ?? "week"}
                  options={retentionOptions}
                  onChange={(value) =>
                    void saveSettings({
                      historyRetention: value as HistoryRetention,
                    })
                  }
                />
              </div>

              {!settings?.historyEnabled ? (
                <div className="rounded-xl border border-zinc-800 bg-[#111216] p-6 text-center text-xs text-zinc-400">
                  History is disabled. Nothing is saved to disk.
                </div>
              ) : history.length === 0 ? (
                <div className="rounded-xl border border-zinc-800 bg-[#111216] p-6 text-center text-xs text-zinc-500">
                  No transcripts saved yet.
                </div>
              ) : (
                <div className="flex flex-col gap-2.5">
                  {history.map((entry) => {
                    const expanded = expandedHistory === entry.id;
                    const long =
                      entry.text.length > 180 ||
                      entry.text.split("\n").length > 3;
                    const copyKey = `history-${entry.id}`;
                    const playing = playingId === entry.id;
                    const progress =
                      playbackProgress?.id === entry.id
                        ? playbackProgress
                        : null;
                    const audioDuration =
                      progress?.durationMs || entry.audioMs || 0;
                    const audioPosition = playing ? progress?.positionMs ?? 0 : 0;
                    return (
                      <div
                        key={entry.id}
                        className="rounded-xl border border-zinc-800/80 bg-[#111216] p-3.5 transition hover:border-zinc-700/80"
                      >
                        <div className="mb-2 flex items-center justify-between gap-2">
                          <div className="flex min-w-0 items-center gap-2 text-[11px] text-zinc-500">
                            {entry.audioFile && (
                              <Tooltip
                                text={playing ? "Stop recording" : "Play recording"}
                              >
                                <button
                                  type="button"
                                  onClick={() => void toggleHistoryAudio(entry)}
                                  className={`flex h-6 w-6 shrink-0 items-center justify-center rounded-full border transition ${
                                    playing
                                      ? "border-zinc-500 bg-zinc-800 text-zinc-100"
                                      : "border-zinc-700 text-zinc-200 hover:border-zinc-500 hover:bg-zinc-800"
                                  }`}
                                >
                                  {playing ? (
                                    <Pause className="h-3 w-3" />
                                  ) : (
                                    <Play className="h-3 w-3" />
                                  )}
                                </button>
                              </Tooltip>
                            )}
                            <span className="truncate">
                              <span className="text-zinc-300">
                                {formatTimestamp(entry.timestampMs)}
                              </span>{" "}
                              · {languageName(entry.language)} · {entry.source}
                              {entry.audioMs
                                ? ` · ${Math.round(entry.audioMs / 1000)}s voice`
                                : ""}
                            </span>
                          </div>
                          <div className="flex shrink-0 items-center gap-1">
                            <Tooltip
                              text={copiedKey === copyKey ? "Copied" : "Copy transcript"}
                            >
                              <button
                                type="button"
                                onClick={() => void handleCopyWithKey(entry.text, copyKey)}
                                className={`flex h-7 items-center gap-1 rounded-md border px-2 text-[11px] transition ${
                                  copiedKey === copyKey
                                    ? "border-emerald-500/40 bg-emerald-500/10 text-emerald-300"
                                    : "border-zinc-800 text-zinc-400 hover:border-zinc-600 hover:text-zinc-100"
                                }`}
                              >
                                {copiedKey === copyKey ? (
                                  <>
                                    <Check className="h-3 w-3" /> Copied
                                  </>
                                ) : (
                                  <>
                                    <Copy className="h-3 w-3" /> Copy
                                  </>
                                )}
                              </button>
                            </Tooltip>
                            <Tooltip text="Delete entry">
                              <button
                                type="button"
                                onClick={() => void handleDeleteHistory(entry.id)}
                                className="flex h-7 w-7 items-center justify-center rounded-md border border-zinc-800 text-zinc-400 transition hover:border-red-500/40 hover:text-red-300"
                              >
                                <Trash2 className="h-3 w-3" />
                              </button>
                            </Tooltip>
                          </div>
                        </div>
                        {expanded && entry.words && entry.words.length > 0 ? (
                          <TimedText words={entry.words} />
                        ) : (
                          <p
                            className={`whitespace-pre-wrap break-words text-sm leading-relaxed text-zinc-100 ${
                              expanded ? "" : "line-clamp-3"
                            }`}
                          >
                            {entry.text}
                          </p>
                        )}
                        {entry.audioFile && audioDuration > 0 && (
                          <HistoryScrubber
                            durationMs={audioDuration}
                            positionMs={audioPosition}
                            playing={playing}
                            onCommit={(ms) => void seekHistoryTo(entry, ms)}
                          />
                        )}
                        {long && (
                          <button
                            type="button"
                            onClick={() =>
                              setExpandedHistory(expanded ? null : entry.id)
                            }
                            className="mt-1.5 flex items-center gap-1 text-[11px] font-medium text-zinc-400 transition hover:text-zinc-100"
                          >
                            {expanded ? (
                              <ChevronUp className="h-3 w-3" />
                            ) : (
                              <ChevronDown className="h-3 w-3" />
                            )}
                            {expanded ? "Show less" : "Show more"}
                          </button>
                        )}
                      </div>
                    );
                  })}
                </div>
              )}
            </div>
          )}

          {tab === "vocabulary" && settings && (
            <div className="mx-auto flex max-w-2xl flex-col gap-4">
              <div>
                <h1 className="text-xl font-semibold tracking-tight">
                  Vocabulary
                </h1>
                <p className="text-xs text-zinc-400">
                  Teach YouKnowASR how you say names and words. Each "sounds
                  like" spelling is replaced with its word in every transcript.
                </p>
              </div>

              <div className="flex flex-col gap-3 rounded-xl border border-zinc-800 bg-[#111216] p-4">
                <div className="grid gap-2 sm:grid-cols-[1fr_1.4fr_auto]">
                  <input
                    value={vocabTerm}
                    onChange={(e) => setVocabTerm(e.target.value)}
                    onKeyDown={(e) => {
                      if (e.key === "Enter") void addVocabularyEntry();
                    }}
                    placeholder="Word, e.g. YouKnowNet"
                    className="rounded-lg border border-zinc-800 bg-[#0b0c0e] px-3 py-2 text-sm text-zinc-100 outline-none placeholder:text-zinc-600 focus:border-zinc-600"
                  />
                  <input
                    value={vocabSounds}
                    onChange={(e) => setVocabSounds(e.target.value)}
                    onKeyDown={(e) => {
                      if (e.key === "Enter") void addVocabularyEntry();
                    }}
                    placeholder="Sounds like: Uno net, you know net (comma separated)"
                    className="rounded-lg border border-zinc-800 bg-[#0b0c0e] px-3 py-2 text-sm text-zinc-100 outline-none placeholder:text-zinc-600 focus:border-zinc-600"
                  />
                  <button
                    type="button"
                    onClick={() => void addVocabularyEntry()}
                    disabled={!vocabTerm.trim()}
                    className="rounded-lg bg-zinc-100 px-4 py-2 text-xs font-semibold text-zinc-950 transition hover:bg-white disabled:opacity-40"
                  >
                    Add word
                  </button>
                </div>
                <div className="text-[11px] text-zinc-500">
                  Add the correct spelling as the word, then list how the
                  misheard version sounds separated by commas. Matches are
                  whole-word and ignore case.
                </div>
              </div>

              {(settings.vocabulary ?? []).length === 0 ? (
                <div className="rounded-xl border border-zinc-800 bg-[#111216] p-6 text-center text-xs text-zinc-500">
                  No custom words yet. Add one above and it is fixed in every
                  future transcript.
                </div>
              ) : (
                <div className="flex flex-col gap-2">
                  {(settings.vocabulary ?? []).map((entry) => (
                    <div
                      key={entry.term}
                      className="flex items-center justify-between gap-3 rounded-xl border border-zinc-800 bg-[#111216] p-3.5"
                    >
                      <div className="min-w-0">
                        <div className="text-sm font-medium text-zinc-100">
                          {entry.term}
                        </div>
                        <div className="mt-1 flex flex-wrap gap-1.5">
                          {(entry.soundsLike ?? []).length === 0 ? (
                            <span className="text-[11px] text-zinc-500">
                              No sounds-like spellings yet
                            </span>
                          ) : (
                            entry.soundsLike.map((spelling) => (
                              <span
                                key={spelling}
                                className="rounded bg-zinc-800 px-1.5 py-0.5 text-[11px] text-zinc-300"
                              >
                                {spelling}
                              </span>
                            ))
                          )}
                        </div>
                      </div>
                      <Tooltip text="Remove word">
                        <button
                          type="button"
                          onClick={() => void removeVocabularyEntry(entry.term)}
                          className="rounded-lg border border-zinc-800 p-1.5 text-zinc-400 transition hover:border-red-500/40 hover:text-red-300"
                        >
                          <Trash2 className="h-3.5 w-3.5" />
                        </button>
                      </Tooltip>
                    </div>
                  ))}
                </div>
              )}
            </div>
          )}

          {tab === "settings" && settings && (
            <div className="mx-auto flex max-w-2xl flex-col gap-4">
              <h1 className="text-xl font-semibold tracking-tight">Settings</h1>

              <div className="grid gap-3 rounded-xl border border-zinc-800 bg-[#111216] p-4 text-sm">
                <div className="flex items-start justify-between gap-4">
                  <div>
                    <div className="flex items-center gap-2 font-medium">
                      Global shortcut
                      {status?.shortcutActive && (
                        <span className="rounded-full bg-emerald-500/15 px-2 py-0.5 text-[10px] font-medium text-emerald-300">
                          Active globally
                        </span>
                      )}
                    </div>
                    <div className="text-xs text-zinc-500">
                      Click and press keys, or toggle <strong>Meta / Win</strong>{" "}
                      if your desktop grabs it
                    </div>
                    {status?.shortcutError && (
                      <div className="mt-1.5 text-xs text-amber-300" role="alert">
                        {status.shortcutError}
                      </div>
                    )}
                    {pasteTools?.sessionType === "wayland" &&
                      !pasteTools.kdeAutoShortcut && (
                        <div className="mt-1.5 flex flex-wrap items-center gap-2 text-[11px] text-zinc-400">
                          <span>
                            On this Wayland desktop, bind your shortcut to{" "}
                            <code className="rounded bg-zinc-800 px-1 py-0.5 text-zinc-200">
                              youknowasr --toggle-dictation
                            </code>
                          </span>
                          <button
                            type="button"
                            onClick={async () => {
                              try {
                                const p = await invoke<string>(
                                  "install_wayland_toggle_entry",
                                );
                                setNotice(`Added shortcut launcher at ${p}.`);
                              } catch (err) {
                                setNotice(String(err));
                              }
                            }}
                            className="rounded border border-zinc-700 px-2 py-0.5 text-[10px] text-zinc-200 hover:bg-zinc-800"
                          >
                            Add launcher entry
                          </button>
                        </div>
                      )}
                  </div>
                  <ShortcutRecorder
                    value={settings.shortcut}
                    onSave={async (shortcut) => {
                      await saveSettings({ shortcut });
                    }}
                  />
                </div>

                <div className="flex items-center justify-between gap-4 border-t border-zinc-800/70 pt-3">
                  <div>
                    <div className="font-medium">Shortcut behavior</div>
                    <div className="text-xs text-zinc-500">
                      {holdMode
                        ? "Hold the shortcut while speaking, release to transcribe"
                        : "Press once to start listening, press again to insert"}
                    </div>
                  </div>
                  <Segmented<ShortcutMode>
                    label="Shortcut behavior"
                    value={settings.shortcutMode ?? "toggle"}
                    options={[
                      { value: "toggle", label: "Toggle" },
                      { value: "hold", label: "Hold to talk" },
                    ]}
                    onChange={(shortcutMode) => {
                      if (
                        shortcutMode === "hold" &&
                        !isHoldShortcut(settings.shortcut)
                      ) {
                        setNotice(
                          "Hold to talk works best with a held key like Ctrl+Space.",
                        );
                      }
                      void saveSettings({ shortcutMode });
                    }}
                  />
                </div>

                <div className="border-t border-zinc-800/70 pt-3">
                  <OverlayPicker
                    value={settings.overlayStyle}
                    language={settings.language}
                    showText={settings.showOverlayText}
                    onSelect={async (overlayStyle) => {
                      await saveSettings({ overlayStyle });
                    }}
                    onPreviewOnScreen={async () => {
                      await invoke("preview_overlay");
                    }}
                  />
                </div>

                <div className="border-t border-zinc-800/70 pt-3">
                  <label className="flex items-center justify-between gap-4">
                    <div>
                      <div className="font-medium">
                        Show live text in overlay
                      </div>
                      <div className="text-xs text-zinc-500">
                        Display the live transcript inside the overlay. Off
                        keeps compact styles as a small pill.
                      </div>
                    </div>
                    <Toggle
                      label="Show live text in overlay"
                      checked={settings.showOverlayText}
                      onChange={(next) =>
                        void saveSettings({ showOverlayText: next })
                      }
                    />
                  </label>
                </div>

                <div className="flex items-center justify-between gap-4 border-t border-zinc-800/70 pt-3">
                  <div>
                    <div className="flex items-center gap-2 font-medium">
                      Paste method
                      {pasteTools?.sessionType === "wayland" &&
                        !pasteTools.wtypeUsable &&
                        !pasteTools.dotool &&
                        !pasteTools.ydotool &&
                        pasteTools.portalReady && (
                          <span className="rounded-full bg-emerald-500/15 px-2 py-0.5 text-[10px] font-medium text-emerald-300">
                            Auto-paste ready
                          </span>
                        )}
                    </div>
                    <div className="text-xs text-zinc-500">
                      Pastes the finished text straight into your active field on stop
                    </div>
                  </div>
                  <div className="flex items-center gap-2">
                    {pasteTools?.sessionType === "wayland" &&
                      !pasteTools.wtypeUsable &&
                      !pasteTools.dotool &&
                      !pasteTools.ydotool &&
                      !pasteTools.portalReady &&
                      settings.pasteMethod !== "copy_only" && (
                        <button
                          type="button"
                          onClick={async () => {
                            try {
                              setNotice(
                                "Approve the desktop keyboard prompt once so YouKnowASR can auto-paste.",
                              );
                              await invoke("enable_wayland_autopaste");
                              setPasteTools(
                                await invoke<PasteToolReport>("probe_paste_tools"),
                              );
                              setNotice(
                                "Wayland auto-paste enabled! Dictation will now paste straight into your input field.",
                              );
                            } catch (err) {
                              setNotice(String(err));
                            }
                          }}
                          className="rounded-lg bg-zinc-100 px-3 py-1.5 text-xs font-medium text-zinc-950 hover:bg-white"
                        >
                          Enable Auto-Paste
                        </button>
                      )}
                    <Select
                      label="Paste method"
                      value={settings.pasteMethod}
                      options={pasteMethodOptions}
                      onChange={(value) =>
                        void saveSettings({
                          pasteMethod: value as PasteMethod,
                        })
                      }
                    />
                  </div>
                </div>

                <div className="border-t border-zinc-800/70 pt-3">
                  <label className="flex items-center justify-between gap-4">
                    <div>
                      <div className="font-medium">Sound effects</div>
                      <div className="text-xs text-zinc-500">
                        Start, stop, and cancel cues — choose a Handy or Hex
                        sound theme
                      </div>
                    </div>
                    <Toggle
                      label="Sound effects"
                      checked={settings.soundEffects}
                      onChange={(next) =>
                        void saveSettings({ soundEffects: next })
                      }
                    />
                  </label>
                  {settings.soundEffects && (
                    <div className="mt-3 flex items-center justify-between gap-4">
                      <div>
                        <div className="text-sm font-medium">Sound theme</div>
                        <div className="text-xs text-zinc-500">
                          Pick the sound set played on start, stop, and cancel
                        </div>
                      </div>
                      <Select
                        label="Sound theme"
                        value={settings.soundTheme}
                        options={soundThemeOptions}
                        onChange={(value) =>
                          void saveSettings({
                            soundTheme: value as SoundTheme,
                          })
                        }
                      />
                    </div>
                  )}
                </div>

                <label className="flex items-center justify-between gap-4 border-t border-zinc-800/70 pt-3">
                  <div>
                    <div className="font-medium">
                      Live typing in input field
                    </div>
                    <div className="text-xs text-zinc-500">
                      Streams text into the focused field while speaking. Stay
                      in the same field; some apps handle Malayalam/Unicode
                      better with paste-on-stop.
                    </div>
                  </div>
                  <Toggle
                    label="Live typing in input field"
                    checked={settings.liveTyping}
                    onChange={(next) =>
                      void saveSettings({ liveTyping: next })
                    }
                  />
                </label>

                <div className="flex flex-col gap-3 border-t border-zinc-800/70 pt-3">
                  <div className="flex items-center justify-between gap-4">
                    <div>
                      <div className="flex items-center gap-2 font-medium">
                        <Languages className="h-4 w-4 text-zinc-400" />
                        Auto-mix languages
                      </div>
                      <div className="text-xs text-zinc-500">
                        Switch between two languages on natural pauses. Two-language
                        packs configure this automatically.
                      </div>
                    </div>
                    <div className="flex items-center gap-2">
                      {hasMlEnPair && !isMlEnMixed && (
                        <button
                          type="button"
                          onClick={toggleMlEnMix}
                          className="rounded-lg border border-zinc-700 px-2.5 py-1 text-xs font-medium text-zinc-200 hover:border-zinc-500 hover:bg-zinc-800"
                        >
                          Use EN + ML
                        </button>
                      )}
                      <Toggle
                        label="Auto-mix languages"
                        checked={settings.mixedLanguages}
                        onChange={(enabled) => {
                          if (enabled) {
                            enableAutoMix();
                          } else {
                            void saveSettings({ mixedLanguages: false });
                          }
                        }}
                      />
                    </div>
                  </div>
                  {settings.mixedLanguages && (
                    <div className="rounded-lg border border-zinc-800/80 bg-[#0b0c0e] p-3">
                      <div className="flex flex-wrap items-center gap-2">
                        <span className="flex items-center gap-1.5 text-xs">
                          <span className="rounded-md bg-zinc-800 px-2 py-1 text-[11px] font-semibold text-zinc-100">
                            {languageName(settings.language)}
                          </span>
                          <span className="text-zinc-600">⇄</span>
                          <span className="rounded-md bg-zinc-800 px-2 py-1 text-[11px] font-semibold text-zinc-100">
                            {languageName(
                              resolvedSecondaryLanguage ??
                                activeOtherLanguage ??
                                secondaryPack?.languages[0] ??
                                "—",
                            )}
                          </span>
                        </span>
                        <div className="ml-auto flex flex-wrap items-center gap-2">
                          <Select
                            label="Second language pack"
                            value={settings.secondaryPackId ?? ""}
                            placeholder="Select pack…"
                            options={[...installedPacks]
                              .sort(
                                (a, b) =>
                                  Number(b.id === settings.activePackId) -
                                  Number(a.id === settings.activePackId),
                              )
                              .map((p) => ({
                                value: p.id,
                                label: formatLanguages(p.languages),
                                description:
                                  p.id === settings.activePackId
                                    ? "Same pack"
                                    : p.displayName,
                              }))}
                            onChange={(value) => selectSecondaryPack(value)}
                          />
                          <Select
                            label="Second language"
                            value={resolvedSecondaryLanguage ?? ""}
                            placeholder="Select language…"
                            options={(
                              secondaryPack?.languages ??
                              (resolvedSecondaryLanguage
                                ? [resolvedSecondaryLanguage]
                                : [])
                            )
                              .filter(
                                (l) =>
                                  l.toLowerCase() !==
                                  (settings.language ?? "").toLowerCase(),
                              )
                              .map((l) => ({ value: l, label: languageName(l) }))}
                            onChange={(value) =>
                              void saveSettings({
                                secondaryLanguage: value || null,
                              })
                            }
                          />
                        </div>
                      </div>
                    </div>
                  )}
                </div>

                <label className="flex items-center justify-between gap-4 border-t border-zinc-800/70 pt-3">
                  <div>
                    <div className="font-medium">Microphone</div>
                    <div className="text-xs text-zinc-500">
                      Capture input device (16/44.1/48 kHz)
                    </div>
                  </div>
                  <Select
                    label="Microphone"
                    className="max-w-[260px]"
                    value={settings.inputDevice ?? ""}
                    options={[
                      {
                        value: "",
                        label: "System default",
                        description: "Use the OS default input device",
                      },
                      ...devices.map((d) => ({ value: d, label: d })),
                    ]}
                    onChange={(value) =>
                      void saveSettings({
                        inputDevice: value || null,
                      })
                    }
                  />
                </label>

                <label className="flex items-center justify-between gap-4 border-t border-zinc-800/70 pt-3">
                  <div>
                    <div className="font-medium">
                      Auto language detect (file transcribe)
                    </div>
                    <div className="text-xs text-zinc-500">
                      Manual by default; opt-in TinyLID when installed
                    </div>
                  </div>
                  <Toggle
                    label="Auto language detect"
                    checked={settings.autoLanguage}
                    onChange={(next) =>
                      void saveSettings({ autoLanguage: next })
                    }
                  />
                </label>

                <div className="flex items-center justify-between gap-4 border-t border-zinc-800/70 pt-3">
                  <div>
                    <div className="font-medium">Idle unload (minutes)</div>
                    <div className="text-xs text-zinc-500">
                      Worker process exits after idle time to return 100% RAM
                    </div>
                  </div>
                  <div className="flex items-center gap-1.5">
                    {[1, 2, 5, 15, 30].map((m) => {
                      const active =
                        Math.round(settings.idleUnloadSecs / 60) === m;
                      return (
                        <button
                          key={m}
                          type="button"
                          onClick={() =>
                            void saveSettings({ idleUnloadSecs: m * 60 })
                          }
                          className={`rounded-md border px-2 py-1 text-[11px] font-medium transition ${
                            active
                              ? "border-zinc-200 bg-zinc-100 text-zinc-950"
                              : "border-zinc-800 bg-[#0b0c0e] text-zinc-400 hover:border-zinc-600 hover:text-zinc-200"
                          }`}
                        >
                          {m}m
                        </button>
                      );
                    })}
                    <input
                      type="number"
                      min={1}
                      max={60}
                      value={Math.max(1, Math.round(settings.idleUnloadSecs / 60))}
                      onChange={(e) => {
                        const mins = Math.min(
                          60,
                          Math.max(1, Number(e.target.value) || 1),
                        );
                        void saveSettings({ idleUnloadSecs: mins * 60 });
                      }}
                      className="w-16 rounded-lg border border-zinc-700 bg-[#0b0c0e] px-2 py-1 text-center text-xs text-zinc-100"
                    />
                    <span className="text-xs text-zinc-500">min</span>
                  </div>
                </div>

                <label className="flex items-center justify-between gap-4 border-t border-zinc-800/70 pt-3">
                  <div>
                    <div className="font-medium">Start with Windows</div>
                    <div className="text-xs text-zinc-500">
                      Launch YouKnowASR automatically when you sign in
                    </div>
                  </div>
                  <Toggle
                    label="Start with Windows"
                    checked={settings.autostart}
                    onChange={(next) =>
                      void saveSettings({ autostart: next })
                    }
                  />
                </label>

                <label className="flex items-center justify-between gap-4 border-t border-zinc-800/70 pt-3">
                  <div>
                    <div className="font-medium">Start in tray</div>
                    <div className="text-xs text-zinc-500">
                      When started at sign-in, stay in the system tray instead of
                      opening the window
                    </div>
                  </div>
                  <Toggle
                    label="Start in tray"
                    checked={settings.startMinimized ?? false}
                    onChange={(next) =>
                      void saveSettings({ startMinimized: next })
                    }
                  />
                </label>
              </div>

              {/* Compute */}
              <div className="grid gap-3 rounded-xl border border-zinc-800 bg-[#111216] p-4 text-sm">
                <div className="flex items-center gap-2 font-medium">
                  <Cpu className="h-4 w-4 text-zinc-400" />
                  Compute
                </div>
                <div>
                  <div className="text-xs text-zinc-500">
                    Device used for speech recognition. TinyASR v10 runs on the
                    CPU; detected GPUs are shown for reference.
                  </div>
                  <div className="mt-2 flex flex-col gap-1.5">
                    <button
                      type="button"
                      onClick={() => void saveSettings({ computeDevice: "cpu" })}
                      className={`flex items-center justify-between rounded-lg border px-3 py-2 text-left text-xs transition ${
                        (settings.computeDevice || "cpu") === "cpu"
                          ? "border-zinc-200 bg-zinc-100 text-zinc-950"
                          : "border-zinc-800 bg-[#0b0c0e] text-zinc-300 hover:border-zinc-600"
                      }`}
                    >
                      <span className="font-medium">CPU</span>
                      <span className="text-[11px] opacity-70">
                        {(settings.computeDevice || "cpu") === "cpu"
                          ? "Selected"
                          : "Select"}
                      </span>
                    </button>
                    {computeDevices.map((gpu) => (
                      <Tooltip
                        key={gpu}
                        text="GPU acceleration is not available for TinyASR v10 in this build"
                        className="w-full"
                      >
                        <button
                          type="button"
                          disabled
                          className="flex w-full cursor-not-allowed items-center justify-between rounded-lg border border-zinc-800/70 bg-[#0b0c0e] px-3 py-2 text-left text-xs text-zinc-500"
                        >
                          <span className="font-medium">{gpu}</span>
                          <span className="text-[11px] text-zinc-600">
                            GPU · unavailable
                          </span>
                        </button>
                      </Tooltip>
                    ))}
                  </div>
                </div>
                <div className="flex items-center justify-between gap-4 border-t border-zinc-800/70 pt-3">
                  <div>
                    <div className="font-medium">CPU threads</div>
                    <div className="text-xs text-zinc-500">
                      Decode threads used by the speech engine (1–16)
                    </div>
                  </div>
                  <div className="flex items-center gap-1.5">
                    {[2, 4, 6, 8].map((t) => {
                      const active = settings.threads === t;
                      return (
                        <button
                          key={t}
                          type="button"
                          onClick={() => void saveSettings({ threads: t })}
                          className={`rounded-md border px-2 py-1 text-[11px] font-medium transition ${
                            active
                              ? "border-zinc-200 bg-zinc-100 text-zinc-950"
                              : "border-zinc-800 bg-[#0b0c0e] text-zinc-400 hover:border-zinc-600 hover:text-zinc-200"
                          }`}
                        >
                          {t}
                        </button>
                      );
                    })}
                    <input
                      type="number"
                      min={1}
                      max={16}
                      value={settings.threads}
                      onChange={(e) => {
                        const threads = Math.min(
                          16,
                          Math.max(1, Number(e.target.value) || 1),
                        );
                        void saveSettings({ threads });
                      }}
                      className="w-16 rounded-lg border border-zinc-700 bg-[#0b0c0e] px-2 py-1 text-center text-xs text-zinc-100"
                    />
                  </div>
                </div>
                <label className="flex items-center justify-between gap-4 border-t border-zinc-800/70 pt-3">
                  <div>
                    <div className="font-medium">Low CPU mode</div>
                    <div className="text-xs text-zinc-500">
                      Uses fewer threads and a lighter decode profile to keep
                      the desktop responsive
                    </div>
                  </div>
                  <Toggle
                    label="Low CPU mode"
                    checked={settings.lowCpu}
                    onChange={(lowCpu) => void saveSettings({ lowCpu })}
                  />
                </label>
              </div>

            </div>
          )}

          {tab === "about" && settings && (
            <div className="mx-auto flex max-w-2xl flex-col gap-4">
              <div className="flex items-center gap-3">
                <YouKnowASRMark width={48} height={48} />
                <div>
                  <h1 className="text-xl font-semibold tracking-tight">
                    YouKnowASR {appVersion}
                  </h1>
                </div>
              </div>

              <div className="flex items-center gap-2 px-1 text-xs text-zinc-400">
                <ShieldCheck className="h-3.5 w-3.5 shrink-0 text-emerald-400" />
                Audio stays on your device — no cloud, no account, no telemetry.
              </div>

              {/* Updates */}
              <div className="grid gap-3 rounded-xl border border-zinc-800 bg-[#111216] p-4 text-sm">
                <div className="flex items-center justify-between gap-4">
                  <div>
                    <div className="text-sm font-medium">Update channel</div>
                    <div className="text-xs text-zinc-500">
                      Stable gets full releases; Canary gets new builds first
                    </div>
                  </div>
                  <Segmented<UpdateChannel>
                    label="Update channel"
                    value={settings.updateChannel ?? "stable"}
                    options={[
                      { value: "stable", label: "Stable" },
                      { value: "canary", label: "Canary" },
                    ]}
                    onChange={(updateChannel) => {
                      void saveSettings({ updateChannel }).then(() =>
                        checkUpdate(updateChannel),
                      );
                    }}
                  />
                </div>
                <div className="flex items-center justify-between gap-4 border-t border-zinc-800/70 pt-3">
                  <div>
                    <div className="text-sm font-medium">Check automatically</div>
                    <div className="text-xs text-zinc-500">
                      Look for a newer release in the background and download
                      it silently
                    </div>
                  </div>
                  <Toggle
                    label="Check automatically"
                    checked={settings.autoUpdateCheck ?? true}
                    onChange={(autoUpdateCheck) =>
                      void saveSettings({ autoUpdateCheck })
                    }
                  />
                </div>
                <div className="flex items-center justify-between gap-4 border-t border-zinc-800/70 pt-3">
                  <div className="text-xs text-zinc-400">
                    {updateState?.checking
                      ? "Checking GitHub Releases…"
                      : updateState?.lastCheckedMs &&
                          !updateInfo &&
                          !updateState?.error
                        ? `You are on the latest ${updateState.channel || (settings.updateChannel ?? "stable")} release.`
                        : "Updates download in the background and install with one click."}
                  </div>
                  <button
                    type="button"
                    disabled={updateState?.checking}
                    onClick={() =>
                      void checkUpdate(settings.updateChannel ?? "stable")
                    }
                    className="flex items-center gap-1.5 rounded-lg border border-zinc-700 px-3 py-1.5 text-xs text-zinc-200 transition hover:border-zinc-500 hover:bg-zinc-800 disabled:opacity-50"
                  >
                    <RefreshCw
                      className={`h-3.5 w-3.5 ${updateState?.checking ? "animate-spin" : ""}`}
                    />
                    Check now
                  </button>
                </div>
              </div>

              {updateState?.error && (
                <div className="rounded-xl border border-rose-500/30 bg-rose-500/10 p-3 text-xs text-rose-200">
                  {updateState.error}
                </div>
              )}

              {updateInfo && (
                <div className="flex flex-col gap-3 rounded-xl border border-sky-500/30 bg-[#111216] p-4">
                  <div className="flex items-start justify-between gap-3">
                    <div>
                      <div className="flex items-center gap-2">
                        <span className="text-sm font-semibold text-zinc-50">
                          {updateInfo.name || updateInfo.tag}
                        </span>
                        {updateInfo.prerelease && (
                          <span className="rounded bg-amber-500/15 px-1.5 py-0.5 text-[10px] font-semibold uppercase text-amber-300">
                            Canary
                          </span>
                        )}
                      </div>
                      <div className="mt-0.5 text-xs text-zinc-500">
                        {updateInfo.publishedAt
                          ? new Date(updateInfo.publishedAt).toLocaleString()
                          : updateInfo.tag}
                        {updateInfo.assetSize > 0 &&
                          ` · ${formatBytes(updateInfo.assetSize)}`}
                      </div>
                    </div>
                    <button
                      type="button"
                      onClick={() => void openUrl(updateInfo.url)}
                      className="flex items-center gap-1 rounded-lg border border-zinc-700 px-2.5 py-1 text-xs text-zinc-200 hover:bg-zinc-800"
                    >
                      <ExternalLink className="h-3.5 w-3.5" /> Release notes
                    </button>
                  </div>
                  {updateInfo.notes && (
                    <p className="max-h-48 overflow-y-auto whitespace-pre-wrap rounded-lg border border-zinc-800/80 bg-[#0b0c0e] p-3 text-xs leading-relaxed text-zinc-300">
                      {updateInfo.notes}
                    </p>
                  )}
                  {!updateInfo.assetUrl ? (
                    <div className="text-xs text-amber-300">
                      This release has no Windows installer attached yet.
                    </div>
                  ) : updateState?.ready ? (
                    <button
                      type="button"
                      disabled={installingUpdate}
                      onClick={() => void handleInstallUpdate()}
                      className="flex items-center justify-center gap-1.5 rounded-lg bg-zinc-100 px-3 py-2 text-xs font-semibold text-zinc-950 transition hover:bg-white disabled:opacity-60"
                    >
                      <RefreshCw className="h-3.5 w-3.5" />
                      {installingUpdate
                        ? "Restarting…"
                        : `Restart to update to ${updateInfo.version}`}
                    </button>
                  ) : updateState?.downloading ? (
                    <div className="flex flex-col gap-2">
                      <div className="flex items-center justify-between text-xs text-zinc-300">
                        <span className="flex items-center gap-1.5">
                          <Loader2 className="h-3.5 w-3.5 animate-spin" />
                          Downloading {updateInfo.assetName ?? "update"}…
                        </span>
                        <span className="font-mono tabular-nums text-zinc-400">
                          {updateProgress && updateProgress.total > 0
                            ? `${updatePct}%`
                            : updateProgress
                              ? formatBytes(updateProgress.downloaded)
                              : ""}
                        </span>
                      </div>
                      <div className="h-1.5 overflow-hidden rounded-full bg-zinc-800">
                        <div
                          className="h-full rounded-full bg-zinc-100 transition-[width] duration-200"
                          style={{
                            width: updateProgress ? `${updatePct}%` : "10%",
                          }}
                        />
                      </div>
                    </div>
                  ) : (
                    <button
                      type="button"
                      onClick={() =>
                        void checkUpdate(settings.updateChannel ?? "stable")
                      }
                      className="flex items-center justify-center gap-1.5 rounded-lg bg-zinc-100 px-3 py-2 text-xs font-semibold text-zinc-950 transition hover:bg-white"
                    >
                      <Download className="h-3.5 w-3.5" />
                      Download update {updateInfo.version}
                    </button>
                  )}
                </div>
              )}

              <div className="rounded-xl border border-zinc-800 bg-[#111216] p-4 text-xs text-zinc-300">
                <div className="mb-1 font-medium text-zinc-100">Credits</div>
                <p className="mb-3 text-zinc-400">
                  YouKnowASR is built and maintained by{" "}
                  <strong className="text-zinc-200">YouKnowMako</strong>.
                </p>
                <div className="flex flex-wrap gap-2">
                  <button
                    type="button"
                    onClick={() =>
                      void openUrl("https://github.com/YouKnowMako/YouKnowASR")
                    }
                    className="flex items-center gap-1.5 rounded-lg border border-zinc-700 bg-zinc-900 px-3 py-1.5 text-xs font-medium text-zinc-100 hover:bg-zinc-800"
                  >
                    YouKnowASR GitHub{" "}
                    <ExternalLink className="h-3.5 w-3.5 text-zinc-400" />
                  </button>
                </div>
              </div>

              <div className="rounded-xl border border-zinc-800 bg-[#111216] p-4 text-xs leading-relaxed text-zinc-400">
                <div className="mb-1 font-medium text-zinc-200">Licenses</div>
                Distributed under <strong>GPL-3.0-or-later</strong>. Speech
                engine powered by TinyASR v10 (GPL-3.0-or-later) with Silero VAD
                (MIT). Full license and third-party attributions are in{" "}
                <code>LICENSE</code> and <code>NOTICE.md</code>.
              </div>
            </div>
          )}
        </div>
      </main>
    </div>
  );
}
