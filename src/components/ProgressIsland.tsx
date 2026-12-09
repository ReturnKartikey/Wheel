import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import { useEffect, useState } from "react";
import { CheckCircle2, AlertTriangle, XCircle, X, ExternalLink, FolderOpen } from "lucide-react";
import type { IslandStatePayload, JobInfo } from "../types/models";
import { CitrusCompanion } from "./CitrusCompanion";

function jobTitle(job: JobInfo): string {
  switch (job.status.kind) {
    case "failed":
      return job.title.replace("Converting to", "Couldn’t convert to");
    case "done":
      return job.title.replace("Converting to", "Converted to");
    case "cancelled":
      return "Conversion cancelled";
    default:
      return job.title;
  }
}

function jobDetail(job: JobInfo): string {
  switch (job.status.kind) {
    case "failed":
      return job.status.message;
    case "done":
      return `Ready · ${job.detail}`;
    case "cancelled":
      return `Cancelled · ${job.detail}`;
    case "waiting":
      return `Waiting · ${job.detail}`;
    case "running":
      return job.detail;
  }
}

export function ProgressIslandWindow() {
  const [state, setState] = useState<IslandStatePayload | null>(null);

  useEffect(() => {
    invoke<IslandStatePayload>("cmd_island_get_state").then(setState).catch(() => {});
    const unlisten = listen<IslandStatePayload>("island:update", (e) => {
      setState(e.payload);
    });
    return () => {
      unlisten.then((fn) => fn());
    };
  }, []);

  if (!state) return null;

  const jobs = state.jobs;
  const working = jobs.some((j) => j.status.kind === "waiting" || j.status.kind === "running");

  const openFirst = (outputs: string[]) => {
    if (outputs[0]) {
      invoke("cmd_open_output_file", { path: outputs[0] }).catch(() => {});
    }
  };

  const revealAll = (outputs: string[]) => {
    if (outputs.length > 0) {
      invoke("cmd_reveal_outputs", { paths: outputs }).catch(() => {});
    }
  };

  if (state.style === "card") {
    return (
      <div
        className="w-full h-full p-2 flex flex-col justify-start"
        onMouseEnter={() => invoke("cmd_island_hover", { hovering: true })}
        onMouseLeave={() => invoke("cmd_island_hover", { hovering: false })}
      >
        <div
          className="rounded-[12px] p-4 flex flex-col gap-3 transition-all duration-200"
          style={{
            background: "var(--ot-notch-bg, #0c0c0b)",
            color: "var(--ot-notch-ink, #f2f0ec)",
            border: "1px solid var(--ot-notch-outline, #272623)",
            boxShadow: "0 16px 40px rgba(0,0,0,0.45)",
            opacity: state.expanded ? 1 : 0,
            transform: state.expanded ? "translateY(0) scale(1)" : "translateY(-8px) scale(0.97)",
          }}
        >
          {jobs.map((job, idx) => (
            <div key={job.id} className={idx > 0 ? "pt-2.5 border-t border-[#272623]" : ""}>
              <div className="flex items-center gap-2">
                <span className="text-[13px] font-semibold truncate flex-1">{jobTitle(job)}</span>
                {job.status.kind === "done" && <CheckCircle2 size={15} className="text-[#22c55e] shrink-0" />}
                {job.status.kind === "failed" && <AlertTriangle size={15} className="text-[#ef4444] shrink-0" />}
                {job.status.kind === "cancelled" && <XCircle size={15} className="text-[#9b978e] shrink-0" />}
                {(job.status.kind === "waiting" || job.status.kind === "running") && (
                  <button
                    type="button"
                    onClick={() => invoke("cmd_island_cancel_job", { id: job.id })}
                    className="p-0.5 text-[#9b978e] hover:text-[#f2f0ec] ot-btn"
                    aria-label={`Cancel ${job.detail}`}
                  >
                    <X size={14} />
                  </button>
                )}
              </div>
              <div
                className={`text-[11px] truncate mt-0.5 ot-mono ${
                  job.status.kind === "failed" ? "text-[#ef4444]" : "text-[#9b978e]"
                }`}
              >
                {jobDetail(job)}
              </div>
              {job.status.kind === "done" && job.outputs.length > 0 ? (
                <div className="flex items-center gap-3 mt-2 text-[11px] font-semibold">
                  <button
                    type="button"
                    onClick={() => openFirst(job.outputs)}
                    className="flex items-center gap-1 text-[#ff7d45] hover:text-[#f2f0ec] ot-btn"
                  >
                    <ExternalLink size={12} /> Open
                  </button>
                  <button
                    type="button"
                    onClick={() => revealAll(job.outputs)}
                    className="flex items-center gap-1 text-[#f2f0ec]/80 hover:text-[#f2f0ec] ot-btn"
                  >
                    <FolderOpen size={12} /> Show
                  </button>
                </div>
              ) : (
                <div className="mt-2 h-1.5 w-full rounded-full bg-[#242421] overflow-hidden">
                  <div
                    className="h-full bg-[#ff5e1a] transition-all duration-150"
                    style={{ width: `${Math.round(Math.min(1, Math.max(0, job.progress)) * 100)}%` }}
                  />
                </div>
              )}
            </div>
          ))}
        </div>
      </div>
    );
  }

  // Notch Pill (Pure Black or Glass)
  const isGlass = state.surface === "glass";

  return (
    <div
      className="w-full h-full px-2 pt-0 flex justify-center items-start"
      onMouseEnter={() => invoke("cmd_island_hover", { hovering: true })}
      onMouseLeave={() => invoke("cmd_island_hover", { hovering: false })}
    >
      <div
        className="w-full rounded-b-[18px] rounded-t-[14px] px-4 py-3 flex items-center gap-3 transition-all duration-200"
        style={{
          background: isGlass
            ? "linear-gradient(180deg, rgba(255,255,255,0.14) 0%, rgba(16,17,20,0.68) 100%)"
            : "#0c0c0b",
          backdropFilter: isGlass ? "blur(24px) saturate(160%)" : undefined,
          border: isGlass ? "1px solid rgba(255,255,255,0.28)" : "1px solid #272623",
          color: "#f2f0ec",
          boxShadow: isGlass
            ? "inset 0 1px 0 rgba(255,255,255,0.32), 0 16px 40px rgba(0,0,0,0.42)"
            : "0 14px 36px rgba(0,0,0,0.5)",
          opacity: state.expanded ? 1 : 0,
          transform: state.expanded ? "translateY(0) scale(1)" : "translateY(-14px) scale(0.95)",
        }}
      >
        <CitrusCompanion phase={state.companion.phase} gaze={state.companion.gaze} />

        <div className="flex-1 min-w-0 flex flex-col gap-1.5">
          <div className="flex items-center gap-2">
            <span className="text-[9.5px] font-semibold tracking-[0.12em] uppercase text-[#9b978e] truncate flex-1 ot-mono">
              {jobs.length === 0 ? "READY WHEN YOU ARE" : state.companion.caption}
            </span>
            {jobs.length > 1 && (
              <span className="text-[10px] text-[#9b978e] ot-mono shrink-0">{jobs.length} files</span>
            )}
            {!working && (
              <button
                type="button"
                onClick={() => invoke("cmd_island_dismiss_all")}
                className="p-0.5 text-[#9b978e] hover:text-[#f2f0ec] ot-btn"
                aria-label="Dismiss results"
              >
                <X size={13} />
              </button>
            )}
          </div>

          {jobs.length === 0 ? (
            <div>
              <div className="text-[12px] font-medium text-[#f2f0ec] truncate">{state.companion.caption}</div>
              <div className="text-[10.5px] text-[#9b978e]">Drop a file onto your choice</div>
            </div>
          ) : (
            <div className="flex flex-col gap-2 max-h-[168px] overflow-y-auto pr-0.5">
              {jobs.map((job) => {
                const failed = job.status.kind === "failed";
                const done = job.status.kind === "done";
                const pct = Math.round(Math.min(1, Math.max(0, job.progress)) * 100);
                return (
                  <div key={job.id} className="flex flex-col gap-1">
                    <div className="flex items-center gap-1.5">
                      <span className="text-[12px] font-semibold truncate flex-1">{jobTitle(job)}</span>
                      {done ? (
                        <CheckCircle2 size={13} className="text-[#22c55e] shrink-0" />
                      ) : failed ? (
                        <AlertTriangle size={13} className="text-[#ef4444] shrink-0" />
                      ) : job.status.kind === "cancelled" ? (
                        <XCircle size={13} className="text-[#9b978e] shrink-0" />
                      ) : (
                        <>
                          <span className="text-[10px] ot-mono text-[#ff7d45]">
                            {pct}%
                          </span>
                          <button
                            type="button"
                            onClick={() => invoke("cmd_island_cancel_job", { id: job.id })}
                            className="text-[#9b978e] hover:text-[#f2f0ec] ot-btn"
                            aria-label={`Cancel ${job.detail}`}
                          >
                            <XCircle size={13} />
                          </button>
                        </>
                      )}
                    </div>

                    <div
                      className={`text-[10.5px] truncate ot-mono ${failed ? "text-[#ef4444]" : "text-[#9b978e]"}`}
                      title={jobDetail(job)}
                    >
                      {jobDetail(job)}
                    </div>

                    {done && job.outputs.length > 0 ? (
                      <div className="flex items-center gap-3 text-[10.5px] font-semibold">
                        <button
                          type="button"
                          onClick={() => openFirst(job.outputs)}
                          className="flex items-center gap-1 text-[#ff7d45] hover:text-[#f2f0ec] ot-btn"
                        >
                          <ExternalLink size={11} /> Open
                        </button>
                        <button
                          type="button"
                          onClick={() => revealAll(job.outputs)}
                          className="flex items-center gap-1 text-[#f2f0ec]/80 hover:text-[#f2f0ec] ot-btn"
                        >
                          <FolderOpen size={11} /> Show
                        </button>
                      </div>
                    ) : (
                      <div className="h-1 w-full rounded-full bg-[#242421] overflow-hidden">
                        <div
                          className="h-full bg-[#ff5e1a] transition-all duration-150"
                          style={{ width: `${done ? 100 : pct}%` }}
                        />
                      </div>
                    )}
                  </div>
                );
              })}
            </div>
          )}
        </div>
      </div>
    </div>
  );
}
