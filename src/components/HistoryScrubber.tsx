import { useRef, useState, type KeyboardEvent, type PointerEvent } from "react";

function formatTime(ms: number): string {
  const total = Math.max(0, Math.floor(ms / 1000));
  const minutes = Math.floor(total / 60);
  const seconds = total % 60;
  return `${minutes}:${seconds.toString().padStart(2, "0")}`;
}

export default function HistoryScrubber({
  durationMs,
  positionMs,
  playing,
  onCommit,
}: {
  durationMs: number;
  positionMs: number;
  playing: boolean;
  onCommit: (ms: number) => void;
}) {
  const trackRef = useRef<HTMLDivElement | null>(null);
  const draggingRef = useRef(false);
  const [dragMs, setDragMs] = useState<number | null>(null);
  const [hoverMs, setHoverMs] = useState<number | null>(null);
  const displayMs = Math.max(0, Math.min(durationMs, dragMs ?? positionMs));
  const pct = durationMs > 0 ? (displayMs / durationMs) * 100 : 0;

  const msFromClientX = (clientX: number): number => {
    const el = trackRef.current;
    if (!el || durationMs <= 0) return 0;
    const rect = el.getBoundingClientRect();
    if (rect.width <= 0) return 0;
    const ratio = Math.max(0, Math.min(1, (clientX - rect.left) / rect.width));
    return Math.round(ratio * durationMs);
  };

  const handlePointerDown = (event: PointerEvent<HTMLDivElement>) => {
    if (durationMs <= 0) return;
    event.preventDefault();
    draggingRef.current = true;
    event.currentTarget.setPointerCapture(event.pointerId);
    setDragMs(msFromClientX(event.clientX));
  };

  const handlePointerMove = (event: PointerEvent<HTMLDivElement>) => {
    if (!draggingRef.current) return;
    setDragMs(msFromClientX(event.clientX));
  };

  const finishDrag = (event: PointerEvent<HTMLDivElement>, commit: boolean) => {
    if (!draggingRef.current) return;
    draggingRef.current = false;
    const ms = msFromClientX(event.clientX);
    setDragMs(null);
    if (commit && durationMs > 0) onCommit(ms);
  };

  const handleKeyDown = (event: KeyboardEvent<HTMLDivElement>) => {
    if (durationMs <= 0) return;
    const step = event.shiftKey ? 5000 : 1000;
    let next: number | null = null;
    if (event.key === "ArrowLeft" || event.key === "ArrowDown") {
      next = displayMs - step;
    } else if (event.key === "ArrowRight" || event.key === "ArrowUp") {
      next = displayMs + step;
    } else if (event.key === "Home") {
      next = 0;
    } else if (event.key === "End") {
      next = durationMs;
    }
    if (next === null) return;
    event.preventDefault();
    onCommit(Math.max(0, Math.min(durationMs, next)));
  };

  return (
    <div className="mt-2.5 flex items-center gap-2.5">
      <div
        ref={trackRef}
        role="slider"
        aria-label="Recording position"
        aria-valuemin={0}
        aria-valuemax={Math.max(0, Math.round(durationMs))}
        aria-valuenow={Math.round(displayMs)}
        aria-valuetext={`${formatTime(displayMs)} of ${formatTime(durationMs)}`}
        tabIndex={0}
        onPointerDown={handlePointerDown}
        onPointerMove={(event) => {
          if (durationMs > 0) setHoverMs(msFromClientX(event.clientX));
          handlePointerMove(event);
        }}
        onPointerLeave={() => setHoverMs(null)}
        onPointerUp={(event) => finishDrag(event, true)}
        onPointerCancel={(event) => finishDrag(event, false)}
        onKeyDown={handleKeyDown}
        className="group/scrub relative flex h-5 flex-1 cursor-pointer touch-none items-center outline-none"
      >
        {hoverMs != null && durationMs > 0 && (
          <span
            className="pointer-events-none absolute -top-6 z-20 -translate-x-1/2 rounded border border-zinc-700 bg-[#18181b] px-1.5 py-0.5 font-mono text-[10px] tabular-nums text-zinc-200 shadow-lg"
            style={{ left: `${Math.max(0, Math.min(100, (hoverMs / durationMs) * 100))}%` }}
          >
            {formatTime(hoverMs)}
          </span>
        )}
        <div className="relative h-1.5 w-full rounded-full bg-zinc-800 transition-colors group-hover/scrub:bg-zinc-700/80 group-focus-visible/scrub:ring-2 group-focus-visible/scrub:ring-zinc-500/50">
          <div
            className={`absolute inset-y-0 left-0 rounded-full ${
              playing
                ? "bg-zinc-100 shadow-[0_0_8px_rgba(255,255,255,0.25)]"
                : "bg-zinc-500 group-hover/scrub:bg-zinc-400"
            }`}
            style={{
              width: `${pct}%`,
              transition: dragMs != null ? "none" : "width 90ms linear, background-color 180ms ease",
            }}
          />
          <div
            className={`absolute top-1/2 h-3 w-3 -translate-x-1/2 -translate-y-1/2 rounded-full border shadow-sm ${
              playing
                ? "scale-110 border-zinc-200 bg-zinc-50"
                : "border-zinc-600 bg-zinc-300 group-hover/scrub:scale-110 group-hover/scrub:bg-zinc-100"
            }`}
            style={{
              left: `${pct}%`,
              transition:
                dragMs != null
                  ? "none"
                  : "left 90ms linear, transform 160ms ease, background-color 180ms ease",
            }}
          />
        </div>
      </div>
      <span className="shrink-0 font-mono text-[10px] tabular-nums text-zinc-500">
        {formatTime(displayMs)} / {formatTime(durationMs)}
      </span>
    </div>
  );
}
