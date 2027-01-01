import Tooltip from "./Tooltip";
import type { TimedWord } from "../types";

function formatClock(ms: number) {
  const total = Math.max(0, ms) / 1000;
  const minutes = Math.floor(total / 60);
  const seconds = total - minutes * 60;
  return `${minutes}:${seconds.toFixed(1).padStart(4, "0")}`;
}

export default function TimedText({ words }: { words: TimedWord[] }) {
  if (words.length === 0) return null;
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
          <span className="mt-0.5 h-fit w-11 shrink-0 rounded bg-zinc-800/80 px-1.5 py-0.5 text-center font-mono text-[10px] tabular-nums text-zinc-400">
            {formatClock(segment.startMs)}
          </span>
          <p className="min-w-0 flex-1 whitespace-pre-wrap break-words text-sm leading-relaxed text-zinc-100">
            {segment.words.map((word, wordIndex) => (
              <span key={wordIndex}>
                {wordIndex > 0 && !word.join ? " " : ""}
                <Tooltip text={`${formatClock(word.startMs)} – ${formatClock(word.endMs)}`}>
                  <span className="cursor-default">{word.text}</span>
                </Tooltip>
              </span>
            ))}
          </p>
        </div>
      ))}
    </div>
  );
}
