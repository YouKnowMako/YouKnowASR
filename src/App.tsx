import { useCallback, useEffect, useMemo, useRef, useState } from "react";
import { getVersion } from "@tauri-apps/api/app";
import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import { open } from "@tauri-apps/plugin-dialog";
import { openUrl } from "@tauri-apps/plugin-opener";
import {
  BookOpen,
  Check,
  ChevronUp,
  Copy,
  Download,
  ExternalLink,
  FileAudio,
  FolderOpen,
  History,
  Info,
  Languages,
  Loader2,
  Mic,
  Package,
  Pause,
  Play,
  RefreshCw,
  Search,
  Settings,
  ShieldCheck,
  Square,
  Trash2,
  Upload,
  X,
} from "lucide-react";
import YouKnowASRMark from "./components/icons/YouKnowASRMark";
import Select, { type SelectOption } from "./components/Select";
import Tooltip from "./components/Tooltip";
import TimedText from "./components/TimedText";
import HistoryScrubber from "./components/HistoryScrubber";
import CollapsibleText from "./components/CollapsibleText";
import SettingsPanel from "./components/SettingsPanel";
import { Segmented, Toggle } from "./components/Controls";
import { I18nProvider, createTranslator } from "./i18n";
import {
  formatBytes,
  formatLanguages,
  formatTimestamp,
  languageName,
  otherLanguageForPack,
} from "./lib/languages";
import type {
  AppSettings,
  CatalogItemView,
  DownloadProgress,
  FileProgress,
  HistoryEntry,
  HistoryPlaybackEvent,
  PasteOutcome,
  PasteToolReport,
  RecordingRetention,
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

export default function App() {
  const [tab, setTab] = useState<Tab>("dictate");
  const [status, setStatus] = useState<StatusSnapshot | null>(null);
  const [settings, setSettings] = useState<AppSettings | null>(null);
  const settingsRef = useRef<AppSettings | null>(null);
  const saveQueueRef = useRef<Promise<void>>(Promise.resolve());
  const [catalog, setCatalog] = useState<CatalogItemView[]>([]);
  const [devices, setDevices] = useState<string[]>([]);
  const [outputDevices, setOutputDevices] = useState<string[]>([]);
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
  const [appVersion, setAppVersion] = useState("0.4.3");
  const [vocabTerm, setVocabTerm] = useState("");
  const [vocabSounds, setVocabSounds] = useState("");
  const [playingId, setPlayingId] = useState<number | null>(null);
  const [playbackPaused, setPlaybackPaused] = useState(false);
  const [playbackProgress, setPlaybackProgress] = useState<{
    id: number;
    positionMs: number;
    durationMs: number;
  } | null>(null);
  const [updateState, setUpdateState] = useState<UpdateState | null>(null);
  const [installingUpdate, setInstallingUpdate] = useState(false);
  const [dismissedUpdate, setDismissedUpdate] = useState<string | null>(null);

  const translator = useMemo(
    () => createTranslator(settings?.appLanguage ?? "en"),
    [settings?.appLanguage],
  );
  const { t, dir } = translator;

  useEffect(() => {
    document.documentElement.dir = dir;
    document.documentElement.lang = translator.language;
  }, [dir, translator.language]);

  useEffect(() => {
    settingsRef.current = settings;
  }, [settings]);

  const refreshAll = useCallback(async () => {
    const [st, cfg, cat, devs, outDevs, tools, hist, gpus, upd] =
      await Promise.all([
        invoke<StatusSnapshot>("get_status"),
        invoke<AppSettings>("get_settings"),
        invoke<CatalogItemView[]>("list_catalog"),
        invoke<string[]>("list_devices"),
        invoke<string[]>("list_output_devices").catch(() => []),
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
    setOutputDevices(outDevs);
    setPasteTools(tools);
    setHistory(hist);
    setComputeDevices(gpus);
    if (upd) setUpdateState(upd);
  }, []);

  const refreshPasteTools = useCallback(async () => {
    try {
      setPasteTools(await invoke<PasteToolReport>("probe_paste_tools"));
    } catch {
      // keep previous probe result
    }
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
            const { id, playing, paused, positionMs, durationMs } = e.payload;
            if (playing) {
              setPlayingId(id);
              setPlaybackPaused(Boolean(paused));
              setPlaybackProgress({
                id,
                positionMs: positionMs ?? 0,
                durationMs: durationMs ?? 0,
              });
            } else {
              setPlayingId((prev) => (prev === id ? null : prev));
              setPlaybackPaused((prev) => (prev ? false : prev));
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
          if (
            "historyEnabled" in patch ||
            "historyLimit" in patch ||
            "recordingRetentionPeriod" in patch ||
            "keepRecordings" in patch
          ) {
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
        setPlaybackPaused(false);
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
        if (playbackPaused) {
          setPlaybackPaused(false);
          await invoke("play_history_audio", { id: entry.id });
        } else {
          setPlaybackPaused(true);
          await invoke("pause_history_audio", { id: entry.id });
        }
      } else {
        setPlayingId(entry.id);
        setPlaybackPaused(false);
        setPlaybackProgress({
          id: entry.id,
          positionMs: 0,
          durationMs: entry.audioMs ?? 0,
        });
        await invoke("play_history_audio", { id: entry.id, startMs: 0 });
      }
    } catch (err) {
      setPlayingId(null);
      setPlaybackPaused(false);
      setPlaybackProgress(null);
      setNotice(String(err));
    }
  };

  const stopHistoryAudio = async (entry: HistoryEntry) => {
    try {
      await invoke("stop_history_audio");
    } catch (err) {
      setNotice(String(err));
    }
    if (playingId === entry.id) {
      setPlayingId(null);
      setPlaybackPaused(false);
      setPlaybackProgress(null);
    }
  };

  const playHistoryFrom = async (entry: HistoryEntry, positionMs: number) => {
    const position = Math.max(0, Math.round(positionMs));
    setPlayingId(entry.id);
    setPlaybackPaused(false);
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

  const retentionOptions: SelectOption[] = useMemo(
    () => [
      { value: "never", label: t("settings.retentionNever") },
      {
        value: "preserve_limit",
        label: t("settings.retentionPreserveLimit", {
          count: settings?.historyLimit ?? 500,
        }),
      },
      { value: "days3", label: t("settings.retentionDays3") },
      { value: "weeks2", label: t("settings.retentionWeeks2") },
      { value: "months3", label: t("settings.retentionMonths3") },
    ],
    [settings?.historyLimit, t],
  );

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
      const samePack =
        settings.secondaryPackId === settings.activePackId ||
        !settings.secondaryPackId;
      const secondaryClash =
        (settings.secondaryLanguage ?? "").toLowerCase() === value.toLowerCase();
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
  const shortcutMode = settings?.shortcutMode ?? "auto";
  const shortcutLabel = settings?.shortcut || "";
  const shortcutParts = shortcutLabel
    .split("+")
    .map((part) => part.trim())
    .filter(Boolean);
  const cancelKey = settings?.cancelShortcut || "Esc";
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
  const modelReady = Boolean(status?.requiredInstalled && installedPacks.length > 0);

  const navItems: Array<{ id: Tab; label: string; icon: typeof Mic }> = [
    { id: "dictate", label: t("nav.dictate"), icon: Mic },
    { id: "models", label: t("nav.models"), icon: Package },
    { id: "file", label: t("nav.file"), icon: FileAudio },
    { id: "history", label: t("nav.history"), icon: History },
    { id: "vocabulary", label: t("nav.vocabulary"), icon: BookOpen },
    { id: "settings", label: t("nav.settings"), icon: Settings },
    { id: "about", label: t("nav.about"), icon: Info },
  ];

  const statusLabel =
    phase === "idle"
      ? t("common.ready")
      : phase === "loading"
        ? t("common.loadingModel")
        : phase === "listening"
          ? t("common.listening")
          : t("common.transcribing");

  const dictateHint =
    shortcutMode === "hold"
      ? t("dictate.holdHint")
      : shortcutMode === "toggle"
        ? t("dictate.toggleHint")
        : t("dictate.autoHint");

  return (
    <I18nProvider language={settings?.appLanguage ?? "en"}>
      <div
        dir={dir}
        className="flex h-screen w-screen overflow-hidden bg-[#0b0c0e] text-zinc-100"
      >
        <aside className="flex w-56 shrink-0 flex-col border-e border-zinc-800/80 bg-[#0e0f12] p-3">
          <div className="mb-5 flex items-center gap-2.5 px-2 pt-1">
            <YouKnowASRMark width={28} height={28} />
            <div>
              <div className="text-sm font-semibold tracking-tight text-zinc-50">
                YouKnowASR
              </div>
              <div className="text-[11px] text-zinc-500">{t("tagline")}</div>
            </div>
          </div>

          <nav className="flex flex-1 flex-col gap-1">
            {navItems.map(({ id, label, icon: Icon }) => {
              const active = tab === id;
              return (
                <button
                  key={id}
                  onClick={() => setTab(id)}
                  className={`flex items-center gap-2.5 rounded-lg px-3 py-2 text-left text-sm font-medium transition-all duration-200 ${
                    active
                      ? "bg-zinc-800/90 text-white shadow-[inset_0_1px_0_rgba(255,255,255,0.04)]"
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
            className="mt-3 rounded-lg border border-zinc-800/80 bg-[#121318] p-2.5 text-left transition-all duration-200 hover:border-zinc-700"
          >
            <div className="flex items-center justify-between text-[11px] uppercase tracking-wider text-zinc-500">
              <span>{t("sidebar.model")}</span>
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
                  {status?.workerAlive
                    ? t("sidebar.modelLoaded")
                    : t("sidebar.modelNotLoaded")}
                </div>
              </>
            ) : (
              <>
                <div className="mt-1 text-xs font-medium text-zinc-300">
                  {t("sidebar.noModel")}
                </div>
                <div className="mt-0.5 text-[10px] text-zinc-500">
                  {t("sidebar.openModels")}
                </div>
              </>
            )}
          </button>
        </aside>

        <main className="flex min-w-0 flex-1 flex-col overflow-hidden">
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
                  {installingUpdate
                    ? t("about.restarting")
                    : t("about.restartUpdate", {
                        version: updateInfo.version,
                      })}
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
                  {t("models.download")}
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
                className="rounded p-1 text-zinc-400 transition hover:bg-zinc-800 hover:text-white"
              >
                <X className="h-3.5 w-3.5" />
              </button>
            </div>
          )}

          <div className="flex-1 overflow-y-auto p-6">
            <div key={tab} className="yk-tab-enter">
              {tab === "dictate" && (
                <div className="mx-auto flex max-w-2xl flex-col gap-4">
                  <div className="flex flex-wrap items-start justify-between gap-3">
                    <div>
                      <h1 className="text-xl font-semibold tracking-tight">
                        {t("dictate.title")}
                      </h1>
                      <p className="mt-1 text-xs text-zinc-500">
                        {t("dictate.subtitle", {
                          model: "TinyASR v10",
                          language: languageName(settings?.language ?? "en"),
                        })}
                      </p>
                    </div>
                    <div className="flex flex-wrap items-center gap-2">
                      <Select
                        label={t("dictate.languagePack")}
                        value={settings?.activePackId ?? ""}
                        placeholder={t("dictate.selectPack")}
                        options={installedPacks.map((p) => ({
                          value: p.id,
                          label: formatLanguages(p.languages),
                          description: p.displayName,
                        }))}
                        onChange={(value) => selectPrimaryPack(value)}
                      />
                      <Select
                        label={t("dictate.dictationLanguage")}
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
                      <span>{t("dictate.needModel")}</span>
                      <button
                        onClick={() => setTab("models")}
                        className="shrink-0 rounded-md border border-amber-400/30 px-2 py-1 text-[11px] font-medium transition hover:bg-amber-500/15"
                      >
                        {t("dictate.openModels")}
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
                          {statusLabel}
                        </div>
                        <div className="mt-2.5 flex flex-wrap items-center gap-1.5">
                          {shortcutParts.length === 0 ? (
                            <span className="text-sm text-zinc-400">
                              {t("dictate.shortcutNone")}
                            </span>
                          ) : (
                            shortcutParts.map((part, i) => (
                              <span
                                key={`${part}-${i}`}
                                className="flex items-center gap-1.5"
                              >
                                {i > 0 && (
                                  <span className="text-xs text-zinc-600">+</span>
                                )}
                                <kbd className="rounded-lg border border-zinc-700/80 bg-zinc-900/90 px-2.5 py-1 font-mono text-xs font-medium text-zinc-100 shadow-[inset_0_1px_0_rgba(255,255,255,0.06)]">
                                  {part}
                                </kbd>
                              </span>
                            ))
                          )}
                        </div>
                        <p className="mt-2 text-xs text-zinc-500">
                          {dictateHint} · {t("dictate.escCancel", { key: cancelKey })}
                        </p>
                      </div>
                      <div className="flex shrink-0 items-center gap-2">
                        {isBusy ? (
                          <button
                            onClick={() => void handleCancel()}
                            disabled={phase === "finalizing"}
                            className="rounded-lg border border-zinc-700 px-3 py-1.5 text-xs text-zinc-200 transition hover:bg-zinc-800 disabled:opacity-40"
                          >
                            {t("common.cancel")}
                          </button>
                        ) : (
                          <Tooltip
                            text={
                              !modelReady
                                ? t("dictate.needModelTip")
                                : shortcutMode === "hold"
                                  ? t("dictate.holdTip")
                                  : t("dictate.startTip")
                            }
                          >
                            <button
                              onClick={() => void handleStart()}
                              disabled={!modelReady}
                              className="flex items-center gap-1.5 rounded-lg border border-zinc-700 bg-zinc-900 px-3 py-1.5 text-xs font-medium text-zinc-100 transition hover:border-zinc-500 hover:bg-zinc-800 disabled:opacity-40"
                            >
                              <Mic className="h-3.5 w-3.5" /> {t("dictate.start")}
                            </button>
                          </Tooltip>
                        )}
                      </div>
                    </div>

                    {(hasMlEnPair ||
                      canAutoMixSamePack ||
                      settings?.mixedLanguages) && (
                      <div className="mt-4 flex items-center justify-between gap-3 border-t border-zinc-800/70 pt-3">
                        <div className="flex min-w-0 items-center gap-2 text-xs text-zinc-300">
                          <Languages className="h-3.5 w-3.5 shrink-0 text-zinc-500" />
                          <span className="shrink-0">{t("dictate.autoMix")}</span>
                          {settings?.mixedLanguages ? (
                            <span className="flex items-center gap-1">
                              <span className="rounded-md bg-zinc-800 px-1.5 py-0.5 text-[10px] font-semibold uppercase text-zinc-200">
                                {settings.language}
                              </span>
                              <span className="text-zinc-600">⇄</span>
                              <span className="rounded-md bg-zinc-800 px-1.5 py-0.5 text-[10px] font-semibold uppercase text-zinc-200">
                                {resolvedSecondaryLanguage ??
                                  activeOtherLanguage ??
                                  secondaryPack?.languages[0] ??
                                  "—"}
                              </span>
                            </span>
                          ) : (
                            <span className="text-zinc-500">{t("common.off")}</span>
                          )}
                        </div>
                        {settings?.mixedLanguages ? (
                          <button
                            type="button"
                            onClick={() =>
                              void saveSettings({ mixedLanguages: false })
                            }
                            className="rounded-md border border-zinc-700 px-2.5 py-1 text-[11px] font-medium text-zinc-300 transition hover:border-zinc-500 hover:text-white"
                          >
                            {t("dictate.turnOff")}
                          </button>
                        ) : hasMlEnPair && !canAutoMixSamePack ? (
                          <button
                            type="button"
                            onClick={toggleMlEnMix}
                            className="rounded-md border border-zinc-700 px-2.5 py-1 text-[11px] font-medium text-zinc-300 transition hover:border-zinc-500 hover:text-white"
                          >
                            {t("dictate.turnOn")}
                          </button>
                        ) : canAutoMixSamePack ? (
                          <button
                            type="button"
                            onClick={enableAutoMix}
                            className="rounded-md border border-zinc-700 px-2.5 py-1 text-[11px] font-medium text-zinc-300 transition hover:border-zinc-500 hover:text-white"
                          >
                            {t("dictate.turnOn")}
                          </button>
                        ) : null}
                      </div>
                    )}
                  </div>

                  <div className="rounded-xl border border-zinc-800/90 bg-[#111216] p-4">
                    <div className="mb-2 flex items-center justify-between">
                      <span className="text-xs font-medium uppercase tracking-wider text-zinc-500">
                        {isBusy
                          ? t("dictate.livePreview")
                          : t("dictate.lastTranscript")}
                      </span>
                      {!isBusy && finalText && (
                        <Tooltip
                          text={
                            copiedKey === "dictate"
                              ? t("common.copied")
                              : t("dictate.copyTranscript")
                          }
                        >
                          <button
                            onClick={() =>
                              void handleCopyWithKey(finalText, "dictate")
                            }
                            className="flex items-center gap-1 rounded-md border border-zinc-700 px-2 py-1 text-xs text-zinc-200 transition hover:bg-zinc-800"
                          >
                            {copiedKey === "dictate" ? (
                              <Check className="h-3.5 w-3.5 text-emerald-400" />
                            ) : (
                              <Copy className="h-3.5 w-3.5" />
                            )}
                            {copiedKey === "dictate"
                              ? t("common.copied")
                              : t("common.copy")}
                          </button>
                        </Tooltip>
                      )}
                    </div>
                    <div className="min-h-[84px] whitespace-pre-wrap text-sm leading-relaxed text-zinc-100">
                      {isBusy ? (
                        <>
                          <span>{partial.committed}</span>
                          <span className="text-zinc-400">
                            {partial.tentative}
                          </span>
                          {!partial.committed && !partial.tentative && (
                            <span className="text-zinc-600">
                              {t("dictate.speakPlaceholder")}
                            </span>
                          )}
                        </>
                      ) : finalText ? (
                        finalText
                      ) : (
                        <span className="text-zinc-600">
                          {t("dictate.finalPlaceholder")}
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
                        {t("models.title")}
                      </h1>
                      <p className="text-xs text-zinc-400">
                        {t("models.subtitle", {
                          count: catalog.filter((c) => c.kind === "pack").length,
                        })}
                      </p>
                    </div>
                    <button
                      onClick={() => void invoke("open_models_dir")}
                      className="flex items-center gap-1.5 rounded-lg border border-zinc-800 bg-[#131418] px-3 py-1.5 text-xs text-zinc-300 transition hover:bg-zinc-800"
                    >
                      <FolderOpen className="h-3.5 w-3.5" />{" "}
                      {t("models.openFolder")}
                    </button>
                  </div>

                  <div className="relative">
                    <Search className="absolute left-3 top-2.5 h-4 w-4 text-zinc-500" />
                    <input
                      value={modelSearch}
                      onChange={(e) => setModelSearch(e.target.value)}
                      placeholder={t("models.searchPlaceholder")}
                      className="w-full rounded-lg border border-zinc-800 bg-[#111216] py-2 pl-9 pr-3 text-sm text-zinc-100 outline-none placeholder:text-zinc-600 focus:border-zinc-600"
                    />
                  </div>

                  <div className="flex flex-col gap-2">
                    {filteredCatalog.map((item) => {
                      const dl = downloads[item.id];
                      const starting =
                        Boolean(downloadStarting[item.id]) && !dl;
                      const pct =
                        dl && dl.total > 0
                          ? Math.min(
                              100,
                              Math.round((dl.downloaded / dl.total) * 100),
                            )
                          : 0;
                      const isActive =
                        item.kind === "pack" &&
                        settings?.activePackId === item.id;
                      const kindLabel =
                        item.kind === "required"
                          ? t("models.kindRequired")
                          : item.kind === "optional"
                            ? t("models.kindOptional")
                            : t("models.kindPack");
                      return (
                        <div
                          key={item.id}
                          className="flex flex-col gap-2 rounded-xl border border-zinc-800/80 bg-[#111216] p-3.5 transition hover:border-zinc-700/80"
                        >
                          <div className="flex items-center justify-between gap-3">
                            <div className="min-w-0">
                              <div className="flex items-center gap-2">
                                <span className="truncate text-sm font-medium text-zinc-100">
                                  {item.displayName}
                                </span>
                                <span className="rounded bg-zinc-800 px-1.5 py-0.5 text-[10px] uppercase text-zinc-400">
                                  {kindLabel}
                                </span>
                                {item.installed && (
                                  <span className="rounded bg-emerald-500/15 px-1.5 py-0.5 text-[10px] text-emerald-300">
                                    {t("models.installed")}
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
                                    void invoke("cancel_download", {
                                      id: item.id,
                                    })
                                  }
                                  className="rounded-lg border border-zinc-700 px-2.5 py-1 text-xs text-zinc-300 transition hover:bg-zinc-800"
                                >
                                  {t("common.cancel")} ({pct}%)
                                </button>
                              ) : item.installed ? (
                                <>
                                  {item.kind === "pack" && (
                                    <button
                                      onClick={() => selectPrimaryPack(item.id)}
                                      className={`rounded-lg px-2.5 py-1 text-xs font-medium transition ${
                                        isActive
                                          ? "bg-zinc-100 text-zinc-950"
                                          : "border border-zinc-700 text-zinc-200 hover:bg-zinc-800"
                                      }`}
                                    >
                                      {isActive
                                        ? t("models.active")
                                        : t("models.use")}
                                    </button>
                                  )}
                                  <Tooltip text={t("models.deleteTip")}>
                                    <button
                                      onClick={() => void handleDelete(item.id)}
                                      className="rounded-lg border border-zinc-800 p-1.5 text-zinc-400 transition hover:border-red-500/40 hover:text-red-300"
                                    >
                                      <Trash2 className="h-3.5 w-3.5" />
                                    </button>
                                  </Tooltip>
                                </>
                              ) : (
                                <>
                                  <Tooltip text={t("models.importTip")}>
                                    <button
                                      onClick={() => void handleImport(item.id)}
                                      disabled={starting}
                                      className="flex items-center gap-1 rounded-lg border border-zinc-800 px-2.5 py-1 text-xs text-zinc-300 transition hover:bg-zinc-800 disabled:opacity-40"
                                    >
                                      <Upload className="h-3.5 w-3.5" />{" "}
                                      {t("models.import")}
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
                                    {starting
                                      ? t("models.starting")
                                      : t("models.download")}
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
                              style={{
                                width: dl
                                  ? `${pct}%`
                                  : starting
                                    ? "12%"
                                    : "0%",
                              }}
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
                      {t("file.title")}
                    </h1>
                    <p className="text-xs text-zinc-400">{t("file.subtitle")}</p>
                  </div>
                  <div className="flex items-center gap-3 rounded-xl border border-zinc-800 bg-[#111216] p-4">
                    <button
                      onClick={() => void handlePickAudio()}
                      className="rounded-lg border border-zinc-700 px-3 py-1.5 text-xs text-zinc-200 transition hover:bg-zinc-800"
                    >
                      {t("file.choose")}
                    </button>
                    <span className="min-w-0 flex-1 truncate text-xs text-zinc-400">
                      {filePath ?? t("file.noFile")}
                    </span>
                    {fileProgress && !fileProgress.done ? (
                      <button
                        onClick={() => void invoke("cancel_file_job")}
                        className="rounded-lg border border-zinc-700 px-3 py-1.5 text-xs text-zinc-200 transition hover:bg-zinc-800"
                      >
                        {t("common.cancel")}
                      </button>
                    ) : (
                      <button
                        onClick={() => void handleTranscribeFile()}
                        disabled={!filePath}
                        className="rounded-lg bg-zinc-100 px-3.5 py-1.5 text-xs font-medium text-zinc-950 transition hover:bg-white disabled:opacity-40"
                      >
                        {t("file.transcribe")}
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
                          {t("file.result")}
                        </span>
                        <Tooltip
                          text={
                            copiedKey === "file"
                              ? t("common.copied")
                              : t("file.copyResult")
                          }
                        >
                          <button
                            onClick={() =>
                              void handleCopyWithKey(
                                fileProgress.text!,
                                "file",
                              )
                            }
                            className="flex items-center gap-1 rounded border border-zinc-700 px-2 py-1 text-xs text-zinc-200 transition hover:bg-zinc-800"
                          >
                            {copiedKey === "file" ? (
                              <Check className="h-3.5 w-3.5 text-emerald-400" />
                            ) : (
                              <Copy className="h-3.5 w-3.5" />
                            )}
                            {copiedKey === "file"
                              ? t("common.copied")
                              : t("common.copy")}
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
                        {t("history.title")}
                      </h1>
                      <p className="text-xs text-zinc-400">
                        {t("history.subtitle")}
                      </p>
                    </div>
                    <div className="flex flex-wrap items-center gap-3">
                      <div className="flex items-center gap-2 text-xs text-zinc-300">
                        <Toggle
                          label={t("history.enable")}
                          checked={settings?.historyEnabled ?? false}
                          onChange={(next) =>
                            void saveSettings({ historyEnabled: next })
                          }
                        />
                        {t("history.enable")}
                      </div>
                      <div className="flex items-center gap-2 text-xs text-zinc-300">
                        <Toggle
                          label={t("history.keepRecordings")}
                          checked={settings?.keepRecordings ?? true}
                          onChange={(next) =>
                            void saveSettings({ keepRecordings: next })
                          }
                        />
                        {t("history.keepRecordings")}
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
                            setPlaybackPaused(false);
                            setPlaybackProgress(null);
                            await invoke("clear_history");
                            setHistory([]);
                          }}
                          className="rounded-lg border border-zinc-700 px-2.5 py-1 text-xs text-zinc-300 transition hover:bg-zinc-800"
                        >
                          {t("history.clearAll")}
                        </button>
                      )}
                    </div>
                  </div>

                  <div className="flex items-center justify-between gap-4 rounded-xl border border-zinc-800 bg-[#111216] px-4 py-3">
                    <div>
                      <div className="text-sm font-medium">
                        {t("history.keepFor")}
                      </div>
                      <div className="text-xs text-zinc-500">
                        {t("history.keepForDesc")}
                      </div>
                    </div>
                    <Select
                      label={t("settings.autoDelete")}
                      value={settings?.recordingRetentionPeriod ?? "preserve_limit"}
                      options={retentionOptions}
                      onChange={(value) =>
                        void saveSettings({
                          recordingRetentionPeriod: value as RecordingRetention,
                        })
                      }
                    />
                  </div>

                  {!settings?.historyEnabled ? (
                    <div className="rounded-xl border border-zinc-800 bg-[#111216] p-6 text-center text-xs text-zinc-400">
                      {t("history.disabled")}
                    </div>
                  ) : history.length === 0 ? (
                    <div className="rounded-xl border border-zinc-800 bg-[#111216] p-6 text-center text-xs text-zinc-500">
                      {t("history.empty")}
                    </div>
                  ) : (
                    <div className="flex flex-col gap-2.5">
                      {history.map((entry) => {
                        const expanded = expandedHistory === entry.id;
                        const long =
                          entry.text.length > 180 ||
                          entry.text.split("\n").length > 3 ||
                          (entry.words?.length ?? 0) > 28;
                        const copyKey = `history-${entry.id}`;
                        const playing = playingId === entry.id;
                        const paused = playing && playbackPaused;
                        const progress =
                          playbackProgress?.id === entry.id
                            ? playbackProgress
                            : null;
                        const audioDuration =
                          progress?.durationMs || entry.audioMs || 0;
                        const audioPosition = playing
                          ? progress?.positionMs ?? 0
                          : 0;
                        const timed = Boolean(
                          entry.words && entry.words.length > 0,
                        );
                        const content = timed ? (
                          <TimedText
                            words={entry.words!}
                            fallbackText={entry.text}
                            onSeek={(ms) => void seekHistoryTo(entry, ms)}
                            activeMs={playing ? audioPosition : null}
                          />
                        ) : (
                          <p className="whitespace-pre-wrap break-words text-sm leading-relaxed text-zinc-100">
                            {entry.text}
                          </p>
                        );
                        return (
                          <div
                            key={entry.id}
                            className="rounded-xl border border-zinc-800/80 bg-[#111216] p-3.5 transition hover:border-zinc-700/80"
                          >
                            <div className="mb-2 flex items-center justify-between gap-2">
                              <div className="flex min-w-0 items-center gap-2 text-[11px] text-zinc-500">
                                {entry.audioFile && (
                                  <Tooltip
                                    text={
                                      playing && !paused
                                        ? t("history.pause")
                                        : playing && paused
                                          ? t("history.resume")
                                          : t("history.play")
                                    }
                                  >
                                    <button
                                      type="button"
                                      onClick={() =>
                                        void toggleHistoryAudio(entry)
                                      }
                                      className={`flex h-6 w-6 shrink-0 items-center justify-center rounded-full border transition-all duration-200 ${
                                        playing
                                          ? "border-zinc-500 bg-zinc-800 text-zinc-100 shadow-[0_0_0_2px_rgba(255,255,255,0.06)]"
                                          : "border-zinc-700 text-zinc-200 hover:border-zinc-500 hover:bg-zinc-800"
                                      }`}
                                    >
                                      {playing && !paused ? (
                                        <Pause className="h-3 w-3" />
                                      ) : (
                                        <Play className="h-3 w-3" />
                                      )}
                                    </button>
                                  </Tooltip>
                                )}
                                {playing && (
                                  <Tooltip text={t("history.stop")}>
                                    <button
                                      type="button"
                                      onClick={() => void stopHistoryAudio(entry)}
                                      className="flex h-6 w-6 shrink-0 items-center justify-center rounded-full border border-zinc-800 text-zinc-400 transition hover:border-zinc-600 hover:text-zinc-100"
                                    >
                                      <Square className="h-2.5 w-2.5" />
                                    </button>
                                  </Tooltip>
                                )}
                                <span className="truncate">
                                  <span className="text-zinc-300">
                                    {formatTimestamp(entry.timestampMs)}
                                  </span>{" "}
                                  · {languageName(entry.language)} ·{" "}
                                  {entry.source}
                                  {entry.audioMs
                                    ? ` · ${Math.round(entry.audioMs / 1000)}s ${t("history.voice")}`
                                    : ""}
                                </span>
                              </div>
                              <div className="flex shrink-0 items-center gap-1">
                                <Tooltip
                                  text={
                                    copiedKey === copyKey
                                      ? t("common.copied")
                                      : t("history.copyTranscript")
                                  }
                                >
                                  <button
                                    type="button"
                                    onClick={() =>
                                      void handleCopyWithKey(entry.text, copyKey)
                                    }
                                    className={`flex h-7 items-center gap-1 rounded-md border px-2 text-[11px] transition ${
                                      copiedKey === copyKey
                                        ? "border-emerald-500/40 bg-emerald-500/10 text-emerald-300"
                                        : "border-zinc-800 text-zinc-400 hover:border-zinc-600 hover:text-zinc-100"
                                    }`}
                                  >
                                    {copiedKey === copyKey ? (
                                      <>
                                        <Check className="h-3 w-3" />{" "}
                                        {t("common.copied")}
                                      </>
                                    ) : (
                                      <>
                                        <Copy className="h-3 w-3" />{" "}
                                        {t("common.copy")}
                                      </>
                                    )}
                                  </button>
                                </Tooltip>
                                <Tooltip text={t("history.delete")}>
                                  <button
                                    type="button"
                                    onClick={() =>
                                      void handleDeleteHistory(entry.id)
                                    }
                                    className="flex h-7 w-7 items-center justify-center rounded-md border border-zinc-800 text-zinc-400 transition hover:border-red-500/40 hover:text-red-300"
                                  >
                                    <Trash2 className="h-3 w-3" />
                                  </button>
                                </Tooltip>
                              </div>
                            </div>
                            {long ? (
                              <CollapsibleText
                                expanded={expanded}
                                collapsedHeight={68}
                              >
                                {content}
                              </CollapsibleText>
                            ) : (
                              content
                            )}
                            {entry.audioFile && audioDuration > 0 && (
                              <HistoryScrubber
                                durationMs={audioDuration}
                                positionMs={audioPosition}
                                playing={playing && !paused}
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
                                <ChevronUp
                                  className={`h-3 w-3 transition-transform duration-200 ${
                                    expanded ? "" : "rotate-180"
                                  }`}
                                />
                                {expanded
                                  ? t("common.showLess")
                                  : t("common.showMore")}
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
                      {t("vocab.title")}
                    </h1>
                    <p className="text-xs text-zinc-400">
                      {t("vocab.subtitle")}
                    </p>
                  </div>

                  <div className="flex flex-col gap-3 rounded-xl border border-zinc-800 bg-[#111216] p-4">
                    <div className="grid items-end gap-3 sm:grid-cols-[1fr_1.4fr_auto]">
                      <label className="flex flex-col gap-1.5 text-[11px] font-medium text-zinc-400">
                        <span>{t("vocab.spellAs")}</span>
                        <input
                          value={vocabTerm}
                          onChange={(e) => setVocabTerm(e.target.value)}
                          onKeyDown={(e) => {
                            if (e.key === "Enter") void addVocabularyEntry();
                          }}
                          placeholder={t("vocab.spellPlaceholder")}
                          className="rounded-lg border border-zinc-800 bg-[#0b0c0e] px-3 py-2 text-sm text-zinc-100 outline-none placeholder:text-zinc-600 focus:border-zinc-600"
                        />
                      </label>
                      <label className="flex flex-col gap-1.5 text-[11px] font-medium text-zinc-400">
                        <span>{t("vocab.misheardAs")}</span>
                        <input
                          value={vocabSounds}
                          onChange={(e) => setVocabSounds(e.target.value)}
                          onKeyDown={(e) => {
                            if (e.key === "Enter") void addVocabularyEntry();
                          }}
                          placeholder={t("vocab.misheardPlaceholder")}
                          className="rounded-lg border border-zinc-800 bg-[#0b0c0e] px-3 py-2 text-sm text-zinc-100 outline-none placeholder:text-zinc-600 focus:border-zinc-600"
                        />
                      </label>
                      <button
                        type="button"
                        onClick={() => void addVocabularyEntry()}
                        disabled={!vocabTerm.trim()}
                        className="rounded-lg bg-zinc-100 px-4 py-2 text-xs font-semibold text-zinc-950 transition hover:bg-white disabled:opacity-40"
                      >
                        {t("vocab.addTerm")}
                      </button>
                    </div>
                  </div>

                  {(settings.vocabulary ?? []).length === 0 ? (
                    <div className="rounded-xl border border-zinc-800 bg-[#111216] p-6 text-center text-xs text-zinc-500">
                      {t("vocab.empty")}
                    </div>
                  ) : (
                    <div className="flex flex-col gap-2">
                      {(settings.vocabulary ?? []).map((entry) => (
                        <div
                          key={entry.term}
                          className="flex items-center justify-between gap-3 rounded-xl border border-zinc-800 bg-[#111216] p-3.5 transition hover:border-zinc-700/80"
                        >
                          <div className="min-w-0">
                            <div className="text-sm font-medium text-zinc-100">
                              {entry.term}
                            </div>
                            <div className="mt-1 flex flex-wrap gap-1.5">
                              {(entry.soundsLike ?? []).length === 0 ? (
                                <span className="text-[11px] text-zinc-500">
                                  {t("vocab.noSpellings")}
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
                          <Tooltip text={t("vocab.remove")}>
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
                <SettingsPanel
                  settings={settings}
                  status={status}
                  devices={devices}
                  outputDevices={outputDevices}
                  pasteTools={pasteTools}
                  installedPacks={installedPacks}
                  computeDevices={computeDevices}
                  saveSettings={saveSettings}
                  setNotice={setNotice}
                  refreshPasteTools={refreshPasteTools}
                />
              )}

              {tab === "about" && settings && (
                <div className="mx-auto flex max-w-2xl flex-col gap-4">
                  <div className="flex items-center gap-3">
                    <YouKnowASRMark width={48} height={48} />
                    <div>
                      <h1 className="text-xl font-semibold tracking-tight">
                        {t("about.title", { version: appVersion })}
                      </h1>
                    </div>
                  </div>

                  <div className="flex items-center gap-2 px-1 text-xs text-zinc-400">
                    <ShieldCheck className="h-3.5 w-3.5 shrink-0 text-emerald-400" />
                    {t("about.privacy")}
                  </div>

                  <div className="grid gap-3 rounded-xl border border-zinc-800 bg-[#111216] p-4 text-sm">
                    <div className="flex items-center justify-between gap-4">
                      <div>
                        <div className="text-sm font-medium">
                          {t("about.updateChannel")}
                        </div>
                        <div className="text-xs text-zinc-500">
                          {t("about.updateChannelDesc")}
                        </div>
                      </div>
                      <Segmented<UpdateChannel>
                        label={t("about.updateChannel")}
                        value={settings.updateChannel ?? "stable"}
                        options={[
                          { value: "stable", label: t("about.stable") },
                          { value: "canary", label: t("about.canary") },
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
                        <div className="text-sm font-medium">
                          {t("about.autoCheck")}
                        </div>
                        <div className="text-xs text-zinc-500">
                          {t("about.autoCheckDesc")}
                        </div>
                      </div>
                      <Toggle
                        label={t("about.autoCheck")}
                        checked={settings.autoUpdateCheck ?? true}
                        onChange={(autoUpdateCheck) =>
                          void saveSettings({ autoUpdateCheck })
                        }
                      />
                    </div>
                    <div className="flex items-center justify-between gap-4 border-t border-zinc-800/70 pt-3">
                      <div className="text-xs text-zinc-400">
                        {updateState?.checking
                          ? t("about.checking")
                          : updateState?.lastCheckedMs &&
                              !updateInfo &&
                              !updateState?.error
                            ? t("about.latest", {
                                channel:
                                  updateState.channel ||
                                  settings.updateChannel ||
                                  "stable",
                              })
                            : t("about.updatesDownload")}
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
                        {t("about.checkNow")}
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
                                {t("about.canary")}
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
                          className="flex items-center gap-1 rounded-lg border border-zinc-700 px-2.5 py-1 text-xs text-zinc-200 transition hover:bg-zinc-800"
                        >
                          <ExternalLink className="h-3.5 w-3.5" />{" "}
                          {t("about.releaseNotes")}
                        </button>
                      </div>
                      {updateInfo.notes && (
                        <p className="max-h-48 overflow-y-auto whitespace-pre-wrap rounded-lg border border-zinc-800/80 bg-[#0b0c0e] p-3 text-xs leading-relaxed text-zinc-300">
                          {updateInfo.notes}
                        </p>
                      )}
                      {!updateInfo.assetUrl ? (
                        <div className="text-xs text-amber-300">
                          {t("about.noInstaller")}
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
                            ? t("about.restarting")
                            : t("about.restartUpdate", {
                                version: updateInfo.version,
                              })}
                        </button>
                      ) : updateState?.downloading ? (
                        <div className="flex flex-col gap-2">
                          <div className="flex items-center justify-between text-xs text-zinc-300">
                            <span className="flex items-center gap-1.5">
                              <Loader2 className="h-3.5 w-3.5 animate-spin" />
                              {t("models.download")} {updateInfo.assetName ?? "update"}…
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
                          {t("about.downloadUpdate", {
                            version: updateInfo.version,
                          })}
                        </button>
                      )}
                    </div>
                  )}

                  <div className="rounded-xl border border-zinc-800 bg-[#111216] p-4 text-xs text-zinc-300">
                    <div className="mb-1 font-medium text-zinc-100">
                      {t("about.credits")}
                    </div>
                    <p className="mb-3 text-zinc-400">
                      {t("about.builtBy", { author: "YouKnowMako" })}
                    </p>
                    <div className="flex flex-wrap gap-2">
                      <button
                        type="button"
                        onClick={() =>
                          void openUrl(
                            "https://github.com/YouKnowMako/YouKnowASR",
                          )
                        }
                        className="flex items-center gap-1.5 rounded-lg border border-zinc-700 bg-zinc-900 px-3 py-1.5 text-xs font-medium text-zinc-100 transition hover:bg-zinc-800"
                      >
                        {t("about.github")}{" "}
                        <ExternalLink className="h-3.5 w-3.5 text-zinc-400" />
                      </button>
                    </div>
                  </div>
                </div>
              )}
            </div>
          </div>
        </main>
      </div>
    </I18nProvider>
  );
}
