import { useEffect, useMemo, useState, type ReactNode } from "react";
import { invoke } from "@tauri-apps/api/core";
import { Cpu, Languages } from "lucide-react";
import Select, { type SelectOption } from "./Select";
import { Segmented, Toggle } from "./Controls";
import ShortcutRecorder from "./ShortcutRecorder";
import OverlayPicker from "./OverlayPicker";
import Tooltip from "./Tooltip";
import { APP_LANGUAGES, useT } from "../i18n";
import { formatLanguages, languageName, otherLanguageForPack } from "../lib/languages";
import type {
  AppSettings,
  AutoSubmitKey,
  CatalogItemView,
  ClipboardHandling,
  KeyboardImplementation,
  ModelUnloadTimeout,
  OverlayPosition,
  PasteMethod,
  PasteToolReport,
  RecordingRetention,
  ShortcutMode,
  SoundTheme,
  StatusSnapshot,
} from "../types";

interface SettingsPanelProps {
  settings: AppSettings;
  status: StatusSnapshot | null;
  devices: string[];
  outputDevices: string[];
  pasteTools: PasteToolReport | null;
  installedPacks: CatalogItemView[];
  computeDevices: string[];
  saveSettings: (patch: Partial<AppSettings>) => Promise<void>;
  setNotice: (notice: string | null) => void;
  refreshPasteTools: () => Promise<void>;
}

function Section({
  title,
  description,
  children,
}: {
  title: string;
  description?: string;
  children: ReactNode;
}) {
  return (
    <section className="yk-section rounded-2xl border border-zinc-800/90 bg-[#111216] p-4 text-sm">
      <div className="mb-3">
        <div className="text-sm font-semibold text-zinc-100">{title}</div>
        {description && (
          <div className="mt-0.5 text-xs text-zinc-500">{description}</div>
        )}
      </div>
      <div className="flex flex-col divide-y divide-zinc-800/70">{children}</div>
    </section>
  );
}

function Row({
  title,
  description,
  children,
  className = "",
}: {
  title: string;
  description?: string;
  children: ReactNode;
  className?: string;
}) {
  return (
    <div className={`flex items-center justify-between gap-4 py-3 first:pt-0 last:pb-0 ${className}`}>
      <div className="min-w-0">
        <div className="font-medium text-zinc-100">{title}</div>
        {description && (
          <div className="mt-0.5 text-xs leading-relaxed text-zinc-500">
            {description}
          </div>
        )}
      </div>
      <div className="shrink-0">{children}</div>
    </div>
  );
}

export default function SettingsPanel({
  settings,
  status,
  devices,
  outputDevices,
  pasteTools,
  installedPacks,
  computeDevices,
  saveSettings,
  setNotice,
  refreshPasteTools,
}: SettingsPanelProps) {
  const { t } = useT();
  const [fillerDraft, setFillerDraft] = useState(
    (settings.customFillerWords ?? []).join(", "),
  );

  useEffect(() => {
    setFillerDraft((settings.customFillerWords ?? []).join(", "));
  }, [settings.customFillerWords]);

  const pasteMethodOptions = useMemo<SelectOption[]>(
    () => [
      {
        value: "ctrl_v",
        label: t("settings.pasteCtrlV"),
        description: t("settings.pasteCtrlVDesc"),
      },
      {
        value: "ctrl_shift_v",
        label: t("settings.pasteCtrlShiftV"),
        description: t("settings.pasteCtrlShiftVDesc"),
      },
      {
        value: "shift_insert",
        label: t("settings.pasteShiftInsert"),
        description: t("settings.pasteShiftInsertDesc"),
      },
      {
        value: "none",
        label: t("settings.pasteNone"),
        description: t("settings.pasteNoneDesc"),
      },
    ],
    [t],
  );

  const soundThemeOptions: SelectOption[] = [
    {
      value: "builtin",
      label: "YouKnowASR chimes",
      description: "Original soft synthesized start, stop, and cancel tones",
    },
    {
      value: "handy_marimba",
      label: "Handy — Marimba",
      description: "Warm marimba start and stop cues",
    },
    {
      value: "handy_pop",
      label: "Handy — Pop",
      description: "Crisp pop start and stop cues",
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
      description: "Minimal click start, stop, and cancel cues",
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
      value: "never",
      label: t("settings.retentionNever"),
    },
    {
      value: "preserve_limit",
      label: t("settings.retentionPreserveLimit", {
        count: settings.historyLimit,
      }),
    },
    {
      value: "days3",
      label: t("settings.retentionDays3"),
    },
    {
      value: "weeks2",
      label: t("settings.retentionWeeks2"),
    },
    {
      value: "months3",
      label: t("settings.retentionMonths3"),
    },
  ];

  const unloadOptions: SelectOption[] = [
    { value: "never", label: t("settings.unloadNever") },
    { value: "immediately", label: t("settings.unloadImmediately") },
    { value: "min1", label: t("settings.unloadMin1") },
    { value: "min2", label: t("settings.unloadMin2") },
    { value: "min5", label: t("settings.unloadMin5") },
    { value: "min10", label: t("settings.unloadMin10") },
    { value: "min15", label: t("settings.unloadMin15") },
    { value: "hour1", label: t("settings.unloadHour1") },
  ];

  const outputDeviceOptions: SelectOption[] = [
    {
      value: "",
      label: t("settings.systemDefault"),
      description: t("settings.systemDefaultDesc"),
    },
    ...outputDevices.map((device) => ({ value: device, label: device })),
  ];
  if (
    settings.selectedOutputDevice &&
    !outputDevices.includes(settings.selectedOutputDevice)
  ) {
    outputDeviceOptions.push({
      value: settings.selectedOutputDevice,
      label: settings.selectedOutputDevice,
    });
  }

  const activePack = installedPacks.find(
    (pack) => pack.id === settings.activePackId,
  );
  const secondaryPack = installedPacks.find(
    (pack) => pack.id === settings.secondaryPackId,
  );
  const activeOtherLanguage = otherLanguageForPack(
    activePack,
    settings.language ?? "en",
  );
  const resolvedSecondaryLanguage = (() => {
    const primary = (settings.language ?? "").toLowerCase();
    if (
      settings.secondaryLanguage &&
      settings.secondaryLanguage.toLowerCase() !== primary
    ) {
      return settings.secondaryLanguage;
    }
    if (secondaryPack) {
      const other = otherLanguageForPack(secondaryPack, settings.language ?? "en");
      if (other) return other;
    }
    return settings.secondaryLanguage ?? null;
  })();
  const hasMlEnPair = useMemo(() => {
    const hasMl = installedPacks.some(
      (pack) => pack.id === "ta-te-kn-ml" && pack.languages.includes("ml"),
    );
    const hasEn = installedPacks.some(
      (pack) => pack.id === "en-ru-uk" && pack.languages.includes("en"),
    );
    return hasMl && hasEn;
  }, [installedPacks]);
  const isMlEnMixed = Boolean(
    settings.mixedLanguages &&
      ((settings.language === "ml" && settings.secondaryLanguage === "en") ||
        (settings.language === "en" && settings.secondaryLanguage === "ml")),
  );
  const enableAutoMix = () => {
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
    const fallbackPack = installedPacks.find((pack) => {
      if (pack.id === settings.activePackId) return false;
      return Boolean(otherLanguageForPack(pack, primary));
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
  const toggleMlEnMix = () => {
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
  const selectSecondaryPack = (value: string) => {
    const pack = installedPacks.find((item) => item.id === value);
    const primary = settings.language ?? "en";
    const other = pack
      ? otherLanguageForPack(pack, primary) ?? pack.languages[0] ?? null
      : null;
    void saveSettings({ secondaryPackId: value || null, secondaryLanguage: other });
  };

  const modeDescriptionKey =
    settings.shortcutMode === "auto"
      ? "hold_or_toggle"
      : settings.shortcutMode === "hold"
        ? "push_to_talk"
        : "toggle";

  const commitCustomFillers = () => {
    const list = fillerDraft
      .split(",")
      .map((part) => part.trim())
      .filter(Boolean);
    void saveSettings({ customFillerWords: list.length ? list : null });
  };

  return (
    <div className="mx-auto flex max-w-2xl flex-col gap-4">
      <h1 className="text-xl font-semibold tracking-tight">
        {t("settings.title")}
      </h1>

      <Section
        title={t("settings.sectionGeneral")}
        description={t("settings.generalDesc")}
      >
        <Row
          title={t("settings.general.shortcut.bindings.transcribe.name")}
          description={t("settings.general.shortcut.bindings.transcribe.description")}
        >
          <div className="flex flex-col items-end gap-1.5">
            <ShortcutRecorder
              value={settings.shortcut}
              onSave={async (shortcut) => {
                await saveSettings({ shortcut });
              }}
            />
            {status?.shortcutActive && (
              <span className="rounded-full bg-emerald-500/15 px-2 py-0.5 text-[10px] font-medium text-emerald-300">
                {t("settings.shortcutActive")}
              </span>
            )}
            {status?.shortcutError && (
              <div className="max-w-[280px] text-right text-xs text-amber-300" role="alert">
                {status.shortcutError}
              </div>
            )}
          </div>
        </Row>

        <Row
          title={t("settings.cancelShortcut")}
          description={`${t("settings.cancelShortcutDesc")} ${t("settings.cancelShortcutLinux")}`}
        >
          <ShortcutRecorder
            value={settings.cancelShortcut}
            allowEscape
            onSave={async (cancelShortcut) => {
              await saveSettings({ cancelShortcut });
            }}
          />
        </Row>

        {pasteTools?.sessionType === "wayland" &&
          !pasteTools.kdeAutoShortcut && (
            <div className="flex flex-wrap items-center gap-2 py-3 text-[11px] text-zinc-400">
              <span>
                {t("settings.waylandHint")}{" "}
                <code className="rounded bg-zinc-800 px-1 py-0.5 text-zinc-200">
                  youknowasr --toggle-dictation
                </code>
              </span>
              <button
                type="button"
                onClick={async () => {
                  try {
                    const path = await invoke<string>("install_wayland_toggle_entry");
                    setNotice(t("settings.waylandAdded", { path }));
                  } catch (err) {
                    setNotice(String(err));
                  }
                }}
                className="rounded border border-zinc-700 px-2 py-0.5 text-[10px] text-zinc-200 transition hover:bg-zinc-800"
              >
                {t("settings.addLauncher")}
              </button>
            </div>
          )}

        <Row
          title={t("settings.general.shortcutActivation.title")}
          description={t(
            `settings.general.shortcutActivation.descriptions.${modeDescriptionKey}`,
          )}
        >
          <Segmented<ShortcutMode>
            label={t("settings.general.shortcutActivation.title")}
            value={settings.shortcutMode}
            options={[
              {
                value: "auto",
                label: t("settings.general.shortcutActivation.options.holdOrToggle"),
              },
              {
                value: "hold",
                label: t("settings.general.shortcutActivation.options.pushToTalk"),
              },
              {
                value: "toggle",
                label: t("settings.general.shortcutActivation.options.toggle"),
              },
            ]}
            onChange={(shortcutMode) => void saveSettings({ shortcutMode })}
          />
        </Row>

        {settings.shortcutMode === "auto" && (
          <Row
            title={t("settings.holdThreshold")}
            description={t("settings.holdThresholdDesc")}
          >
            <div className="flex items-center gap-2">
              <input
                type="range"
                min={50}
                max={1000}
                step={10}
                value={settings.holdThresholdMs}
                onChange={(event) =>
                  void saveSettings({
                    holdThresholdMs: Number(event.target.value),
                  })
                }
                className="w-32 accent-zinc-100"
                aria-label={t("settings.holdThreshold")}
              />
              <span className="w-14 text-right font-mono text-xs tabular-nums text-zinc-300">
                {settings.holdThresholdMs} {t("settings.ms")}
              </span>
            </div>
          </Row>
        )}

        <Row
          title={t("settings.language")}
          description={t("settings.languageDesc")}
        >
          <Select
            label={t("settings.language")}
            className="max-w-[240px]"
            value={settings.appLanguage}
            options={APP_LANGUAGES.map((language) => ({
              value: language.code,
              label: language.nativeName,
              description: language.name,
            }))}
            onChange={(appLanguage) => void saveSettings({ appLanguage })}
          />
        </Row>
      </Section>

      <Section title={t("settings.sectionSound")} description={t("settings.soundDesc")}>
        <Row
          title={t("settings.microphone")}
          description={t("settings.microphoneDesc")}
        >
          <Select
            label={t("settings.microphone")}
            className="max-w-[260px]"
            value={settings.inputDevice ?? ""}
            options={[
              {
                value: "",
                label: t("settings.systemDefault"),
                description: t("settings.systemDefaultDesc"),
              },
              ...devices.map((device) => ({ value: device, label: device })),
            ]}
            onChange={(value) => void saveSettings({ inputDevice: value || null })}
          />
        </Row>

        <Row
          title={t("settings.soundEffects")}
          description={t("settings.soundEffectsDesc")}
        >
          <Toggle
            label={t("settings.soundEffects")}
            checked={settings.soundEffects}
            onChange={(soundEffects) => void saveSettings({ soundEffects })}
          />
        </Row>

        {settings.soundEffects && (
          <Row
            title={t("settings.soundTheme")}
            description={t("settings.soundThemeDesc")}
          >
            <Select
              label={t("settings.soundTheme")}
              className="max-w-[260px]"
              value={settings.soundTheme}
              options={soundThemeOptions}
              onChange={(value) =>
                void saveSettings({ soundTheme: value as SoundTheme })
              }
            />
          </Row>
        )}

        <Row
          title={t("settings.outputDevice")}
          description={t("settings.outputDeviceDesc")}
        >
          <Select
            label={t("settings.outputDevice")}
            className="max-w-[260px]"
            value={settings.selectedOutputDevice ?? ""}
            options={outputDeviceOptions}
            onChange={(value) =>
              void saveSettings({ selectedOutputDevice: value || null })
            }
          />
        </Row>

        <Row
          title={t("settings.volume")}
          description={t("settings.volumeDesc")}
        >
          <div className="flex items-center gap-2">
            <input
              type="range"
              min={0}
              max={100}
              step={1}
              value={Math.round(settings.audioFeedbackVolume * 100)}
              onChange={(event) =>
                void saveSettings({
                  audioFeedbackVolume: Number(event.target.value) / 100,
                })
              }
              className="w-32 accent-zinc-100"
              aria-label={t("settings.volume")}
            />
            <span className="w-10 text-right font-mono text-xs tabular-nums text-zinc-300">
              {Math.round(settings.audioFeedbackVolume * 100)}%
            </span>
          </div>
        </Row>

        <Row
          title={t("settings.muteWhileRecording")}
          description={t("settings.muteWhileRecordingDesc")}
        >
          <Toggle
            label={t("settings.muteWhileRecording")}
            checked={settings.muteWhileRecording}
            onChange={(muteWhileRecording) =>
              void saveSettings({ muteWhileRecording })
            }
          />
        </Row>
      </Section>

      <Section title={t("settings.overlay")} description={t("settings.overlayDesc")}>
        <div className="py-3 first:pt-0">
          <OverlayPicker
            value={settings.overlayStyle}
            language={settings.language}
            showText={settings.showOverlayText}
            hexTop={settings.overlayPosition === "top"}
            onSelect={async (overlayStyle) => {
              await saveSettings({ overlayStyle });
            }}
            onPreviewOnScreen={async () => {
              await invoke("preview_overlay");
            }}
          />
        </div>

        <Row
          title={t("settings.overlayPosition")}
          description={t("settings.overlayPositionDesc")}
        >
          <Segmented<OverlayPosition>
            label={t("settings.overlayPosition")}
            value={settings.overlayPosition}
            options={[
              { value: "bottom", label: t("settings.bottom") },
              { value: "top", label: t("settings.top") },
            ]}
            onChange={(overlayPosition) =>
              void saveSettings({ overlayPosition })
            }
          />
        </Row>

        <Row
          title={t("settings.showLiveText")}
          description={t("settings.showLiveTextDesc")}
        >
          <Toggle
            label={t("settings.showLiveText")}
            checked={settings.showOverlayText}
            onChange={(showOverlayText) =>
              void saveSettings({ showOverlayText })
            }
          />
        </Row>
      </Section>

      <Section title={t("settings.output")} description={t("settings.outputDesc")}>
        <Row
          title={t("settings.pasteMethod")}
          description={t("settings.pasteMethodDesc")}
        >
          <div className="flex flex-col items-end gap-1.5">
            {pasteTools?.sessionType === "wayland" &&
              !pasteTools.wtypeUsable &&
              !pasteTools.dotool &&
              !pasteTools.ydotool &&
              pasteTools.portalReady && (
                <span className="rounded-full bg-emerald-500/15 px-2 py-0.5 text-[10px] font-medium text-emerald-300">
                  {t("settings.autoPasteReady")}
                </span>
              )}
            {pasteTools?.sessionType === "wayland" &&
              !pasteTools.wtypeUsable &&
              !pasteTools.dotool &&
              !pasteTools.ydotool &&
              !pasteTools.portalReady &&
              settings.pasteMethod !== "none" && (
                <button
                  type="button"
                  onClick={async () => {
                    try {
                      setNotice(t("settings.waylandApprove"));
                      await invoke("enable_wayland_autopaste");
                      await refreshPasteTools();
                      setNotice(t("settings.waylandEnabled"));
                    } catch (err) {
                      setNotice(String(err));
                    }
                  }}
                  className="rounded-lg bg-zinc-100 px-2.5 py-1 text-[11px] font-medium text-zinc-950 transition hover:bg-white"
                >
                  {t("settings.enableAutoPaste")}
                </button>
              )}
            <Select
              label={t("settings.pasteMethod")}
              className="max-w-[260px]"
              value={settings.pasteMethod}
              options={pasteMethodOptions}
              onChange={(value) =>
                void saveSettings({ pasteMethod: value as PasteMethod })
              }
            />
          </div>
        </Row>

        <Row
          title={t("settings.clipboardHandling")}
          description={t("settings.clipboardHandlingDesc")}
        >
          <Select
            label={t("settings.clipboardHandling")}
            className="max-w-[260px]"
            value={settings.clipboardHandling}
            options={[
              {
                value: "dont_modify",
                label: t("settings.advanced.clipboardHandling.options.dontModify"),
              },
              {
                value: "copy_to_clipboard",
                label: t(
                  "settings.advanced.clipboardHandling.options.copyToClipboard",
                ),
              },
            ]}
            onChange={(value) =>
              void saveSettings({
                clipboardHandling: value as ClipboardHandling,
              })
            }
          />
        </Row>

        <Row
          title={t("settings.autoSubmit")}
          description={t("settings.autoSubmitDesc")}
        >
          <Toggle
            label={t("settings.autoSubmit")}
            checked={settings.autoSubmit}
            onChange={(autoSubmit) => void saveSettings({ autoSubmit })}
          />
        </Row>

        {settings.autoSubmit && (
          <Row title={t("settings.autoSubmit")}>
            <Select
              label={t("settings.autoSubmit")}
              className="max-w-[200px]"
              value={settings.autoSubmitKey}
              options={[
                { value: "enter", label: t("settings.autoSubmitEnter") },
                { value: "ctrl_enter", label: t("settings.autoSubmitCtrlEnter") },
                { value: "super_enter", label: t("settings.autoSubmitSuperEnter") },
              ]}
              onChange={(value) =>
                void saveSettings({
                  autoSubmitKey: value as AutoSubmitKey,
                })
              }
            />
          </Row>
        )}
      </Section>

      <Section
        title={t("settings.transcription")}
        description={t("settings.transcriptionDesc")}
      >
        <Row
          title={t("settings.autoLanguage")}
          description={t("settings.autoLanguageDesc")}
        >
          <Toggle
            label={t("settings.autoLanguage")}
            checked={settings.autoLanguage}
            onChange={(autoLanguage) => void saveSettings({ autoLanguage })}
          />
        </Row>

        <div className="flex flex-col gap-3 py-3">
          <div className="flex items-center justify-between gap-4">
            <div>
              <div className="flex items-center gap-2 font-medium text-zinc-100">
                <Languages className="h-4 w-4 text-zinc-400" />
                {t("dictate.autoMix")}
              </div>
              <div className="mt-0.5 text-xs text-zinc-500">
                {t("settings.generalDesc")}
              </div>
            </div>
            <div className="flex items-center gap-2">
              {hasMlEnPair && !isMlEnMixed && (
                <button
                  type="button"
                  onClick={toggleMlEnMix}
                  className="rounded-lg border border-zinc-700 px-2.5 py-1 text-xs font-medium text-zinc-200 transition hover:border-zinc-500 hover:bg-zinc-800"
                >
                  EN + ML
                </button>
              )}
              <Toggle
                label={t("dictate.autoMix")}
                checked={settings.mixedLanguages}
                onChange={(enabled) => {
                  if (enabled) enableAutoMix();
                  else void saveSettings({ mixedLanguages: false });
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
                    label={t("dictate.languagePack")}
                    value={settings.secondaryPackId ?? ""}
                    placeholder={t("dictate.selectPack")}
                    options={[...installedPacks]
                      .sort(
                        (a, b) =>
                          Number(b.id === settings.activePackId) -
                          Number(a.id === settings.activePackId),
                      )
                      .map((pack) => ({
                        value: pack.id,
                        label: formatLanguages(pack.languages),
                        description:
                          pack.id === settings.activePackId
                            ? t("models.active")
                            : pack.displayName,
                      }))}
                    onChange={(value) => selectSecondaryPack(value)}
                  />
                  <Select
                    label={t("dictate.dictationLanguage")}
                    value={resolvedSecondaryLanguage ?? ""}
                    placeholder={t("dictate.selectPack")}
                    options={(
                      secondaryPack?.languages ??
                      (resolvedSecondaryLanguage ? [resolvedSecondaryLanguage] : [])
                    )
                      .filter(
                        (language) =>
                          language.toLowerCase() !==
                          (settings.language ?? "").toLowerCase(),
                      )
                      .map((language) => ({
                        value: language,
                        label: languageName(language),
                      }))}
                    onChange={(value) =>
                      void saveSettings({ secondaryLanguage: value || null })
                    }
                  />
                </div>
              </div>
            </div>
          )}
        </div>

        <Row
          title={t("settings.fillerWords")}
          description={t("settings.fillerWordsDesc")}
        >
          <Toggle
            label={t("settings.fillerWords")}
            checked={settings.fillerWordRemovalEnabled}
            onChange={(fillerWordRemovalEnabled) =>
              void saveSettings({ fillerWordRemovalEnabled })
            }
          />
        </Row>

        {settings.fillerWordRemovalEnabled && (
          <Row
            title={t("settings.customFillerWords")}
            description={t("settings.customFillerWordsDesc")}
          >
            <input
              value={fillerDraft}
              onChange={(event) => setFillerDraft(event.target.value)}
              onBlur={commitCustomFillers}
              onKeyDown={(event) => {
                if (event.key === "Enter") {
                  event.currentTarget.blur();
                }
              }}
              placeholder={t("settings.customFillerWordsPlaceholder")}
              className="w-52 rounded-lg border border-zinc-700 bg-[#0b0c0e] px-2.5 py-1.5 text-xs text-zinc-100 outline-none placeholder:text-zinc-600 focus:border-zinc-500"
            />
          </Row>
        )}

        <Row
          title={t("settings.appendTrailingSpace")}
          description={t("settings.appendTrailingSpaceDesc")}
        >
          <Toggle
            label={t("settings.appendTrailingSpace")}
            checked={settings.appendTrailingSpace}
            onChange={(appendTrailingSpace) =>
              void saveSettings({ appendTrailingSpace })
            }
          />
        </Row>
      </Section>

      <Section
        title={t("settings.sectionHistory")}
        description={t("settings.historyDesc")}
      >
        <Row
          title={t("history.enable")}
          description={t("history.subtitle")}
        >
          <Toggle
            label={t("history.enable")}
            checked={settings.historyEnabled}
            onChange={(historyEnabled) => void saveSettings({ historyEnabled })}
          />
        </Row>

        <Row
          title={t("history.keepRecordings")}
          description={t("history.subtitle")}
        >
          <Toggle
            label={t("history.keepRecordings")}
            checked={settings.keepRecordings}
            onChange={(keepRecordings) => void saveSettings({ keepRecordings })}
          />
        </Row>

        <Row
          title={t("settings.historyLimit")}
          description={t("settings.historyLimitDesc")}
        >
          <div className="flex items-center gap-2">
            <input
              type="number"
              min={1}
              max={10000}
              value={settings.historyLimit}
              onChange={(event) => {
                const raw = Number(event.target.value);
                if (!Number.isFinite(raw) || raw < 1) return;
                void saveSettings({ historyLimit: Math.min(10000, Math.round(raw)) });
              }}
              className="w-20 rounded-lg border border-zinc-700 bg-[#0b0c0e] px-2 py-1 text-center text-xs text-zinc-100 outline-none focus:border-zinc-500"
            />
            <span className="text-xs text-zinc-500">{t("settings.entries")}</span>
          </div>
        </Row>

        <Row
          title={t("settings.autoDelete")}
          description={t("settings.autoDeleteDesc")}
        >
          <Select
            label={t("settings.autoDelete")}
            className="max-w-[220px]"
            value={settings.recordingRetentionPeriod}
            options={retentionOptions}
            onChange={(value) =>
              void saveSettings({
                recordingRetentionPeriod: value as RecordingRetention,
              })
            }
          />
        </Row>
      </Section>

      <Section title={t("settings.app")} description={t("settings.appDesc")}>
        <Row
          title={t("settings.startup")}
          description={t("settings.startupDesc")}
        >
          <Toggle
            label={t("settings.startup")}
            checked={settings.autostart}
            onChange={(autostart) => void saveSettings({ autostart })}
          />
        </Row>

        <Row
          title={t("settings.startHidden")}
          description={t("settings.startHiddenDesc")}
        >
          <Toggle
            label={t("settings.startHidden")}
            checked={settings.startHidden}
            onChange={(startHidden) => void saveSettings({ startHidden })}
          />
        </Row>

        <Row
          title={t("settings.showTrayIcon")}
          description={t("settings.showTrayIconDesc")}
        >
          <Toggle
            label={t("settings.showTrayIcon")}
            checked={settings.showTrayIcon}
            onChange={(showTrayIcon) => void saveSettings({ showTrayIcon })}
          />
        </Row>

        <Row
          title={t("settings.closeToTray")}
          description={t("settings.closeToTrayDesc")}
        >
          <Toggle
            label={t("settings.closeToTray")}
            checked={settings.closeToTray}
            onChange={(closeToTray) => void saveSettings({ closeToTray })}
          />
        </Row>

        <Row
          title={t("settings.unloadModel")}
          description={t("settings.unloadModelDesc")}
        >
          <Select
            label={t("settings.unloadModel")}
            className="max-w-[220px]"
            value={settings.modelUnloadTimeout}
            options={unloadOptions}
            onChange={(value) =>
              void saveSettings({
                modelUnloadTimeout: value as ModelUnloadTimeout,
              })
            }
          />
        </Row>

        <Row
          title={t("settings.keyboardImplementation")}
          description={`${t("settings.keyboardImplDesc")} ${t("settings.keyboardLinuxFallback")}`}
        >
          <Segmented<KeyboardImplementation>
            label={t("settings.keyboardImplementation")}
            value={settings.keyboardImplementation}
            options={[
              { value: "tauri", label: t("settings.keyboardTauri") },
              { value: "handy_keys", label: t("settings.keyboardHandy") },
            ]}
            onChange={(keyboardImplementation) =>
              void saveSettings({ keyboardImplementation })
            }
          />
        </Row>
      </Section>

      <Section
        title={t("settings.compute")}
        description={t("settings.computeDesc")}
      >
        <div className="py-3 first:pt-0">
          <div className="flex items-center gap-2 font-medium text-zinc-100">
            <Cpu className="h-4 w-4 text-zinc-400" />
            {t("settings.computeDevice")}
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
                  ? t("settings.selected")
                  : t("settings.select")}
              </span>
            </button>
            {computeDevices.map((gpu) => (
              <Tooltip
                key={gpu}
                text={t("settings.gpuUnavailable")}
                className="w-full"
              >
                <button
                  type="button"
                  disabled
                  className="flex w-full cursor-not-allowed items-center justify-between rounded-lg border border-zinc-800/70 bg-[#0b0c0e] px-3 py-2 text-left text-xs text-zinc-500"
                >
                  <span className="font-medium">{gpu}</span>
                  <span className="text-[11px] text-zinc-600">
                    {t("settings.gpuUnavailableShort")}
                  </span>
                </button>
              </Tooltip>
            ))}
          </div>
        </div>

        <Row
          title={t("settings.cpuThreads")}
          description={t("settings.cpuThreadsDesc")}
        >
          <div className="flex items-center gap-1.5">
            {[2, 4, 6, 8].map((threads) => {
              const active = settings.threads === threads;
              return (
                <button
                  key={threads}
                  type="button"
                  onClick={() => void saveSettings({ threads })}
                  className={`rounded-md border px-2 py-1 text-[11px] font-medium transition ${
                    active
                      ? "border-zinc-200 bg-zinc-100 text-zinc-950"
                      : "border-zinc-800 bg-[#0b0c0e] text-zinc-400 hover:border-zinc-600 hover:text-zinc-200"
                  }`}
                >
                  {threads}
                </button>
              );
            })}
            <input
              type="number"
              min={1}
              max={16}
              value={settings.threads}
              onChange={(event) => {
                const raw = Number(event.target.value);
                if (!Number.isFinite(raw)) return;
                void saveSettings({
                  threads: Math.min(16, Math.max(1, Math.round(raw))),
                });
              }}
              className="w-16 rounded-lg border border-zinc-700 bg-[#0b0c0e] px-2 py-1 text-center text-xs text-zinc-100 outline-none focus:border-zinc-500"
            />
          </div>
        </Row>

        <Row
          title={t("settings.lowCpu")}
          description={t("settings.lowCpuDesc")}
        >
          <Toggle
            label={t("settings.lowCpu")}
            checked={settings.lowCpu}
            onChange={(lowCpu) => void saveSettings({ lowCpu })}
          />
        </Row>
      </Section>
    </div>
  );
}
