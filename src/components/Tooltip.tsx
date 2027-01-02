import { useState, type ReactNode } from "react";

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
  const [open, setOpen] = useState(false);

  return (
    <span
      className={`group/tt relative inline-flex ${className}`}
      onMouseEnter={() => setOpen(true)}
      onMouseLeave={() => setOpen(false)}
      onFocus={(event) => {
        if (
          event.target instanceof HTMLElement &&
          event.target.matches(":focus-visible")
        ) {
          setOpen(true);
        }
      }}
      onBlur={() => setOpen(false)}
    >
      {children}
      <span
        role="tooltip"
        className={`pointer-events-none absolute left-1/2 z-50 -translate-x-1/2 whitespace-nowrap rounded-md border border-zinc-700/80 bg-[#18181b] px-2 py-1 text-[10.5px] font-medium text-zinc-200 shadow-[0_4px_16px_rgba(0,0,0,0.45)] ${
          open ? "block" : "hidden"
        } ${side === "top" ? "bottom-full mb-1.5" : "top-full mt-1.5"}`}
      >
        {text}
      </span>
    </span>
  );
}
