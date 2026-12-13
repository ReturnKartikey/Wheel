import { Check, ChevronDown } from "lucide-react";
import {
  useCallback,
  useEffect,
  useId,
  useLayoutEffect,
  useRef,
  useState,
} from "react";
import { createPortal } from "react-dom";

export interface SelectOption<T extends string = string> {
  value: T;
  label: string;
}

interface CustomSelectProps<T extends string = string> {
  id?: string;
  value: T;
  options: readonly SelectOption<T>[];
  onChange: (value: T) => void;
  ariaLabel?: string;
  placement?: "auto" | "top" | "bottom";
  align?: "left" | "right";
  variant?: "control" | "inline";
  className?: string;
}

interface MenuCoords {
  left: number;
  top?: number;
  bottom?: number;
  minWidth: number;
  direction: "top" | "bottom";
}

export function CustomSelect<T extends string = string>({
  id,
  value,
  options,
  onChange,
  ariaLabel,
  placement = "auto",
  align = "right",
  variant = "control",
  className = "",
}: CustomSelectProps<T>) {
  const [open, setOpen] = useState(false);
  const [activeIndex, setActiveIndex] = useState(() =>
    Math.max(
      0,
      options.findIndex((o) => o.value === value)
    )
  );
  const [coords, setCoords] = useState<MenuCoords | null>(null);

  const triggerRef = useRef<HTMLButtonElement | null>(null);
  const menuRef = useRef<HTMLDivElement | null>(null);
  const listboxId = useId();

  const selectedOption =
    options.find((o) => o.value === value) ?? options[0];

  const updatePosition = useCallback(() => {
    const el = triggerRef.current;
    if (!el) return;
    const rect = el.getBoundingClientRect();
    const estimatedHeight = Math.min(options.length * 36 + 10, 260);
    const spaceBelow = window.innerHeight - rect.bottom;
    const spaceAbove = rect.top;

    const direction: "top" | "bottom" =
      placement === "top"
        ? "top"
        : placement === "bottom"
          ? "bottom"
          : spaceBelow < estimatedHeight + 12 && spaceAbove > spaceBelow
            ? "top"
            : "bottom";

    const minWidth = Math.max(rect.width, 168);
    let left = align === "right" ? rect.right - minWidth : rect.left;
    left = Math.max(8, Math.min(left, window.innerWidth - minWidth - 8));

    if (direction === "top") {
      setCoords({
        left,
        bottom: window.innerHeight - rect.top + 6,
        minWidth,
        direction,
      });
    } else {
      setCoords({
        left,
        top: rect.bottom + 6,
        minWidth,
        direction,
      });
    }
  }, [align, options.length, placement]);

  useLayoutEffect(() => {
    if (!open) {
      setCoords(null);
      return;
    }
    const idx = options.findIndex((o) => o.value === value);
    setActiveIndex(idx >= 0 ? idx : 0);
    updatePosition();
  }, [open, options, updatePosition, value]);

  useEffect(() => {
    if (!open) return;

    const onDocMouseDown = (e: MouseEvent) => {
      const target = e.target as Node | null;
      if (!target) return;
      if (triggerRef.current?.contains(target)) return;
      if (menuRef.current?.contains(target)) return;
      setOpen(false);
    };

    const onWindowBlur = () => setOpen(false);
    const onResize = () => updatePosition();
    const onScroll = (e: Event) => {
      if (menuRef.current && e.target instanceof Node && menuRef.current.contains(e.target)) {
        return;
      }
      setOpen(false);
    };

    document.addEventListener("mousedown", onDocMouseDown);
    window.addEventListener("blur", onWindowBlur);
    window.addEventListener("resize", onResize);
    window.addEventListener("scroll", onScroll, true);
    return () => {
      document.removeEventListener("mousedown", onDocMouseDown);
      window.removeEventListener("blur", onWindowBlur);
      window.removeEventListener("resize", onResize);
      window.removeEventListener("scroll", onScroll, true);
    };
  }, [open, updatePosition]);

  const commit = (optionValue: T) => {
    setOpen(false);
    if (optionValue !== value) {
      onChange(optionValue);
    }
    triggerRef.current?.focus();
  };

  const handleKeyDown = (e: React.KeyboardEvent<HTMLButtonElement>) => {
    if (!open) {
      if (e.key === "ArrowDown" || e.key === "ArrowUp" || e.key === "Enter" || e.key === " ") {
        e.preventDefault();
        setOpen(true);
      }
      return;
    }

    if (e.key === "Escape") {
      e.preventDefault();
      e.stopPropagation();
      setOpen(false);
      triggerRef.current?.focus();
      return;
    }

    if (e.key === "ArrowDown") {
      e.preventDefault();
      setActiveIndex((prev) => (prev + 1) % options.length);
      return;
    }

    if (e.key === "ArrowUp") {
      e.preventDefault();
      setActiveIndex((prev) => (prev - 1 + options.length) % options.length);
      return;
    }

    if (e.key === "Home") {
      e.preventDefault();
      setActiveIndex(0);
      return;
    }

    if (e.key === "End") {
      e.preventDefault();
      setActiveIndex(options.length - 1);
      return;
    }

    if (e.key === "Enter" || e.key === " ") {
      e.preventDefault();
      const picked = options[activeIndex];
      if (picked) commit(picked.value);
      return;
    }

    if (e.key === "Tab") {
      setOpen(false);
    }
  };

  const triggerBase =
    variant === "inline"
      ? "inline-flex items-center justify-between gap-2 bg-transparent font-medium text-[var(--ot-ink)] cursor-pointer rounded-[5px] px-1.5 py-0.5 -mr-1 ot-btn"
      : "inline-flex items-center justify-between gap-2.5 px-3.5 py-2 rounded-[6px] text-[13px] font-medium border border-[var(--ot-control-border)] bg-[var(--ot-control)] text-[var(--ot-ink)] ot-btn ot-btn-secondary cursor-pointer";

  const transformOrigin = coords
    ? `${coords.direction === "top" ? "bottom" : "top"} ${align === "right" ? "right" : "left"}`
    : "top right";

  return (
    <>
      <button
        ref={triggerRef}
        id={id}
        type="button"
        role="combobox"
        aria-haspopup="listbox"
        aria-expanded={open}
        aria-controls={open ? listboxId : undefined}
        aria-label={ariaLabel}
        onMouseDown={(e) => {
          if (e.button !== 0) return;
          e.preventDefault();
          triggerRef.current?.focus();
          setOpen((prev) => !prev);
        }}
        onKeyDown={handleKeyDown}
        className={`${triggerBase} ${open && variant === "control" ? "border-[var(--ot-accent)]" : ""} ${className}`}
      >
        <span className="truncate">{selectedOption?.label ?? ""}</span>
        <ChevronDown
          size={14}
          strokeWidth={2}
          className={`shrink-0 text-[var(--ot-ink-muted)] transition-transform duration-150 ${
            open ? "rotate-180 text-[var(--ot-ink)]" : ""
          }`}
          style={{ transitionTimingFunction: "cubic-bezier(0.2, 0, 0, 1)" }}
        />
      </button>

      {open &&
        coords &&
        createPortal(
          <div
            ref={menuRef}
            id={listboxId}
            role="listbox"
            aria-label={ariaLabel}
            className="fixed z-[9999] p-1 rounded-[8px] border border-[var(--ot-card-border)] bg-[var(--ot-card)] text-[var(--ot-ink)] shadow-[0_12px_32px_rgba(0,0,0,0.34)] ot-select-menu max-h-[260px] overflow-y-auto"
            style={{
              left: `${coords.left}px`,
              ...(coords.top !== undefined ? { top: `${coords.top}px` } : {}),
              ...(coords.bottom !== undefined ? { bottom: `${coords.bottom}px` } : {}),
              minWidth: `${coords.minWidth}px`,
              transformOrigin,
            }}
          >
            {options.map((opt, idx) => {
              const selected = opt.value === value;
              const active = idx === activeIndex;
              return (
                <button
                  key={opt.value}
                  type="button"
                  role="option"
                  aria-selected={selected}
                  onMouseEnter={() => setActiveIndex(idx)}
                  onMouseDown={(e) => {
                    if (e.button !== 0) return;
                    e.preventDefault();
                    commit(opt.value);
                  }}
                  className={`w-full px-3 py-2 rounded-[6px] text-left text-[13px] font-medium flex items-center justify-between gap-3 transition-colors duration-100 ${
                    selected
                      ? "bg-[var(--ot-accent-soft)] text-[var(--ot-accent-text)]"
                      : active
                        ? "bg-[var(--ot-surface-high)] text-[var(--ot-ink)]"
                        : "text-[var(--ot-ink)]"
                  }`}
                >
                  <span className="truncate">{opt.label}</span>
                  {selected && (
                    <Check size={14} strokeWidth={2.25} className="shrink-0 text-[var(--ot-accent)]" />
                  )}
                </button>
              );
            })}
          </div>,
          document.body
        )}
    </>
  );
}
