export function Toggle({
  checked,
  onChange,
  disabled = false,
  label,
}: {
  checked: boolean;
  onChange: (next: boolean) => void;
  disabled?: boolean;
  label?: string;
}) {
  return (
    <button
      type="button"
      role="switch"
      aria-checked={checked}
      aria-label={label}
      disabled={disabled}
      onClick={() => onChange(!checked)}
      className={`relative inline-flex h-[22px] w-[40px] shrink-0 items-center rounded-full border transition-colors duration-200 focus:outline-none focus-visible:ring-2 focus-visible:ring-white/40 disabled:cursor-not-allowed disabled:opacity-40 ${
        checked
          ? "border-zinc-100 bg-zinc-100"
          : "border-zinc-700 bg-zinc-900 hover:border-zinc-500"
      }`}
    >
      <span
        className={`pointer-events-none absolute top-1/2 block h-[16px] w-[16px] -translate-y-1/2 rounded-full shadow-[0_1px_3px_rgba(0,0,0,0.45)] transition-all duration-200 ease-out ${
          checked
            ? "left-[20px] bg-zinc-950"
            : "left-[2px] bg-zinc-400"
        }`}
      />
    </button>
  );
}

export function Segmented<T extends string>({
  value,
  options,
  onChange,
  label,
}: {
  value: T;
  options: Array<{ value: T; label: string }>;
  onChange: (next: T) => void;
  label?: string;
}) {
  return (
    <div
      role="group"
      aria-label={label}
      className="inline-flex items-center rounded-lg border border-zinc-800 bg-[#0b0c0e] p-0.5 text-[11px]"
    >
      {options.map((option) => {
        const active = value === option.value;
        return (
          <button
            key={option.value}
            type="button"
            onClick={() => onChange(option.value)}
            aria-pressed={active}
            className={`rounded-md px-2.5 py-1 transition ${
              active
                ? "bg-zinc-100 font-semibold text-zinc-950 shadow-[0_1px_2px_rgba(0,0,0,0.4)]"
                : "text-zinc-400 hover:text-zinc-100"
            }`}
          >
            {option.label}
          </button>
        );
      })}
    </div>
  );
}
