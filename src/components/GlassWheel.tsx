import React, { useEffect, useId, useRef } from "react";
import type { RadialItem, WheelStyle } from "../types/models";
import { SymbolIcon } from "./icons";

interface GlassWheelProps {
  items: RadialItem[];
  highlighted: number | null;
  title: string;
  emptyMessage: string;
  emptyDetail: string;
  interactive?: boolean;
  size?: number;
  wheelStyle?: WheelStyle;
  showHubHints?: boolean;
  onHover?: (index: number | null) => void;
  onSelect?: (index: number) => void;
  onCancel?: () => void;
}

function wedgePath(
  cx: number,
  cy: number,
  r0: number,
  r1: number,
  gap: number,
  index: number,
  count: number,
  roundedPetals = false
): string {
  if (count <= 1) {
    // Full annulus ring with odd-even cutout
    return [
      `M ${cx + r1} ${cy}`,
      `A ${r1} ${r1} 0 1 0 ${cx - r1} ${cy}`,
      `A ${r1} ${r1} 0 1 0 ${cx + r1} ${cy} Z`,
      `M ${cx + r0} ${cy}`,
      `A ${r0} ${r0} 0 1 1 ${cx - r0} ${cy}`,
      `A ${r0} ${r0} 0 1 1 ${cx + r0} ${cy} Z`,
    ].join(" ");
  }

  const slice = (2 * Math.PI) / count;
  const startAngle = -Math.PI / 2 + slice * index - slice / 2;
  const endAngle = startAngle + slice;

  const halfGap = gap * 0.5;
  const wantedCorner = roundedPetals ? (count > 8 ? 16 : 22) : (count > 8 ? 10 : 14);
  const limit = (r0 * Math.sin(slice * 0.34) - halfGap) / Math.max(0.01, 1 - Math.sin(slice * 0.34));
  const k = Math.max(4, Math.min(wantedCorner, limit));

  const phiOuter = Math.asin(Math.min(0.45, (k + halfGap) / Math.max(1, r1 - k)));
  const phiInner = Math.asin(Math.min(0.45, (k + halfGap) / Math.max(1, r0 + k)));

  const pt = (r: number, a: number) => [cx + Math.cos(a) * r, cy + Math.sin(a) * r];

  const [o1x, o1y] = pt(r1, startAngle + phiOuter);
  const [o2x, o2y] = pt(r1, endAngle - phiOuter);
  const [i2x, i2y] = pt(r0, endAngle - phiInner);
  const [i1x, i1y] = pt(r0, startAngle + phiInner);

  const [o2cx, o2cy] = pt(r1 - k, endAngle - phiOuter);
  const [o2tx, o2ty] = [
    o2cx + Math.cos(endAngle) * k,
    o2cy + Math.sin(endAngle) * k,
  ];
  const [i2cx, i2cy] = pt(r0 + k, endAngle - phiInner);
  const [i2tx, i2ty] = [
    i2cx + Math.cos(endAngle) * k,
    i2cy + Math.sin(endAngle) * k,
  ];

  // Simplified crisp rounded sector via quadratic corner curves
  const [cO2x, cO2y] = pt(r1, endAngle - halfGap / r1);
  const [eO2x, eO2y] = pt(r1 - k, endAngle - halfGap / r1);
  const [eI2x, eI2y] = pt(r0 + k, endAngle - halfGap / r0);
  const [cI2x, cI2y] = pt(r0, endAngle - halfGap / r0);

  const [cI1x, cI1y] = pt(r0, startAngle + halfGap / r0);
  const [eI1x, eI1y] = pt(r0 + k, startAngle + halfGap / r0);
  const [eO1x, eO1y] = pt(r1 - k, startAngle + halfGap / r1);
  const [cO1x, cO1y] = pt(r1, startAngle + halfGap / r1);

  void o2tx;
  void o2ty;
  void i2tx;
  void i2ty;

  const largeArc = endAngle - startAngle - 2 * phiOuter > Math.PI ? 1 : 0;
  const largeArcIn = endAngle - startAngle - 2 * phiInner > Math.PI ? 1 : 0;

  return [
    `M ${o1x.toFixed(2)} ${o1y.toFixed(2)}`,
    `A ${r1} ${r1} 0 ${largeArc} 1 ${o2x.toFixed(2)} ${o2y.toFixed(2)}`,
    `Q ${cO2x.toFixed(2)} ${cO2y.toFixed(2)} ${eO2x.toFixed(2)} ${eO2y.toFixed(2)}`,
    `L ${eI2x.toFixed(2)} ${eI2y.toFixed(2)}`,
    `Q ${cI2x.toFixed(2)} ${cI2y.toFixed(2)} ${i2x.toFixed(2)} ${i2y.toFixed(2)}`,
    `A ${r0} ${r0} 0 ${largeArcIn} 0 ${i1x.toFixed(2)} ${i1y.toFixed(2)}`,
    `Q ${cI1x.toFixed(2)} ${cI1y.toFixed(2)} ${eI1x.toFixed(2)} ${eI1y.toFixed(2)}`,
    `L ${eO1x.toFixed(2)} ${eO1y.toFixed(2)}`,
    `Q ${cO1x.toFixed(2)} ${cO1y.toFixed(2)} ${o1x.toFixed(2)} ${o1y.toFixed(2)}`,
    "Z",
  ].join(" ");
}

export function GlassWheel({
  items,
  highlighted,
  title,
  emptyMessage,
  emptyDetail,
  interactive = true,
  size = 380,
  wheelStyle = "precisionDial",
  showHubHints = true,
  onHover,
  onSelect,
  onCancel,
}: GlassWheelProps) {
  const containerRef = useRef<HTMLDivElement>(null);
  const rawUid = useId().replace(/:/g, "");
  const idleGradId = `ot-wedge-idle-${rawUid}`;
  const sheenGradId = `ot-wedge-sheen-${rawUid}`;
  const activeGradId = `ot-wedge-active-${rawUid}`;
  const rimStrokeId = `ot-wedge-rim-${rawUid}`;
  const haloGradId = `ot-wedge-halo-${rawUid}`;
  const shadowFilterId = `ot-wedge-shadow-${rawUid}`;
  const glowFilterId = `ot-wedge-glow-${rawUid}`;
  const cx = 190;
  const cy = 190;
  const innerR = 64;
  const outerR = 150;
  const roundedPetals = wheelStyle === "roundedPetals";
  const gap = roundedPetals ? 9 : 4;
  const dense = items.length > 8;
  const labelRadius = innerR + (outerR - innerR) * 0.56;

  useEffect(() => {
    if (!interactive) return;
    const onKey = (e: KeyboardEvent) => {
      if (e.key === "Escape") {
        e.preventDefault();
        onCancel?.();
      } else if (e.key === "Enter" && highlighted !== null && items[highlighted]) {
        e.preventDefault();
        onSelect?.(highlighted);
      } else if ((e.key === "ArrowRight" || e.key === "ArrowDown") && items.length > 0) {
        e.preventDefault();
        const next = highlighted === null ? 0 : (highlighted + 1) % items.length;
        onHover?.(next);
      } else if ((e.key === "ArrowLeft" || e.key === "ArrowUp") && items.length > 0) {
        e.preventDefault();
        const next =
          highlighted === null ? items.length - 1 : (highlighted - 1 + items.length) % items.length;
        onHover?.(next);
      }
    };
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  }, [interactive, highlighted, items, onCancel, onHover, onSelect]);

  const hitTestPoint = (clientX: number, clientY: number): number | null => {
    const rect = containerRef.current?.getBoundingClientRect();
    if (!rect || items.length === 0) return null;
    const scale = 380 / rect.width;
    const lx = (clientX - rect.left) * scale - cx;
    const ly = (clientY - rect.top) * scale - cy;
    const dist = Math.hypot(lx, ly);
    if (dist < innerR || dist > outerR + 26) return null;
    const slice = (2 * Math.PI) / items.length;
    let angle = Math.atan2(ly, lx) + Math.PI / 2 + slice / 2;
    while (angle < 0) angle += 2 * Math.PI;
    while (angle >= 2 * Math.PI) angle -= 2 * Math.PI;
    return Math.min(items.length - 1, Math.floor(angle / slice));
  };

  const handleMouseMove = (e: React.MouseEvent) => {
    if (!interactive) return;
    onHover?.(hitTestPoint(e.clientX, e.clientY));
  };

  const handleMouseDown = (e: React.MouseEvent) => {
    if (!interactive) return;
    const idx = hitTestPoint(e.clientX, e.clientY);
    if (idx !== null) {
      onSelect?.(idx);
    } else if (e.target === containerRef.current) {
      onCancel?.();
    }
  };

  return (
    <div
      ref={containerRef}
      className="relative select-none ot-wheel-enter"
      style={{ width: size, height: size }}
      onMouseMove={handleMouseMove}
      onMouseLeave={() => interactive && onHover?.(null)}
      onMouseDown={handleMouseDown}
      role="listbox"
      aria-label={title}
    >
      {items.length === 0 ? (
        <div className="absolute inset-0 flex items-center justify-center p-4">
          <div
            className="px-5 py-3 rounded-2xl text-center max-w-[300px]"
            style={{
              background:
                "linear-gradient(180deg, rgba(255,255,255,0.24) 0%, rgba(22,25,32,0.56) 100%)",
              backdropFilter: "blur(20px) saturate(160%)",
              border: "1px solid rgba(255,255,255,0.38)",
              color: "#ffffff",
              boxShadow:
                "inset 0 1px 0 rgba(255,255,255,0.48), 0 14px 36px rgba(0,0,0,0.32)",
            }}
          >
            <div
              className="text-[13px] font-semibold"
              style={{ textShadow: "0 1px 2px rgba(0,0,0,0.5)" }}
            >
              {emptyMessage}
            </div>
            {emptyDetail && (
              <div className="text-[11px] ot-mono text-white/80 truncate mt-0.5">{emptyDetail}</div>
            )}
          </div>
        </div>
      ) : (
        <svg viewBox="0 0 380 380" className="w-full h-full overflow-visible">
          <defs>
            {/* Smoked Liquid Glass base fill (translucent so backdrop shows through) */}
            <linearGradient id={idleGradId} x1="0" y1="0" x2="1" y2="1">
              <stop offset="0%" stopColor="rgba(42, 46, 56, 0.44)" />
              <stop offset="50%" stopColor="rgba(24, 27, 34, 0.32)" />
              <stop offset="100%" stopColor="rgba(16, 18, 24, 0.46)" />
            </linearGradient>
            {/* Specular top-down Liquid Glass reflection layer */}
            <linearGradient id={sheenGradId} x1="0" y1="0" x2="0" y2="1">
              <stop offset="0%" stopColor="rgba(255, 255, 255, 0.30)" />
              <stop offset="42%" stopColor="rgba(255, 255, 255, 0.06)" />
              <stop offset="100%" stopColor="rgba(255, 255, 255, 0.00)" />
            </linearGradient>
            {/* Liquid Accent Glass active wedge */}
            <linearGradient id={activeGradId} x1="0" y1="0" x2="1" y2="1">
              <stop offset="0%" stopColor="var(--ot-accent-hover, #f79667)" stopOpacity="0.90" />
              <stop offset="52%" stopColor="var(--ot-accent, #f4844e)" stopOpacity="0.86" />
              <stop offset="100%" stopColor="var(--ot-accent, #f4844e)" stopOpacity="0.94" />
            </linearGradient>
            {/* Prismatic specular rim gradient */}
            <linearGradient id={rimStrokeId} x1="0" y1="0" x2="1" y2="1">
              <stop offset="0%" stopColor="rgba(255, 255, 255, 0.68)" />
              <stop offset="50%" stopColor="rgba(255, 255, 255, 0.16)" />
              <stop offset="100%" stopColor="rgba(255, 255, 255, 0.44)" />
            </linearGradient>
            {/* Outer frosted halo */}
            <radialGradient id={haloGradId} cx="50%" cy="50%" r="50%">
              <stop offset="60%" stopColor="rgba(255, 255, 255, 0.03)" />
              <stop offset="88%" stopColor="rgba(255, 255, 255, 0.13)" />
              <stop offset="100%" stopColor="rgba(255, 255, 255, 0.06)" />
            </radialGradient>
            <filter id={shadowFilterId} x="-22%" y="-22%" width="144%" height="144%">
              <feDropShadow dx="0" dy="5" stdDeviation="6" floodColor="rgba(0,0,0,0.28)" />
            </filter>
            <filter id={glowFilterId} x="-26%" y="-26%" width="152%" height="152%">
              <feDropShadow dx="0" dy="5" stdDeviation="6" floodColor="var(--ot-accent-glow, rgba(244, 132, 78, 0.24))" />
            </filter>
          </defs>

          {/* Outer refractive Liquid Glass torus */}
          <circle
            cx={cx}
            cy={cy}
            r={outerR + 8}
            fill={`url(#${haloGradId})`}
            stroke={`url(#${rimStrokeId})`}
            strokeWidth="1.15"
          />

          {/* Subtle inner glass refraction ring */}
          <circle
            cx={cx}
            cy={cy}
            r={innerR - 4}
            fill="none"
            stroke="rgba(255, 255, 255, 0.22)"
            strokeWidth="0.9"
          />

          {items.map((item, index) => {
            const selected = highlighted === index;
            const d = wedgePath(cx, cy, innerR, outerR, gap, index, items.length, roundedPetals);
            const slice = (2 * Math.PI) / items.length;
            const midAngle = -Math.PI / 2 + slice * index;
            const lx = cx + Math.cos(midAngle) * labelRadius;
            const ly = cy + Math.sin(midAngle) * labelRadius;
            const liftDist = roundedPetals ? 7 : 5;
            const liftX = selected ? Math.cos(midAngle) * liftDist : 0;
            const liftY = selected ? Math.sin(midAngle) * liftDist : 0;

            return (
              <g
                key={item.id}
                transform={`translate(${liftX}, ${liftY}) ${
                  selected ? `translate(${cx},${cy}) scale(1.032) translate(${-cx},${-cy})` : ""
                }`}
                style={{
                  transition: "transform 160ms cubic-bezier(0.2, 0, 0, 1)",
                  cursor: interactive ? "pointer" : "default",
                }}
                filter={selected ? `url(#${glowFilterId})` : `url(#${shadowFilterId})`}
              >
                {/* Translucent Liquid Glass base */}
                <path
                  d={d}
                  fill={selected ? `url(#${activeGradId})` : `url(#${idleGradId})`}
                  fillRule="evenodd"
                />
                {/* Top specular glass sheen */}
                <path
                  d={d}
                  fill={`url(#${sheenGradId})`}
                  fillRule="evenodd"
                  stroke={selected ? "rgba(255, 232, 214, 0.88)" : `url(#${rimStrokeId})`}
                  strokeWidth={selected ? "1.6" : "1.15"}
                />
                <foreignObject
                  x={lx - 38}
                  y={ly - 22}
                  width={76}
                  height={44}
                  className="pointer-events-none"
                >
                  <div
                    className="w-full h-full flex flex-col items-center justify-center text-center leading-none"
                    style={{
                      color: selected ? "var(--ot-on-accent, #181715)" : "#ffffff",
                      textShadow: selected ? "none" : "0 1px 2px rgba(0,0,0,0.68)",
                    }}
                  >
                    <SymbolIcon name={item.symbol} size={dense ? 14 : 17} />
                    <span
                      className="mt-1 font-semibold tracking-tight truncate max-w-[70px]"
                      style={{ fontSize: dense ? 9.5 : 10.5 }}
                    >
                      {item.label}
                    </span>
                  </div>
                </foreignObject>
              </g>
            );
          })}
        </svg>
      )}

      {/* Center Liquid Glass Hub Lens */}
      {items.length > 0 && showHubHints && (
        <div className="absolute inset-0 flex items-center justify-center pointer-events-none">
          <div
            className="px-3.5 h-[34px] max-w-[116px] rounded-full flex items-center justify-center"
            style={{
              background:
                "linear-gradient(180deg, rgba(255,255,255,0.28) 0%, rgba(28,32,40,0.48) 100%)",
              backdropFilter: "blur(18px) saturate(165%)",
              border: "1px solid rgba(255,255,255,0.46)",
              boxShadow:
                "inset 0 1px 0 rgba(255,255,255,0.58), 0 6px 20px rgba(0,0,0,0.32)",
              color: "#ffffff",
              textShadow: "0 1px 2px rgba(0,0,0,0.55)",
            }}
          >
            <span className="text-[11.5px] font-semibold tracking-tight truncate">{title}</span>
          </div>
        </div>
      )}
    </div>
  );
}
