import { useEffect, useId, useState } from "react";
import type { CompanionPhase } from "../types/models";

interface Props {
  phase: CompanionPhase;
  gaze?: number;
}

export function CitrusCompanion({ phase, gaze = 0 }: Props) {
  const gradId = `wheel-companion-${useId().replace(/:/g, "")}`;
  const [tick, setTick] = useState(0);
  const activeMotion = phase === "processing" || phase === "received" || phase === "delivering";

  useEffect(() => {
    if (!activeMotion) return;
    const id = window.setInterval(() => setTick((t) => t + 1), 80);
    return () => window.clearInterval(id);
  }, [activeMotion]);

  const radians = tick * 0.42;
  const bob =
    phase === "received"
      ? -Math.abs(Math.sin(radians)) * 5
      : phase === "delivering"
        ? -Math.abs(Math.sin(radians)) * 3
        : phase === "processing"
          ? Math.sin(radians) * 2
          : 0;
  const tilt = phase === "processing" ? Math.sin(radians * 0.5) * 4 : 0;
  const clampedGaze = Math.max(-1, Math.min(1, gaze));
  const eyeOffsetX = phase === "watching" ? clampedGaze * 4 : 0;
  const working = phase === "processing";
  const failed = phase === "failed";
  const happyEyes = phase === "success" || phase === "delivering";

  return (
    <div
      className="relative flex items-center justify-center shrink-0 select-none pointer-events-none"
      style={{ width: 66, height: 64 }}
      aria-hidden="true"
    >
      <svg width="66" height="64" viewBox="0 0 66 64" fill="none">
        <defs>
          <linearGradient id={gradId} x1="12" y1="12" x2="54" y2="54" gradientUnits="userSpaceOnUse">
            <stop offset="0%" stopColor="var(--ot-accent-hover, #f79667)" />
            <stop offset="100%" stopColor="var(--ot-accent, #f4844e)" />
          </linearGradient>
        </defs>

        {/* Ground shadow */}
        <ellipse cx="33" cy="56" rx="20" ry="3.5" fill="var(--ot-accent-glow, rgba(244, 132, 78, 0.2))" />

        {/* Document fly-in / fly-out */}
        {(phase === "received" || phase === "delivering") && (
          <g transform={`translate(${phase === "received" ? 7 : 50}, ${22 + bob})`}>
            <rect x="-5" y="-7" width="10" height="13" rx="2" fill="#f2f0ec" opacity="0.94" />
            <line x1="-2.5" y1="-2.5" x2="2.5" y2="-2.5" stroke="var(--ot-accent, #f4844e)" strokeWidth="1.4" strokeLinecap="round" />
            <line x1="-2.5" y1="1" x2="2.5" y2="1" stroke="var(--ot-accent, #f4844e)" strokeWidth="1.4" strokeLinecap="round" />
          </g>
        )}

        {/* Success sparkles */}
        {phase === "success" && (
          <path
            d="M55 9 L56.6 13.4 L61 15 L56.6 16.6 L55 21 L53.4 16.6 L49 15 L53.4 13.4 Z"
            fill="#22c55e"
          />
        )}

        {/* Architectural Wheel Companion Body */}
        <g transform={`translate(33, ${32 + bob}) rotate(${tilt})`}>
          <circle cx="0" cy="0" r="21" fill={`url(#${gradId})`} stroke="#181715" strokeWidth="1.5" />
          <circle cx="0" cy="0" r="16.5" fill="none" stroke="rgba(24, 23, 21, 0.25)" strokeWidth="1.4" strokeDasharray="3 3" />

          {/* Cheek accent */}
          <ellipse cx="-11.5" cy="5.5" rx="3.5" ry="1.8" fill="rgba(24, 23, 21, 0.14)" />
          <ellipse cx="11.5" cy="5.5" rx="3.5" ry="1.8" fill="rgba(24, 23, 21, 0.14)" />

          {/* Subtle rim highlight */}
          <path
            d="M-13 -11 A 17 17 0 0 1 -5 -16"
            stroke="rgba(255, 255, 255, 0.55)"
            strokeWidth="2"
            strokeLinecap="round"
            fill="none"
          />

          {/* Eyes */}
          <g transform={`translate(${eyeOffsetX}, -2.5)`}>
            {happyEyes ? (
              <>
                <path
                  d="M-11 2 Q-6.5 -4 -2 2"
                  stroke="#181715"
                  strokeWidth="2.3"
                  strokeLinecap="round"
                  fill="none"
                />
                <path
                  d="M2 2 Q6.5 -4 11 2"
                  stroke="#181715"
                  strokeWidth="2.3"
                  strokeLinecap="round"
                  fill="none"
                />
              </>
            ) : (
              <>
                {[-6.5, 6.5].map((ex, i) => {
                  const eyeH = phase === "cancelled" ? 4 : failed ? 7 : 10.5;
                  return (
                    <g key={i} transform={`translate(${ex}, 0)`}>
                      <ellipse cx="0" cy="0" rx="3.6" ry={eyeH / 2} fill="#181715" />
                      {phase !== "cancelled" && (
                        <>
                          <circle cx="-1" cy="-1.6" r="1.3" fill="#ffffff" />
                          <circle cx="1.1" cy="1.1" r="0.65" fill="rgba(255,255,255,0.6)" />
                        </>
                      )}
                    </g>
                  );
                })}
              </>
            )}
          </g>

          {/* Mouth */}
          {phase === "received" ? (
            <ellipse cx="0" cy="9.5" rx="3.2" ry="4" fill="#181715" />
          ) : failed ? (
            <path
              d="M-5.5 11 Q0 4.5 5.5 11"
              stroke="#181715"
              strokeWidth="2.2"
              strokeLinecap="round"
              fill="none"
            />
          ) : (
            <path
              d="M-5.5 7 Q0 13.5 5.5 7"
              stroke="#181715"
              strokeWidth="2.2"
              strokeLinecap="round"
              fill="none"
            />
          )}

          {/* Working gear */}
          {working && (
            <g transform={`translate(20, 13) rotate(${(tick * 25) % 360})`}>
              <circle cx="0" cy="0" r="5" stroke="#f2f0ec" strokeWidth="2.1" strokeDasharray="3 2" />
              <circle cx="0" cy="0" r="1.8" fill="#f2f0ec" />
            </g>
          )}
        </g>
      </svg>
    </div>
  );
}
