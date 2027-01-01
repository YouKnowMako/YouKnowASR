import type { TimedWord } from "../types";

function formatClock(ms: number) {
  const total = Math.max(0, ms) / 1000;
  const minutes = Math.floor(total / 60);
  const seconds = total - minutes * 60;
  return `${minutes}:${seconds.toFixed(1).padStart(4, "0")}`;
}

export default function TimedText({
  words,
  fallbackText,
  onSeek,
  activeMs,
}: {
  words: TimedWord[];
  fallbackText?: string;
  onSeek?: (ms: number) => void;
  activeMs?: number | null;
}) {
  if (words.length === 0) {
    return fallbackText ? (
      <p className="whitespace-pre-wrap break-words text-sm leading-relaxed text-zinc-100">
        {fallbackText}
      </p>
    ) : null;
  }
  const segments: { startMs: number; endMs: number; words: TimedWord[] }[] = [];
  for (const word of words) {
    const last = segments[segments.length - 1];
    if (last && word.startMs - last.endMs <= 700) {
      last.words.push(word);
      last.endMs = Math.max(last.endMs, word.endMs);
    } else {
      segments.push({ startMs: word.startMs, endMs: word.endMs, words: [word] });
    }
  }
  return (
    <div className="flex flex-col gap-2">
      {segments.map((segment, index) => (
        <div key={index} className="flex gap-3">
          <button
            type="button"
            onClick={() => onSeek?.(segment.startMs)}
            disabled={!onSeek}
            className={`mt-0.5 h-fit w-11 shrink-0 rounded px-1.5 py-0.5 text-center font-mono text-[10px] tabular-nums transition ${
              onSeek
                ? "cursor-pointer bg-zinc-800/80 text-zinc-400 hover:bg-zinc-700 hover:text-zinc-100"
                : "bg-zinc-800/80 text-zinc-400"
            }`}
            title={onSeek ? `Jump to ${formatClock(segment.startMs)}` : undefined}
          >
            {formatClock(segment.startMs)}
          </button>
          <p className="min-w-0 flex-1 whitespace-pre-wrap break-words text-sm leading-relaxed text-zinc-100">
            {segment.words.map((word, wordIndex) => {
              const active =
                activeMs != null &&
                activeMs >= word.startMs &&
                activeMs <= word.endMs;
              return (
                <span key={wordIndex}>
                  {wordIndex > 0 && !word.join ? " " : ""}
                  <span
                    className={`group/word relative inline-block rounded-[3px] transition-colors ${
                      onSeek ? "cursor-pointer" : ""
                    } ${active ? "bg-sky-400/20 text-sky-100" : "hover:bg-white/8"}`}
                    onClick={() => onSeek?.(word.startMs)}
                  >
                    {word.text}
                    <span className="pointer-events-none absolute bottom-full left-1/2 z-50 mb-1.5 hidden -translate-x-1/2 whitespace-nowrap rounded-md border border-zinc-700/80 bg-[#18181b] px-2 py-1 font-mono text-[10px] tabular-nums text-zinc-200 shadow-[0_4px_16px_rgba(0,0,0,0.45)] group-hover/word:block">
                      {formatClock(word.startMs)} – {formatClock(word.endMs)}
                    </span>
                  </span>
                </span>
              );
            })}
          </p>
        </div>
      ))}
    </div>
  );
}
