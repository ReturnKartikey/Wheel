import { invoke } from "@tauri-apps/api/core";
import { getCurrentWindow } from "@tauri-apps/api/window";
import { open } from "@tauri-apps/plugin-dialog";
import { openUrl } from "@tauri-apps/plugin-opener";
import {
  ArrowLeft,
  ArrowRight,
  CopyPlus,
  ExternalLink,
  Plus,
  RotateCw,
  Trash2,
} from "lucide-react";
import { useCallback, useEffect, useRef, useState } from "react";
import { fileBaseName } from "../../types/formats";
import type { ToolSessionPayload } from "../../types/models";
import {
  closeToolSession,
  FormRow,
  FormShell,
  NumberField,
  OrderedFileList,
} from "./ToolShell";

interface PdfInfoResp {
  pageCount: number;
  rotations: number[];
  thumbnails: string[];
}

export function AnnotatePdfTool({ session }: { session: ToolSessionPayload }) {
  const file = session.files[0];
  const [url, setUrl] = useState<string | null>(null);
  const [err, setErr] = useState<string | null>(null);

  useEffect(() => {
    invoke<string>("cmd_start_pdf_editor", { path: file })
      .then(setUrl)
      .catch((e) => setErr(String(e)));
  }, [file]);

  return (
    <div className="h-full w-full flex-1 min-h-0 flex flex-col bg-[var(--ot-bg)] text-[var(--ot-ink)]">
      <div className="shrink-0 px-4 py-2 border-b border-[var(--ot-card-border)] bg-[var(--ot-sidebar)] flex items-center justify-between gap-3">
        <div className="min-w-0">
          <div className="text-[13.5px] font-semibold truncate">
            Edit PDF — {fileBaseName(file)}
          </div>
          <div className="text-[11px] text-[var(--ot-ink-muted)]">
            Annotate, highlight, draw, or sign locally · Click Download/Save inside toolbar to export
          </div>
        </div>
        <div className="flex items-center gap-2 shrink-0">
          {url && (
            <button
              type="button"
              onClick={() => void openUrl(url)}
              className="ot-btn ot-btn-secondary inline-flex items-center gap-1.5 px-2.5 py-1 rounded-md border border-[var(--ot-control-border)] text-[12px]"
            >
              <ExternalLink className="w-3.5 h-3.5" /> Open in browser
            </button>
          )}
          <button
            type="button"
            onClick={() => closeToolSession(session.sessionId)}
            className="ot-btn ot-btn-secondary px-3 py-1 rounded-md border border-[var(--ot-control-border)] text-[12px] font-medium"
          >
            Done
          </button>
        </div>
      </div>

      <div className="flex-1 min-h-0 relative bg-zinc-900">
        {err ? (
          <div className="h-full flex items-center justify-center p-6 text-center">
            <div className="max-w-md space-y-2 text-rose-400 text-[13px]">{err}</div>
          </div>
        ) : url ? (
          <iframe
            src={url}
            title="Wheel PDF Editor"
            className="w-full h-full border-0"
          />
        ) : (
          <div className="h-full flex items-center justify-center text-sm text-white/60">
            Starting local PDF.js editor…
          </div>
        )}
      </div>
    </div>
  );
}

export function MergePdfTool({ session }: { session: ToolSessionPayload }) {
  const [files, setFiles] = useState<string[]>(session.files);
  const [counts, setCounts] = useState<Record<string, number>>({});
  const [busy, setBusy] = useState(false);

  useEffect(() => {
    for (const p of files) {
      if (counts[p] !== undefined) continue;
      invoke<PdfInfoResp>("cmd_get_pdf_info", { path: p, maxThumbPx: 32 })
        .then((res) => setCounts((prev) => ({ ...prev, [p]: res.pageCount })))
        .catch(() => {});
    }
  }, [files, counts]);

  useEffect(() => {
    const win = getCurrentWindow();
    const unlisten = win.listen<string[]>("tool:drop-files", (e) => {
      const pdfs = e.payload.filter((p) => p.toLowerCase().endsWith(".pdf"));
      if (pdfs.length === 0) return;
      setFiles((prev) => Array.from(new Set([...prev, ...pdfs])));
    });
    return () => {
      unlisten.then((fn) => fn()).catch(() => {});
    };
  }, []);

  const totalPages = files.reduce((acc, p) => acc + (counts[p] || 0), 0);

  const apply = async () => {
    setBusy(true);
    await invoke("cmd_run_merge_pdf", { files });
    closeToolSession(session.sessionId);
  };

  return (
    <FormShell
      title="Merge PDFs"
      subtitle="Combine PDF documents into one single PDF in order"
      applyLabel={`Merge ${files.length} PDFs`}
      onApply={apply}
      onCancel={() => closeToolSession(session.sessionId)}
      busy={busy}
      canApply={files.length >= 2}
      footerLeft={totalPages > 0 ? `${totalPages} total pages` : undefined}
    >
      <OrderedFileList
        files={files}
        onChange={setFiles}
        minFiles={2}
        extensions={["pdf"]}
        filterName="PDF documents"
        renderMeta={(p) =>
          counts[p] ? `${counts[p]} page${counts[p] === 1 ? "" : "s"}` : "Inspecting…"
        }
      />
    </FormShell>
  );
}

interface PageItem {
  id: string;
  sourcePath: string;
  sourceIndex: number;
  rotation: number;
  thumb: string;
}

export function OrganizePdfTool({ session }: { session: ToolSessionPayload }) {
  const primaryFile = session.files[0];
  const [pages, setPages] = useState<PageItem[]>([]);
  const [loading, setLoading] = useState(true);
  const [addingFiles, setAddingFiles] = useState(false);
  const [droppingOver, setDroppingOver] = useState(false);
  const [dragFromIdx, setDragFromIdx] = useState<number | null>(null);
  const [dragOverIdx, setDragOverIdx] = useState<number | null>(null);
  const dragFromRef = useRef<number | null>(null);
  const dragOverRef = useRef<number | null>(null);
  const [busy, setBusy] = useState(false);

  const loadPdfPages = useCallback(async (paths: string[]): Promise<PageItem[]> => {
    const uniquePaths = paths.filter((p) => p.toLowerCase().endsWith(".pdf"));
    const results = await Promise.all(
      uniquePaths.map(async (path) => {
        const info = await invoke<PdfInfoResp>("cmd_get_pdf_info", {
          path,
          maxThumbPx: 220,
        }).catch(() => null);
        if (!info) return [] as PageItem[];
        const items: PageItem[] = [];
        for (let i = 0; i < info.pageCount; i++) {
          items.push({
            id: `${path}-${i}-${Math.random().toString(36).slice(2, 8)}`,
            sourcePath: path,
            sourceIndex: i,
            rotation: info.rotations[i] || 0,
            thumb: info.thumbnails[i] || "",
          });
        }
        return items;
      })
    );
    return results.flat();
  }, []);

  const appendPdf = useCallback(
    async (paths: string[]) => {
      const pdfs = paths.filter((p) => p.toLowerCase().endsWith(".pdf"));
      if (pdfs.length === 0) return;
      setAddingFiles(true);
      try {
        const newItems = await loadPdfPages(pdfs);
        if (newItems.length > 0) {
          setPages((prev) => [...prev, ...newItems]);
        }
      } finally {
        setAddingFiles(false);
      }
    },
    [loadPdfPages]
  );

  useEffect(() => {
    let cancelled = false;
    setLoading(true);
    void loadPdfPages(session.files)
      .then((initialItems) => {
        if (!cancelled) {
          setPages(initialItems);
        }
      })
      .finally(() => {
        if (!cancelled) setLoading(false);
      });
    return () => {
      cancelled = true;
    };
  }, [session.sessionId, session.files, loadPdfPages]);

  useEffect(() => {
    const win = getCurrentWindow();
    const u1 = win.listen<boolean>("tool:drag-hover", (e) => {
      setDroppingOver(e.payload);
    });
    const u2 = win.listen<string[]>("tool:drop-files", (e) => {
      setDroppingOver(false);
      void appendPdf(e.payload);
    });
    return () => {
      u1.then((fn) => fn()).catch(() => {});
      u2.then((fn) => fn()).catch(() => {});
    };
  }, [appendPdf]);

  useEffect(() => {
    const onPointerMove = (e: PointerEvent) => {
      if (dragFromRef.current === null) return;
      const el = document.elementFromPoint(e.clientX, e.clientY)?.closest<HTMLElement>("[data-page-idx]");
      if (el) {
        const idx = Number(el.dataset.pageIdx);
        if (!Number.isNaN(idx) && idx !== dragOverRef.current) {
          dragOverRef.current = idx;
          setDragOverIdx(idx);
        }
      }
    };
    const onPointerUp = () => {
      const from = dragFromRef.current;
      const to = dragOverRef.current;
      if (from !== null && to !== null && from !== to) {
        setPages((prev) => {
          if (from < 0 || from >= prev.length || to < 0 || to >= prev.length) return prev;
          const next = [...prev];
          const [moved] = next.splice(from, 1);
          next.splice(to, 0, moved);
          return next;
        });
      }
      dragFromRef.current = null;
      dragOverRef.current = null;
      setDragFromIdx(null);
      setDragOverIdx(null);
    };
    window.addEventListener("pointermove", onPointerMove);
    window.addEventListener("pointerup", onPointerUp);
    window.addEventListener("pointercancel", onPointerUp);
    return () => {
      window.removeEventListener("pointermove", onPointerMove);
      window.removeEventListener("pointerup", onPointerUp);
      window.removeEventListener("pointercancel", onPointerUp);
    };
  }, []);

  const move = (idx: number, delta: number) => {
    const target = idx + delta;
    if (target < 0 || target >= pages.length) return;
    setPages((prev) => {
      const next = [...prev];
      const [item] = next.splice(idx, 1);
      next.splice(target, 0, item);
      return next;
    });
  };

  const rotate = (id: string) => {
    setPages((prev) =>
      prev.map((p) => (p.id === id ? { ...p, rotation: (p.rotation + 90) % 360 } : p))
    );
  };

  const duplicate = (idx: number) => {
    setPages((prev) => {
      const copy = {
        ...prev[idx],
        id: `${prev[idx].sourcePath}-${prev[idx].sourceIndex}-dup-${Date.now()}-${Math.random().toString(36).slice(2, 6)}`,
      };
      const next = [...prev];
      next.splice(idx + 1, 0, copy);
      return next;
    });
  };

  const apply = async () => {
    setBusy(true);
    await invoke("cmd_run_organize_pdf", {
      primaryFile,
      pages: pages.map((p) => ({
        id: p.id,
        sourceIndex: p.sourceIndex,
        rotation: p.rotation,
        sourcePath: p.sourcePath,
      })),
    });
    closeToolSession(session.sessionId);
  };

  return (
    <FormShell
      title="Organize PDF pages"
      subtitle={`${fileBaseName(primaryFile)} · ${pages.length} page${pages.length === 1 ? "" : "s"} · Drag pages to reorder or drop PDFs`}
      applyLabel={`Save ${pages.length}-page PDF`}
      onApply={apply}
      onCancel={() => closeToolSession(session.sessionId)}
      busy={busy}
      canApply={pages.length > 0}
      footerLeft={addingFiles ? "Adding PDF pages…" : undefined}
      headerRight={
        <button
          type="button"
          onClick={async () => {
            const picked = await open({
              multiple: true,
              filters: [{ name: "PDF", extensions: ["pdf"] }],
            });
            if (!picked) return;
            const arr = Array.isArray(picked) ? picked : [picked];
            await appendPdf(arr.filter((x): x is string => typeof x === "string"));
          }}
          className="ot-btn ot-btn-secondary inline-flex items-center gap-1.5 px-3.5 py-2 rounded-lg border border-[var(--ot-control-border)] text-[12.5px] font-medium"
        >
          <Plus className="w-4 h-4" /> Add PDF pages
        </button>
      }
    >
      {loading ? (
        <div className="p-10 text-center text-[13px] text-[var(--ot-ink-muted)]">
          Rendering page thumbnails…
        </div>
      ) : (
        <div
          className={`grid grid-cols-2 sm:grid-cols-4 md:grid-cols-5 gap-3.5 rounded-xl p-1 transition-all ${
            droppingOver ? "ring-2 ring-[var(--ot-accent)] bg-[var(--ot-accent-soft)]/30" : ""
          }`}
        >
          {pages.map((p, idx) => {
            const isDragging = dragFromIdx === idx;
            const isDropTarget = dragOverIdx === idx && dragFromIdx !== null && dragFromIdx !== idx;
            return (
              <div
                key={p.id}
                data-page-idx={idx}
                onPointerDown={(e) => {
                  if (e.button !== 0) return;
                  if ((e.target as HTMLElement).closest("button")) return;
                  dragFromRef.current = idx;
                  dragOverRef.current = idx;
                  setDragFromIdx(idx);
                  setDragOverIdx(idx);
                }}
                className={`ot-card p-2.5 flex flex-col gap-2 group relative cursor-grab active:cursor-grabbing select-none transition-transform duration-150 ${
                  isDragging
                    ? "opacity-55 scale-95"
                    : isDropTarget
                      ? "ring-2 ring-[var(--ot-accent)] scale-[1.02]"
                      : ""
                }`}
              >
                <div className="aspect-[3/4] rounded-md bg-zinc-200 dark:bg-zinc-900 overflow-hidden flex items-center justify-center pointer-events-none">
                  {p.thumb ? (
                    <img
                      src={p.thumb}
                      alt={`Page ${idx + 1}`}
                      draggable={false}
                      style={{
                        transform: `rotate(${p.rotation}deg)`,
                        transition: "transform 180ms cubic-bezier(0.16, 1, 0.3, 1)",
                      }}
                      className="max-w-full max-h-full object-contain shadow-xs"
                    />
                  ) : (
                    <span className="text-[12px] text-[var(--ot-ink-subtle)] ot-tabular">
                      Page {p.sourceIndex + 1}
                    </span>
                  )}
                </div>

              <div className="flex items-center justify-between gap-1 text-[11px] ot-tabular">
                <span className="font-semibold text-[var(--ot-ink-muted)]">
                  #{idx + 1}
                </span>
                <div className="flex items-center gap-0.5">
                  <button
                    type="button"
                    aria-label={`Move page ${idx + 1} left`}
                    disabled={idx === 0}
                    onClick={() => move(idx, -1)}
                    className="ot-btn p-1 rounded hover:bg-black/5 dark:hover:bg-white/10 disabled:opacity-30"
                  >
                    <ArrowLeft className="w-3.5 h-3.5" />
                  </button>
                  <button
                    type="button"
                    aria-label={`Move page ${idx + 1} right`}
                    disabled={idx === pages.length - 1}
                    onClick={() => move(idx, 1)}
                    className="ot-btn p-1 rounded hover:bg-black/5 dark:hover:bg-white/10 disabled:opacity-30"
                  >
                    <ArrowRight className="w-3.5 h-3.5" />
                  </button>
                  <button
                    type="button"
                    aria-label={`Rotate page ${idx + 1}`}
                    onClick={() => rotate(p.id)}
                    className="ot-btn p-1 rounded hover:bg-black/5 dark:hover:bg-white/10"
                  >
                    <RotateCw className="w-3.5 h-3.5" />
                  </button>
                  <button
                    type="button"
                    aria-label={`Duplicate page ${idx + 1}`}
                    onClick={() => duplicate(idx)}
                    className="ot-btn p-1 rounded hover:bg-black/5 dark:hover:bg-white/10"
                  >
                    <CopyPlus className="w-3.5 h-3.5" />
                  </button>
                  <button
                    type="button"
                    aria-label={`Delete page ${idx + 1}`}
                    disabled={pages.length <= 1}
                    onClick={() => setPages((prev) => prev.filter((x) => x.id !== p.id))}
                    className="ot-btn p-1 rounded text-rose-500 hover:bg-rose-500/15 disabled:opacity-30"
                  >
                    <Trash2 className="w-3.5 h-3.5" />
                  </button>
                </div>
              </div>
              </div>
            );
          })}
        </div>
      )}
    </FormShell>
  );
}

export function SplitPdfTool({ session }: { session: ToolSessionPayload }) {
  const file = session.files[0];
  const [info, setInfo] = useState<PdfInfoResp | null>(null);
  const [mode, setMode] = useState<"everyPage" | "everyN" | "ranges">("everyPage");
  const [every, setEvery] = useState(2);
  const [ranges, setRanges] = useState("1-2, 3-4");
  const [busy, setBusy] = useState(false);

  useEffect(() => {
    invoke<PdfInfoResp>("cmd_get_pdf_info", { path: file, maxThumbPx: 140 })
      .then((res) => {
        setInfo(res);
        if (res.pageCount > 2) {
          const mid = Math.ceil(res.pageCount / 2);
          setRanges(`1-${mid}, ${mid + 1}-${res.pageCount}`);
        } else {
          setRanges("1");
        }
      })
      .catch(() => {});
  }, [file]);

  const apply = async () => {
    setBusy(true);
    await invoke("cmd_run_split_pdf", { file, mode, every, ranges });
    closeToolSession(session.sessionId);
  };

  return (
    <FormShell
      title="Split PDF"
      subtitle={
        info
          ? `${fileBaseName(file)} · ${info.pageCount} pages`
          : fileBaseName(file)
      }
      applyLabel="Split PDF"
      onApply={apply}
      onCancel={() => closeToolSession(session.sessionId)}
      busy={busy}
      canApply={mode !== "ranges" || ranges.trim().length > 0}
    >
      <div className="ot-card p-4 space-y-3">
        <div className="text-[12px] font-semibold uppercase tracking-wider text-[var(--ot-ink-muted)]">
          Split strategy
        </div>
        <div className="grid grid-cols-3 gap-2">
          {[
            { id: "everyPage" as const, label: "Every page", desc: "1 PDF per page" },
            { id: "everyN" as const, label: "Fixed batch", desc: "Every N pages" },
            { id: "ranges" as const, label: "Custom ranges", desc: "e.g. 1-3, 4, 5-8" },
          ].map((m) => (
            <button
              key={m.id}
              type="button"
              onClick={() => setMode(m.id)}
              className={`ot-btn text-left p-3 rounded-xl border ${
                mode === m.id
                  ? "border-[var(--ot-accent)] bg-[var(--ot-accent-soft)]"
                  : "border-[var(--ot-control-border)] bg-[var(--ot-control)]"
              }`}
            >
              <div className="text-[13px] font-semibold">{m.label}</div>
              <div className="text-[11px] text-[var(--ot-ink-muted)]">{m.desc}</div>
            </button>
          ))}
        </div>

        {mode === "everyN" && (
          <NumberField
            label="Pages per output PDF"
            value={every}
            min={1}
            max={Math.max(1, info?.pageCount || 100)}
            step={1}
            unit="pages"
            onChange={(v) => setEvery(Math.max(1, Math.round(v)))}
          />
        )}

        {mode === "ranges" && (
          <FormRow
            label="Page ranges"
            htmlFor="split-pdf-ranges"
            hint="Comma-separated (1-based)"
          >
            <input
              id="split-pdf-ranges"
              type="text"
              spellCheck={false}
              value={ranges}
              placeholder="1-3, 4-6, 7"
              onChange={(e) => setRanges(e.target.value)}
              className="ot-input ot-tabular w-full rounded-lg border border-[var(--ot-control-border)] bg-[var(--ot-control)] px-3 py-1.5 text-[13px]"
            />
          </FormRow>
        )}
      </div>

      {info && info.thumbnails.some(Boolean) && (
        <div className="ot-card p-3.5 space-y-2">
          <div className="text-[11px] font-semibold uppercase tracking-wider text-[var(--ot-ink-muted)]">
            Pages preview
          </div>
          <div className="flex gap-2.5 overflow-x-auto pb-1">
            {info.thumbnails.map((thumb, idx) => (
              <div key={idx} className="shrink-0 w-16 space-y-1 text-center">
                <div className="aspect-[3/4] rounded border border-[var(--ot-card-border)] bg-white overflow-hidden flex items-center justify-center">
                  {thumb ? (
                    <img src={thumb} alt={`Page ${idx + 1}`} className="w-full h-full object-contain" />
                  ) : (
                    <span className="text-[10px] text-zinc-400 ot-tabular">{idx + 1}</span>
                  )}
                </div>
                <div className="text-[10.5px] text-[var(--ot-ink-muted)] ot-tabular">p.{idx + 1}</div>
              </div>
            ))}
          </div>
        </div>
      )}
    </FormShell>
  );
}
