import { useEffect, useLayoutEffect, useRef, useState } from "react";
import type { OverlayStyle } from "../types";
import HexScopeCanvas from "./HexScopeCanvas";

export type OverlayMode =
  | "idle"
  | "loading"
  | "recording"
  | "processing"
  | "done"
  | "canceled"
  | "error";

export interface OverlayRenderProps {
  style: OverlayStyle;
  mode: OverlayMode;
  label: string;
  elapsed?: number;
  level: number;
  committed: string;
  tentative: string;
  language: string;
  secondaryLanguage?: string | null;
  showText?: boolean;
  preview?: boolean;
  loudness?: number;
  hexTop?: boolean;
  onStop?: () => void;
  onCancel?: () => void;
}

function HandyCard({
  mode,
  label,
  level,
  committed,
  tentative,
  showText,
  preview,
  topLayout,
  elapsed,
  onCancel,
}: {
  mode: OverlayMode;
  label: string;
  level: number;
  committed: string;
  tentative: string;
  showText: boolean;
  preview: boolean;
  topLayout: boolean;
  elapsed: number;
  onCancel?: () => void;
}) {
  const working = mode === "processing" || mode === "loading";
  const hasLive = committed.trim().length > 0 || tentative.trim().length > 0;
  const open = showText && hasLive;
  const collapsed = working && !hasLive;
  const width = open ? 392 : collapsed ? 216 : 184;
  const radius = open ? 16 : collapsed ? 18 : 24;
  const canCancel =
    !preview && (mode === "recording" || mode === "loading" || mode === "processing");
  const workingLabel =
    mode === "loading"
      ? "Loading model..."
      : mode === "processing"
        ? "Processing..."
        : label;
  const env = [0.45, 0.7, 0.95, 0.75, 1.0, 0.8, 0.95, 0.65, 0.45];
  const bars = env.map((e, i) => {
    const wobble =
      mode === "recording" ? 0.75 + 0.25 * Math.sin(i * 1.1 + level * 9) : 0.15;
    const v = Math.max(0, Math.min(1, level * e * wobble));
    return mode === "recording"
      ? Math.max(3, Math.min(18, 3 + Math.pow(v, 0.7) * 15))
      : 3;
  });
  const textRef = useRef<HTMLDivElement | null>(null);
  const pinnedRef = useRef(true);
  const [overflowing, setOverflowing] = useState(false);
  const stable = committed.trim();
  const tentativeText = tentative.trim();
  useLayoutEffect(() => {
    const el = textRef.current;
    if (!el) return;
    if (!hasLive) pinnedRef.current = true;
    setOverflowing(el.scrollHeight > el.clientHeight + 1);
    if (pinnedRef.current) el.scrollTop = el.scrollHeight;
  }, [stable, tentativeText, mode, open, hasLive]);
  const handleScroll = () => {
    const el = textRef.current;
    if (!el) return;
    pinnedRef.current = el.scrollHeight - el.scrollTop - el.clientHeight <= 16;
  };
  const mask = overflowing
    ? topLayout
      ? "linear-gradient(to top, transparent 0, #000 18px)"
      : "linear-gradient(to bottom, transparent 0, #000 18px)"
    : undefined;

  const textSection = (
    <div
      style={{
        display: "grid",
        gridTemplateRows: open ? "1fr" : "0fr",
        opacity: open ? 1 : 0,
        transition:
          "grid-template-rows 420ms cubic-bezier(0.22,1,0.36,1), opacity 260ms ease",
      }}
    >
      <div className="min-h-0 overflow-hidden">
        <div
          ref={textRef}
          onScroll={handleScroll}
          dir="auto"
          className="px-[14px] pt-[12px] text-[15px] italic leading-[1.35]"
          style={{
            maxHeight: 64,
            overflowY: open ? "auto" : "hidden",
            overscrollBehavior: "contain",
            maskImage: mask,
            WebkitMaskImage: mask,
            scrollbarWidth: "none",
          }}
        >
          <div className="min-w-0 whitespace-pre-wrap break-words">
            {stable && <span>{stable}</span>}
            {stable && tentativeText ? " " : ""}
            {tentativeText && (
              <span className={stable ? "text-[#fbfbfb]/60" : undefined}>
                {tentativeText}
              </span>
            )}
            {mode === "recording" && !preview && (
              <span className="ml-px inline-block h-[1.02em] w-[2px] translate-y-[3px] rounded-[2px] bg-[#f28cbb] align-baseline yk-handy-caret" />
            )}
          </div>
        </div>
      </div>
    </div>
  );

  const rowSection = (
    <div className="grid h-10 shrink-0 grid-cols-[minmax(22px,1fr)_auto_minmax(22px,1fr)] items-center px-[10px]">
      <div className="flex items-center justify-self-start pl-[5px]">
        {working ? (
          <span className="block h-[13px] w-[13px] animate-spin rounded-full border-2 border-[rgba(128,128,128,0.2)] border-t-[#f28cbb]" />
        ) : mode === "recording" ? (
          <span className="relative block h-[7px] w-[7px] rounded-full bg-[#f28cbb]">
            <span className="yk-handy-ping absolute inset-0 rounded-full bg-[#f28cbb]/35" />
          </span>
        ) : (
          <span className="block h-[7px] w-[7px] rounded-full bg-[#fbfbfb]/30" />
        )}
      </div>
      {working ? (
        <span className="overflow-hidden text-ellipsis whitespace-nowrap px-2 text-xs text-[#fbfbfb]/60">
          {workingLabel}
        </span>
      ) : (
        <span className="flex h-[18px] shrink-0 items-center gap-[3px] pr-2">
          {bars.map((h, i) => (
            <i
              key={i}
              className="block w-1 rounded-[2px] transition-[height] duration-[80ms] ease-linear"
              style={{
                height: `${h}px`,
                backgroundColor:
                  mode === "recording" ? "#f28cbb" : "rgba(128,128,128,0.75)",
              }}
            />
          ))}
        </span>
      )}
      <div className="flex items-center gap-[10px] justify-self-end">
        {open && mode === "recording" && !preview && (
          <span className="self-center text-xs leading-none tabular-nums text-[#808080]">
            {Math.floor(elapsed / 60)}:{String(elapsed % 60).padStart(2, "0")}
          </span>
        )}
        <button
          type="button"
          data-overlay-interactive="true"
          onClick={canCancel ? onCancel : undefined}
          className={`flex h-[22px] w-[22px] shrink-0 items-center justify-center rounded-full bg-[rgba(128,128,128,0.1)] text-[#fbfbfb]/60 ${
            canCancel ? "cursor-pointer" : "opacity-60"
          }`}
          aria-label="Cancel"
        >
          <svg viewBox="0 0 16 16" className="h-[9px] w-[9px]" aria-hidden="true">
            <path
              d="M4 4 L12 12 M12 4 L4 12"
              stroke="currentColor"
              strokeWidth="1.6"
              strokeLinecap="round"
            />
          </svg>
        </button>
      </div>
    </div>
  );

  return (
    <div
      className="relative flex flex-col overflow-hidden border border-[rgba(128,128,128,0.2)] text-[#fbfbfb] shadow-none"
      style={{
        width,
        borderRadius: radius,
        backgroundColor: "rgba(44, 43, 41, 0.98)",
        transition:
          "width 420ms cubic-bezier(0.22,1,0.36,1), border-radius 420ms cubic-bezier(0.22,1,0.36,1)",
      }}
    >
      {topLayout ? rowSection : textSection}
      {topLayout ? textSection : rowSection}
    </div>
  );
}

export default function OverlayRenderer({
  style,
  mode,
  label,
  level,
  committed,
  tentative,
  showText = true,
  preview = false,
  loudness,
  hexTop = false,
  onCancel,
}: OverlayRenderProps) {
  const hasLive = committed.trim().length > 0 || tentative.trim().length > 0;
  const [idleFaded, setIdleFaded] = useState(false);
  const [elapsed, setElapsed] = useState(0);
  useEffect(() => {
    if (mode !== "recording" || preview) {
      setElapsed(0);
      return;
    }
    const startedAt = Date.now();
    setElapsed(0);
    const timer = window.setInterval(() => {
      setElapsed(Math.floor((Date.now() - startedAt) / 1000));
    }, 500);
    return () => window.clearInterval(timer);
  }, [mode, preview]);
  useEffect(() => {
    if (mode !== "recording" || !hasLive || preview) {
      setIdleFaded(false);
      return;
    }
    setIdleFaded(false);
    const timer = window.setTimeout(() => setIdleFaded(true), 3000);
    return () => window.clearTimeout(timer);
  }, [committed, tentative, mode, hasLive, preview]);

  if (style === "none") return null;

  if (style === "handy_pill") {
    return (
      <HandyCard
        mode={mode}
        label={label}
        level={level}
        committed={committed}
        tentative={tentative}
        showText={showText}
        preview={preview}
        topLayout={hexTop}
        elapsed={elapsed}
        onCancel={() => onCancel?.()}
      />
    );
  }

  const stableTrimmed = committed.trim();
  const stableShown =
    stableTrimmed.length > 96
      ? "…" + stableTrimmed.slice(stableTrimmed.length - 96)
      : stableTrimmed;
  const tentativeTrimmed = tentative.trim();
  const bubbleOpen = showText && hasLive && !idleFaded;
  const bubble = (
    <div
      style={{
        display: "grid",
        gridTemplateRows: bubbleOpen ? "1fr" : "0fr",
        opacity: bubbleOpen ? 1 : 0,
        transition:
          "grid-template-rows 320ms cubic-bezier(0.22,1,0.36,1), opacity 220ms ease",
      }}
    >
      <div className="min-h-0 overflow-hidden">
        <div
          style={{
            marginBottom: hexTop ? 0 : -8,
            marginTop: hexTop ? -8 : 0,
          }}
          className="pointer-events-none flex h-8 max-w-[552px] items-center justify-center overflow-hidden whitespace-nowrap rounded-full border border-white/10 bg-[#151517]/95 px-[14px] text-[13px] leading-none text-zinc-100 shadow-[0_6px_20px_rgba(0,0,0,0.35)]"
        >
          <span className="min-w-0 overflow-hidden text-ellipsis">
            <span>{stableShown}</span>
            {tentativeTrimmed && (
              <span className="text-zinc-500">
                {stableTrimmed ? " " : ""}
                {tentativeTrimmed}
              </span>
            )}
          </span>
        </div>
      </div>
    </div>
  );

  return (
    <div
      data-overlay-card="true"
      data-overlay-interactive="true"
      className="flex flex-col items-center"
      style={{ gap: 0 }}
    >
      {!hexTop ? bubble : null}
      <div
        style={{
          transform: `translateY(${(hexTop ? -1 : 1) * (bubbleOpen ? 8 : 0)}px)`,
          transition: "transform 300ms cubic-bezier(0.22,1,0.36,1)",
        }}
      >
        <HexScopeCanvas
          mode={mode}
          level={level}
          loudness={loudness}
          preview={preview}
        />
      </div>
      {hexTop ? bubble : null}
    </div>
  );
}
