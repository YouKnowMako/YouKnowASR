import { useEffect, useRef, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import { Keyboard, X } from "lucide-react";
import Tooltip from "./Tooltip";
import { useT } from "../i18n";

const MODIFIER_CODE_TO_NAME: Record<string, string> = {
  ControlLeft: "Ctrl",
  ControlRight: "Ctrl",
  ShiftLeft: "Shift",
  ShiftRight: "Shift",
  AltLeft: "Alt",
  AltRight: "Alt",
  MetaLeft: "Super",
  MetaRight: "Super",
  OSLeft: "Super",
  OSRight: "Super",
  SuperLeft: "Super",
  SuperRight: "Super",
};

const MODIFIER_KEY_TO_NAME: Record<string, string> = {
  Control: "Ctrl",
  Shift: "Shift",
  Alt: "Alt",
  Meta: "Super",
  OS: "Super",
  Super: "Super",
};

const MOD_ORDER = ["Ctrl", "Alt", "Shift", "Super"] as const;

function codeToAcceleratorKey(code: string): string | null {
  if (/^Key[A-Z]$/.test(code)) return code.slice(3);
  if (/^Digit[0-9]$/.test(code)) return code.slice(5);
  if (/^F([1-9]|1[0-9]|2[0-4])$/.test(code)) return code;
  if (/^Numpad[0-9]$/.test(code)) return code;
  const direct = new Set([
    "Space",
    "Escape",
    "Enter",
    "Tab",
    "Backspace",
    "Delete",
    "Insert",
    "Home",
    "End",
    "PageUp",
    "PageDown",
    "Pause",
    "PrintScreen",
    "ScrollLock",
    "CapsLock",
    "NumLock",
    "ArrowUp",
    "ArrowDown",
    "ArrowLeft",
    "ArrowRight",
    "Backquote",
    "Backslash",
    "BracketLeft",
    "BracketRight",
    "Comma",
    "Equal",
    "Minus",
    "Period",
    "Quote",
    "Semicolon",
    "Slash",
  ]);
  return direct.has(code) ? code : null;
}

const DISPLAY_MAP: Record<string, string> = {
  Super: "Meta",
  Meta: "Meta",
  Escape: "Esc",
  Backquote: "`",
  Backslash: "\\",
  BracketLeft: "[",
  BracketRight: "]",
  Comma: ",",
  Equal: "=",
  Minus: "-",
  Period: ".",
  Quote: "'",
  Semicolon: ";",
  Slash: "/",
  ArrowUp: "Up",
  ArrowDown: "Down",
  ArrowLeft: "Left",
  ArrowRight: "Right",
};

function formatDisplay(accel: string): string {
  if (!accel.trim()) return "";
  return accel
    .split("+")
    .map((part) => DISPLAY_MAP[part] ?? part)
    .join(" + ");
}

function collectModifiers(e: KeyboardEvent, tracked: Set<string>): string[] {
  const active = new Set<string>(tracked);
  if (e.ctrlKey || e.getModifierState("Control")) active.add("Ctrl");
  if (e.altKey || e.getModifierState("Alt")) active.add("Alt");
  if (e.shiftKey || e.getModifierState("Shift")) active.add("Shift");
  if (
    e.metaKey ||
    e.getModifierState("Meta") ||
    e.getModifierState("OS") ||
    e.getModifierState("Super")
  ) {
    active.add("Super");
  }
  return MOD_ORDER.filter((m) => active.has(m));
}

export default function ShortcutRecorder({
  value,
  onSave,
  allowEscape = false,
}: {
  value: string;
  onSave: (shortcut: string) => Promise<void>;
  allowEscape?: boolean;
}) {
  const { t } = useT();
  const [recording, setRecording] = useState(false);
  const [heldMods, setHeldMods] = useState<string[]>([]);
  const containerRef = useRef<HTMLDivElement>(null);
  const recordingRef = useRef(false);
  const pressedModsRef = useRef<Set<string>>(new Set());
  recordingRef.current = recording;

  const stopRecording = async () => {
    setRecording(false);
    setHeldMods([]);
    pressedModsRef.current.clear();
    try {
      await invoke("set_shortcut_paused", { paused: false });
    } catch {
      // ignore
    }
  };

  const startRecording = async () => {
    setHeldMods([]);
    pressedModsRef.current.clear();
    try {
      await invoke("set_shortcut_paused", { paused: true });
    } catch {
      // proceed
    }
    setRecording(true);
  };

  useEffect(() => {
    if (!recording) return;

    const handleKeyDown = (e: KeyboardEvent) => {
      e.preventDefault();
      e.stopPropagation();

      const modFromEvent =
        MODIFIER_CODE_TO_NAME[e.code] ?? MODIFIER_KEY_TO_NAME[e.key];
      if (modFromEvent) {
        pressedModsRef.current.add(modFromEvent);
        setHeldMods(collectModifiers(e, pressedModsRef.current));
        return;
      }

      const mods = collectModifiers(e, pressedModsRef.current);
      if (e.code === "Escape" && mods.length === 0 && !allowEscape) {
        void stopRecording();
        return;
      }

      const mainKey = codeToAcceleratorKey(e.code);
      if (!mainKey) return;

      const accel = [...mods, mainKey].join("+");
      setRecording(false);
      setHeldMods([]);
      pressedModsRef.current.clear();
      void (async () => {
        try {
          await onSave(accel);
        } finally {
          try {
            await invoke("set_shortcut_paused", { paused: false });
          } catch {
            // ignore
          }
        }
      })();
    };

    const handleKeyUp = (e: KeyboardEvent) => {
      const modFromEvent =
        MODIFIER_CODE_TO_NAME[e.code] ?? MODIFIER_KEY_TO_NAME[e.key];
      if (modFromEvent) {
        pressedModsRef.current.delete(modFromEvent);
        setHeldMods(collectModifiers(e, pressedModsRef.current));
      }
    };

    const handlePointerDown = (e: MouseEvent) => {
      if (
        containerRef.current &&
        !containerRef.current.contains(e.target as Node)
      ) {
        void stopRecording();
      }
    };

    window.addEventListener("keydown", handleKeyDown, true);
    window.addEventListener("keyup", handleKeyUp, true);
    window.addEventListener("mousedown", handlePointerDown, true);
    return () => {
      window.removeEventListener("keydown", handleKeyDown, true);
      window.removeEventListener("keyup", handleKeyUp, true);
      window.removeEventListener("mousedown", handlePointerDown, true);
    };
  }, [recording, onSave, allowEscape]);

  useEffect(() => {
    return () => {
      if (recordingRef.current) {
        void invoke("set_shortcut_paused", { paused: false }).catch(() => {});
      }
    };
  }, []);

  const preview =
    heldMods.length > 0
      ? `${heldMods.map((m) => DISPLAY_MAP[m] ?? m).join(" + ")} + …`
      : allowEscape
        ? "Press keys…"
        : t("common.pressKeys");

  return (
    <div ref={containerRef} className="flex items-center gap-2">
      <button
        type="button"
        onClick={() => void (recording ? stopRecording() : startRecording())}
        className={`flex min-w-[170px] items-center justify-center gap-2 rounded-lg border px-3 py-1.5 font-mono text-xs transition ${
          recording
            ? "border-sky-400/70 bg-sky-500/10 text-sky-200 shadow-[0_0_0_2px_rgba(56,189,248,0.18)]"
            : "border-zinc-700 bg-[#0b0c0e] text-zinc-100 hover:border-zinc-500"
        }`}
        aria-label="Shortcut recorder. Click and press your shortcut keys"
      >
        <Keyboard className="h-3.5 w-3.5 shrink-0 opacity-70" />
        <span>
          {recording ? preview : formatDisplay(value) || t("common.notSet")}
        </span>
      </button>
      {recording ? (
        <button
          type="button"
          onClick={() => void stopRecording()}
          className="rounded-lg border border-zinc-700 px-2.5 py-1.5 text-xs text-zinc-300 hover:bg-zinc-800"
        >
          {t("common.cancel")}
        </button>
      ) : (
        value && (
          <Tooltip text={t("common.clearShortcut")}>
            <button
              type="button"
              onClick={() => void onSave("")}
              aria-label={t("common.clearShortcut")}
              className="rounded-lg border border-zinc-800 p-1.5 text-zinc-400 hover:border-zinc-600 hover:text-zinc-200"
            >
              <X className="h-3.5 w-3.5" />
            </button>
          </Tooltip>
        )
      )}
    </div>
  );
}
