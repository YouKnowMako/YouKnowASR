import { useLayoutEffect, useRef, useState, type ReactNode } from "react";

export default function CollapsibleText({
  expanded,
  collapsedHeight = 66,
  children,
}: {
  expanded: boolean;
  collapsedHeight?: number;
  children: ReactNode;
}) {
  const innerRef = useRef<HTMLDivElement | null>(null);
  const [fullHeight, setFullHeight] = useState<number>(collapsedHeight);

  useLayoutEffect(() => {
    const el = innerRef.current;
    if (!el) return;
    const update = () => {
      const next = el.scrollHeight;
      if (next > 0) setFullHeight(next);
    };
    update();
    if (typeof ResizeObserver === "undefined") return;
    const ro = new ResizeObserver(update);
    ro.observe(el);
    return () => ro.disconnect();
  }, [children]);

  return (
    <div
      className="relative overflow-hidden"
      style={{
        maxHeight: expanded ? fullHeight : collapsedHeight,
        transition: "max-height 340ms cubic-bezier(0.22,1,0.36,1)",
      }}
    >
      <div ref={innerRef}>{children}</div>
      <div
        className={`pointer-events-none absolute inset-x-0 bottom-0 h-8 bg-gradient-to-t from-[#111216] to-transparent transition-opacity duration-300 ${
          expanded ? "opacity-0" : "opacity-100"
        }`}
      />
    </div>
  );
}
