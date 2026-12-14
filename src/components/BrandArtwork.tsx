import { FileText, Image as ImageIcon, Info, RefreshCw, AudioLines, Paintbrush } from "lucide-react";

export function BrandLogo({ size = 40, className = "" }: { size?: number; className?: string }) {
  return (
    <svg
      xmlns="http://www.w3.org/2000/svg"
      viewBox="0 0 512 512"
      width={size}
      height={size}
      fill="none"
      className={className}
      aria-label="Wheel icon"
    >
      <rect x="24" y="24" width="464" height="464" rx="104" fill="#FFFFFF" stroke="#D6D3CB" strokeWidth="6" />
      <path d="M 256 108 A 148 148 0 0 1 404 256 L 292 256 A 36 36 0 0 0 256 220 Z" fill="#FF5E1A" />
      <circle cx="256" cy="256" r="148" stroke="#181715" strokeWidth="14" />
      <circle cx="256" cy="256" r="36" stroke="#181715" strokeWidth="14" />
      <g stroke="#181715" strokeWidth="11" strokeLinecap="butt">
        <line x1="256" y1="108" x2="256" y2="220" />
        <line x1="360.65" y1="151.35" x2="281.46" y2="230.54" />
        <line x1="404" y1="256" x2="292" y2="256" />
        <line x1="360.65" y1="360.65" x2="281.46" y2="281.46" />
        <line x1="256" y1="404" x2="256" y2="292" />
        <line x1="151.35" y1="360.65" x2="230.54" y2="281.46" />
        <line x1="108" y1="256" x2="220" y2="256" />
        <line x1="151.35" y1="151.35" x2="230.54" y2="230.54" />
      </g>
    </svg>
  );
}

export function BrandHeroTile({ className = "" }: { className?: string }) {
  return (
    <div
      className={`w-[172px] h-[96px] shrink-0 rounded-t-[10px] overflow-hidden select-none ${className}`}
      style={{
        WebkitMaskImage: "linear-gradient(to bottom, #000 0%, #000 60%, transparent 100%)",
        maskImage: "linear-gradient(to bottom, #000 0%, #000 60%, transparent 100%)",
      }}
      aria-hidden="true"
    >
      <svg
        xmlns="http://www.w3.org/2000/svg"
        viewBox="0 0 172 96"
        width="172"
        height="96"
        fill="none"
        className="w-full h-full block"
      >
        <rect x="0" y="0" width="172" height="96" rx="10" fill="#FFFFFF" />
        <g transform="translate(86, 44) scale(0.195)">
          <path d="M 0 -148 A 148 148 0 0 1 148 0 L 36 0 A 36 36 0 0 0 0 -36 Z" fill="#FF5E1A" />
          <circle cx="0" cy="0" r="148" stroke="#181715" strokeWidth="14" />
          <circle cx="0" cy="0" r="36" stroke="#181715" strokeWidth="14" />
          <g stroke="#181715" strokeWidth="11" strokeLinecap="butt">
            <line x1="0" y1="-148" x2="0" y2="-36" />
            <line x1="104.65" y1="-104.65" x2="25.46" y2="-25.46" />
            <line x1="148" y1="0" x2="36" y2="0" />
            <line x1="104.65" y1="104.65" x2="25.46" y2="25.46" />
            <line x1="0" y1="148" x2="0" y2="36" />
            <line x1="-104.65" y1="104.65" x2="-25.46" y2="25.46" />
            <line x1="-148" y1="0" x2="-36" y2="0" />
            <line x1="-104.65" y1="-104.65" x2="-25.46" y2="-25.46" />
          </g>
        </g>
      </svg>
    </div>
  );
}

export type SettingsTab = "general" | "appearance" | "conversion" | "about";

export function FileOrbitGraphic({ tab }: { tab: SettingsTab }) {
  const index = ["general", "appearance", "conversion", "about"].indexOf(tab);
  const angle = Math.max(0, index) * 90;

  const CenterIcon =
    tab === "general"
      ? RefreshCw
      : tab === "appearance"
        ? Paintbrush
        : tab === "conversion"
          ? RefreshCw
          : Info;

  return (
    <div
      className="relative flex items-center justify-center select-none pointer-events-none"
      style={{ width: 148, height: 138 }}
      aria-hidden="true"
    >
      <div
        className="absolute rounded-full"
        style={{
          width: 124,
          height: 124,
          background: "var(--ot-accent-soft)",
        }}
      />
      <div
        className="absolute rounded-full transition-transform duration-200"
        style={{
          width: 116,
          height: 116,
          border: "1px dashed var(--ot-card-border)",
          transform: `rotate(${angle}deg)`,
          transitionTimingFunction: "cubic-bezier(0.2, 0, 0, 1)",
        }}
      />
      {[
        { Icon: ImageIcon, rad: -Math.PI / 2 },
        { Icon: AudioLines, rad: (2 * Math.PI) / 3 - Math.PI / 2 },
        { Icon: FileText, rad: (4 * Math.PI) / 3 - Math.PI / 2 },
      ].map(({ Icon, rad }, idx) => (
        <div
          key={idx}
          className="absolute flex items-center justify-center rounded-[7px]"
          style={{
            width: 28,
            height: 28,
            background: "var(--ot-card)",
            border: "1px solid var(--ot-card-border)",
            color: "var(--ot-accent)",
            transform: `translate(${Math.cos(rad) * 54}px, ${Math.sin(rad) * 54}px)`,
            boxShadow: "0 1px 2px rgba(0,0,0,0.06)",
          }}
        >
          <Icon size={13} strokeWidth={2.1} />
        </div>
      ))}
      <div
        className="relative flex items-center justify-center rounded-[14px] transition-transform duration-200"
        style={{
          width: 60,
          height: 60,
          background: "var(--ot-accent)",
          border: "1px solid rgba(24, 23, 21, 0.14)",
          boxShadow: "0 6px 16px rgba(255, 94, 26, 0.22)",
          transform: `rotate(${tab === "general" ? -6 : tab === "appearance" ? -3 : tab === "conversion" ? -8 : -4}deg)`,
          transitionTimingFunction: "cubic-bezier(0.2, 0, 0, 1)",
        }}
      >
        <CenterIcon size={25} color="#181715" strokeWidth={2.2} />
      </div>
    </div>
  );
}
