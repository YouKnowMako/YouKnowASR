import { useEffect, useRef } from "react";
import type { OverlayStyle } from "../types";
import { getOverlayMeta } from "./catalog";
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
  level: number; // 0..1 live mic level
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

function WaveBars({
  base,
  level,
  mode,
  color,
  w = 3,
  gap = 2.5,
  radius = 2,
}: {
  base: number[];
  level: number;
  mode: OverlayMode;
  color: string;
  w?: number;
  gap?: number;
  radius?: number;
}) {
  const activeBoost =
    mode === "recording"
      ? Math.max(0.35, Math.min(1, 0.35 + level * 1.15))
      : mode === "processing"
        ? 0.48
        : 0.28;
  return (
    <span
      className="inline-flex shrink-0 items-center"
      style={{ gap: `${gap}px`, height: `${Math.max(...base)}px` }}
    >
      {base.map((maxH, i) => {
        const wave =
          mode === "recording"
            ? 0.72 + 0.28 * Math.sin(i * 1.4 + level * 12)
            : 0.65;
        const h = Math.max(4, Math.round(maxH * activeBoost * wave));
        return (
          <span
            key={i}
            className="inline-block transition-[height] duration-75"
            style={{
              width: `${w}px`,
              height: `${h}px`,
              borderRadius: `${radius}px`,
              background: color,
            }}
          />
        );
      })}
    </span>
  );
}

function StatusDot({
  mode,
  light = false,
}: {
  mode: OverlayMode;
  light?: boolean;
}) {
  const cls =
    mode === "recording"
      ? "bg-red-500 animate-pulse shadow-[0_0_6px_rgba(239,68,68,0.75)]"
      : mode === "processing"
        ? "border-2 border-sky-400 border-t-transparent animate-spin bg-transparent"
        : mode === "loading"
          ? "bg-amber-400 animate-pulse"
          : mode === "done"
            ? "bg-emerald-500"
            : mode === "error"
              ? "bg-rose-500"
              : light
                ? "bg-zinc-500"
                : "bg-zinc-400";
  return <span className={`block h-2.5 w-2.5 shrink-0 rounded-full ${cls}`} />;
}

function LiveScrollText({
  committed,
  tentative,
  mode,
  label,
  preview,
  light = false,
  className = "",
  maxHeightClass,
}: {
  committed: string;
  tentative: string;
  mode: OverlayMode;
  label: string;
  preview: boolean;
  light?: boolean;
  className?: string;
  maxHeightClass?: string;
}) {
  const scrollRef = useRef<HTMLDivElement | null>(null);
  const hasLive = committed.trim().length > 0 || tentative.trim().length > 0;

  useEffect(() => {
    const el = scrollRef.current;
    if (!el) return;
    el.scrollTop = el.scrollHeight;
  }, [committed, tentative, mode]);

  return (
    <div
      ref={scrollRef}
      tabIndex={-1}
      className={`tv-overlay-scroll ${light ? "tv-overlay-scroll-light" : ""} min-w-0 whitespace-pre-wrap break-words leading-relaxed ${
        maxHeightClass ??
        (preview
          ? "max-h-[4.2em] overflow-hidden"
          : "max-h-[280px] overflow-y-auto")
      } ${className}`}
    >
      {hasLive ? (
        <>
          <span>{committed}</span>
          <span className={light ? "text-zinc-500" : "text-zinc-400"}>
            {tentative}
          </span>
        </>
      ) : (
        <span className={light ? "text-zinc-500" : "text-zinc-400"}>
          {mode === "loading"
            ? "Loading model…"
            : mode === "processing"
              ? "Processing…"
              : mode === "done"
                ? label
                : mode === "canceled"
                  ? "Canceled"
                  : mode === "error"
                    ? label
                    : preview
                      ? "Live speech appears here…"
                      : "Listening…"}
        </span>
      )}
    </div>
  );
}

function HandyCard({
  mode,
  label,
  level,
  committed,
  tentative,
  showText,
  preview,
  onCancel,
}: {
  mode: OverlayMode;
  label: string;
  level: number;
  committed: string;
  tentative: string;
  showText: boolean;
  preview: boolean;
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
    const h = mode === "recording" ? Math.max(3, Math.min(18, 3 + Math.pow(v, 0.7) * 15)) : 3;
    return h;
  });

  return (
    <div
      className="relative flex flex-col overflow-hidden border border-[rgba(128,128,128,0.2)] text-[#fbfbfb] shadow-none"
      style={{
        width,
        borderRadius: radius,
        backgroundColor: "rgba(44, 43, 41, 0.98)",
        transition:
          "width 460ms cubic-bezier(0.22,1,0.36,1), border-radius 460ms cubic-bezier(0.22,1,0.36,1)",
      }}
    >
      {open && (
        <div
          className="flex flex-col justify-end px-[14px] pt-[12px] text-[15px] italic leading-[1.35]"
          style={{
            maxHeight: 64,
            overflow: "hidden",
            maskImage:
              "linear-gradient(to bottom, transparent 0, #000 18px)",
            WebkitMaskImage:
              "linear-gradient(to bottom, transparent 0, #000 18px)",
          }}
        >
          <div className="min-h-0 overflow-hidden">
            <span>{committed.trim()}</span>
            {tentative.trim() && (
              <>
                {committed.trim() ? " " : ""}
                <span>{tentative.trim()}</span>
              </>
            )}
            {mode === "recording" && !preview && (
              <span className="ml-px inline-block h-[1.02em] w-[2px] translate-y-[3px] rounded-[2px] bg-[#f28cbb] align-baseline tv-handy-caret" />
            )}
          </div>
        </div>
      )}
      <div
        className="grid h-10 shrink-0 grid-cols-[minmax(22px,1fr)_auto_minmax(22px,1fr)] items-center px-[10px]"
      >
        <div className="flex items-center justify-self-start pl-[5px]">
          {working ? (
            <span className="block h-[13px] w-[13px] animate-spin rounded-full border-2 border-[rgba(128,128,128,0.2)] border-t-[#f28cbb]" />
          ) : mode === "recording" ? (
            <span className="relative block h-[7px] w-[7px] rounded-full bg-[#f28cbb]">
              <span className="tv-handy-ping absolute inset-0 rounded-full bg-[#f28cbb]/35" />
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
                    mode === "recording"
                      ? "#f28cbb"
                      : "rgba(128,128,128,0.75)",
                }}
              />
            ))}
          </span>
        )}
        <div className="flex items-center gap-[10px] justify-self-end">
          {open && mode === "recording" && !preview && (
            <span className="text-xs tabular-nums text-[#808080]">0:00</span>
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
  language,
  secondaryLanguage,
  showText = true,
  preview = false,
  loudness,
  hexTop = false,
  onStop,
  onCancel,
}: OverlayRenderProps) {
  const primaryLang = (language || "en").toUpperCase();
  const secLang = secondaryLanguage ? secondaryLanguage.toUpperCase() : null;
  const lang =
    secLang && secLang !== primaryLang
      ? `${primaryLang}+${secLang}`
      : primaryLang;
  const hasLive = committed.trim().length > 0 || tentative.trim().length > 0;
  const statusText =
    mode === "recording"
      ? "Listening"
      : mode === "processing"
        ? "Processing…"
        : mode === "loading"
          ? "Loading…"
          : label;

  const stopAction = (e: React.MouseEvent) => {
    e.stopPropagation();
    onStop?.();
  };
  const actionButtonsAllowed =
    !preview && (mode === "recording" || mode === "loading");

  const renderCard = () => {
    switch (style) {
      case "handy_pill":
        return (
          <HandyCard
            mode={mode}
            label={label}
            level={level}
            committed={committed}
            tentative={tentative}
            showText={showText}
            preview={preview}
            onCancel={() => onCancel?.()}
          />
        );

      case "frosted_glass_pill":
        return (
          <div className="flex items-center gap-3 whitespace-nowrap rounded-full border border-white/22 bg-[#141720]/82 px-4 py-2.5 text-zinc-50 ring-1 ring-black/25 shadow-[0_2px_8px_rgba(0,0,0,0.22),inset_0_1px_0_rgba(255,255,255,0.28)] backdrop-blur-xl">
            <StatusDot mode={mode} />
            <WaveBars
              base={[7, 15, 22, 13, 19, 10]}
              level={level}
              mode={mode}
              color="#f8fafc"
            />
            <span className="font-mono text-xs font-medium tabular-nums text-zinc-100">
              {statusText}
            </span>
          </div>
        );

      case "titanium_orb": {
        const dotCls =
          mode === "recording"
            ? "bg-red-500 shadow-[0_0_6px_rgba(239,68,68,0.75)]"
            : mode === "processing"
              ? "bg-sky-400"
              : mode === "loading"
                ? "bg-amber-400"
                : mode === "done"
                  ? "bg-emerald-500"
                  : mode === "error"
                    ? "bg-rose-500"
                    : "bg-zinc-400";
        return (
          <div className="relative flex h-[86px] w-[86px] items-center justify-center">
            <div
              className={`absolute inset-1 rounded-full border-2 ${
                mode === "recording"
                  ? "animate-pulse border-red-500/55 shadow-[0_0_10px_rgba(239,68,68,0.35)]"
                  : mode === "processing"
                    ? "border-sky-400/60"
                    : mode === "done"
                      ? "border-emerald-400/60"
                      : "border-zinc-500/40"
              }`}
            />
            <button
              type="button"
              data-overlay-interactive="true"
              onClick={actionButtonsAllowed ? stopAction : undefined}
              className={`flex h-[62px] w-[62px] items-center justify-center rounded-full border border-white/20 bg-[radial-gradient(circle_at_35%_30%,#27282e,#0b0c0e)] ring-1 ring-black/20 shadow-[0_2px_8px_rgba(0,0,0,0.28)] ${
                actionButtonsAllowed ? "cursor-pointer" : "cursor-default"
              }`}
            >
              <WaveBars
                base={[8, 17, 26, 17, 8]}
                level={level}
                mode={mode}
                color="linear-gradient(180deg,#fff,#9ca3af)"
                w={3.5}
                gap={3}
              />
            </button>
            <span
              className={`absolute right-2.5 top-2.5 h-3 w-3 rounded-full border-2 border-[#0b0c0e] ${dotCls}`}
            />
          </div>
        );
      }

      case "hex_hud":
        return (
          <HexScopeCanvas
            mode={mode}
            level={level}
            loudness={loudness}
            preview={preview}
          />
        );

      case "hex_classic": {
        const active = mode === "recording";
        const processing = mode === "processing" || mode === "loading";
        const failed = mode === "error" || mode === "canceled";
        const stroke = failed
          ? "rgb(255, 97, 79)"
          : processing
            ? "rgb(179, 199, 230)"
            : "rgb(242, 239, 232)";
        const points = Array.from({ length: 41 }).map((_, i) => {
          const x = (i / 40) * 92;
          const t = i / 40;
          const env = Math.sin(Math.PI * t);
          const wave = active
            ? Math.sin(i * 0.9 + level * 10) * Math.max(0.2, level) * 7.2
            : processing
              ? Math.sin(i * 0.6 + 1.4) * 2.4
              : 0;
          const y = 10 - wave * env;
          return `${x.toFixed(1)},${y.toFixed(1)}`;
        });
        return (
          <div
            className="flex items-center justify-center rounded-full"
            style={{
              width: 120,
              height: 36,
              background: "rgba(17,17,20,0.94)",
              boxShadow:
                "inset 0 0 0 1px rgba(255,255,255,0.11), 0 6px 18px rgba(0,0,0,0.5)",
            }}
          >
            <svg width="92" height="20" viewBox="0 0 92 20" aria-hidden="true">
              <polyline
                points={points.join(" ")}
                fill="none"
                stroke={stroke}
                strokeWidth="2.2"
                strokeLinecap="round"
                strokeLinejoin="round"
                opacity={mode === "idle" || mode === "done" ? 0.5 : 0.95}
              />
            </svg>
          </div>
        );
      }

      case "none":
      default:
        return null;
    }
  };

  if (style === "none") return null;
  const isHexStyle = style === "hex_hud" || style === "hex_classic";
  const meta = getOverlayMeta(style);
  const showDrawer =
    !preview && showText && !meta.hasLiveText && hasLive && !isHexStyle;
  const stableTrimmed = committed.trim();
  const stableShown =
    stableTrimmed.length > 96
      ? "…" + stableTrimmed.slice(stableTrimmed.length - 96)
      : stableTrimmed;
  const tentativeTrimmed = tentative.trim();
  const bubbleVisible = isHexStyle && showText && (hasLive || preview);
  const hexCanvasStyle = style === "hex_hud";
  const bubbleOffset = hexCanvasStyle ? -9 : -2;
  const hexBubble =
    isHexStyle && showText ? (
      <div
        style={{
          opacity: bubbleVisible ? 1 : 0,
          transition: "opacity 150ms ease",
          marginBottom: hexTop ? 0 : bubbleOffset,
          marginTop: hexTop ? bubbleOffset : 0,
        }}
        className="pointer-events-none flex h-8 max-w-[552px] items-center justify-center overflow-hidden whitespace-nowrap rounded-full border border-white/10 bg-[#151517]/95 px-[14px] text-[13px] leading-none text-zinc-100 shadow-[0_6px_20px_rgba(0,0,0,0.35)]"
      >
        {bubbleVisible && (
          <span className="min-w-0 overflow-hidden text-ellipsis">
            <span>{stableShown}</span>
            {tentativeTrimmed && (
              <span className="text-zinc-500">
                {stableTrimmed ? " " : ""}
                {tentativeTrimmed}
              </span>
            )}
          </span>
        )}
      </div>
    ) : null;

  return (
    <div
      data-overlay-card="true"
      data-overlay-interactive="true"
      className="flex flex-col items-center gap-2"
      style={hexCanvasStyle || style === "handy_pill" ? { gap: 0 } : undefined}
    >
      {!hexTop ? hexBubble : null}
      {renderCard()}
      {hexTop ? hexBubble : null}
      {showDrawer && (
        <div className="w-[308px] rounded-xl border border-white/22 bg-[#141720]/82 px-3.5 py-2 text-xs text-zinc-50 ring-1 ring-black/25 shadow-[0_2px_8px_rgba(0,0,0,0.22),inset_0_1px_0_rgba(255,255,255,0.22)] backdrop-blur-xl">
          {secLang && secLang !== primaryLang && (
            <div className="mb-1 flex items-center justify-end">
              <span className="rounded bg-sky-500/15 px-1.5 py-0.5 text-[9.5px] font-semibold text-sky-300">
                {lang}
              </span>
            </div>
          )}
          <LiveScrollText
            committed={committed}
            tentative={tentative}
            mode={mode}
            label={label}
            preview={false}
          />
        </div>
      )}
    </div>
  );
}
