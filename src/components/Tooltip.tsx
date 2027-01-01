import type { ReactNode } from "react";

export default function Tooltip({
  text,
  children,
  side = "top",
  className = "",
}: {
  text: string;
  children: ReactNode;
  side?: "top" | "bottom";
  className?: string;
}) {
  return (
    <span className={`group/tt relative inline-flex ${className}`}>
      {children}
      <span
        role="tooltip"
        className={`pointer-events-none absolute left-1/2 z-50 -translate-x-1/2 whitespace-nowrap rounded-md border border-zinc-700/80 bg-[#18181b] px-2 py-1 text-[10.5px] font-medium text-zinc-200 opacity-0 shadow-[0_4px_16px_rgba(0,0,0,0.45)] transition-[opacity,transform] duration-150 ease-out group-hover/tt:opacity-100 ${
          side === "top"
            ? "bottom-full mb-1.5 translate-y-1 group-hover/tt:translate-y-0"
            : "top-full mt-1.5 -translate-y-1 group-hover/tt:translate-y-0"
        }`}
      >
        {text}
      </span>
    </span>
  );
}
