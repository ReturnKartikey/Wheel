import { invoke } from "@tauri-apps/api/core";
import { Search, ShieldAlert, Trash2 } from "lucide-react";
import { useEffect, useState } from "react";
import { fileBaseName } from "../../types/formats";
import type { AppSettings, CompressionPreset, MetadataField, ToolSessionPayload } from "../../types/models";
import {
  CheckboxControl,
  closeToolSession,
  formatBytes,
  FormRow,
  FormShell,
  NumberField,
  SidebarSection,
} from "./ToolShell";

interface InspectResp {
  entries: { path: string; name: string; size: number }[];
}

export function CompressTool({ session }: { session: ToolSessionPayload }) {
  const [preset, setPreset] = useState<CompressionPreset>("balanced");
  const [resizeLongEdge, setResizeLongEdge] = useState<number>(2048);
  const [useTargetSize, setUseTargetSize] = useState(false);
  const [targetMb, setTargetMb] = useState<number>(2);
  const [totalBytes, setTotalBytes] = useState<number>(0);
  const [busy, setBusy] = useState(false);

  useEffect(() => {
    invoke<AppSettings>("get_settings")
      .then((s) => {
        setPreset(s.compressionPreset);
        setResizeLongEdge(s.compressionResizeLongEdge);
      })
      .catch(() => {});
    invoke<InspectResp>("cmd_inspect_files", { paths: session.files })
      .then((res) => {
        setTotalBytes(res.entries.reduce((acc, e) => acc + (e.size || 0), 0));
      })
      .catch(() => {});
  }, [session.files]);

  const subtitle =
    session.files.length === 1
      ? `${fileBaseName(session.files[0])} · ${formatBytes(totalBytes)}`
      : `${session.files.length} files · ${formatBytes(totalBytes)} total`;

  const apply = async () => {
    setBusy(true);
    const targetBytes =
      useTargetSize && targetMb > 0 ? Math.round(targetMb * 1024 * 1024) : null;
    await invoke("cmd_run_compress", {
      files: session.files,
      preset,
      resizeLongEdge,
      targetBytes,
    });
    closeToolSession(session.sessionId);
  };

  return (
    <FormShell
      title="Compress"
      subtitle={subtitle}
      applyLabel={`Compress ${session.files.length === 1 ? "file" : `${session.files.length} files`}`}
      onApply={apply}
      onCancel={() => closeToolSession(session.sessionId)}
      busy={busy}
      footerLeft={
        useTargetSize
          ? `Targets up to ${targetMb} MB per output`
          : preset === "balanced"
          ? "Balanced quality & size reduction"
          : "Aggressive maximum size savings"
      }
    >
      <div className="ot-card p-4 space-y-3">
        <div className="text-[12px] font-semibold uppercase tracking-wider text-[var(--ot-ink-muted)]">
          Compression preset
        </div>
        <div className="grid grid-cols-2 gap-2.5">
          {(
            [
              {
                id: "balanced",
                title: "Balanced",
                desc: "High visual quality with crisp 25–60% savings",
              },
              {
                id: "strong",
                title: "Smallest file",
                desc: "Aggressive compression for fast sharing & uploads",
              },
            ] as const
          ).map((item) => {
            const active = preset === item.id;
            return (
              <button
                key={item.id}
                type="button"
                onClick={() => setPreset(item.id)}
                className={`ot-btn text-left p-3 rounded-xl border ${
                  active
                    ? "border-[var(--ot-accent)] bg-[var(--ot-accent-soft)]"
                    : "border-[var(--ot-card-border)] bg-[var(--ot-control)]"
                }`}
              >
                <div className="text-[13.5px] font-semibold">{item.title}</div>
                <div className="text-[11.5px] text-[var(--ot-ink-muted)] mt-0.5 leading-snug">
                  {item.desc}
                </div>
              </button>
            );
          })}
        </div>
      </div>

      <div className="ot-card p-4 space-y-3">
        <FormRow
          label="Image max long edge"
          htmlFor="compress-long-edge"
          hint={resizeLongEdge === 0 ? "Original dimensions" : `${resizeLongEdge} px`}
        >
          <div className="flex flex-wrap gap-1.5 mb-2">
            {[
              { label: "Keep original", val: 0 },
              { label: "2048 px", val: 2048 },
              { label: "1600 px", val: 1600 },
              { label: "1280 px", val: 1280 },
            ].map((p) => (
              <button
                key={p.val}
                type="button"
                onClick={() => setResizeLongEdge(p.val)}
                className={`ot-btn px-2.5 py-1 rounded-md text-[12px] border ot-tabular ${
                  resizeLongEdge === p.val
                    ? "border-[var(--ot-accent)] bg-[var(--ot-accent-soft)] text-[var(--ot-accent)] font-medium"
                    : "border-[var(--ot-control-border)] bg-[var(--ot-control)]"
                }`}
              >
                {p.label}
              </button>
            ))}
          </div>
          <input
            id="compress-long-edge"
            type="number"
            min={0}
            max={16000}
            step={16}
            value={resizeLongEdge}
            onChange={(e) => setResizeLongEdge(Math.max(0, Number(e.target.value) || 0))}
            className="ot-input ot-tabular w-full rounded-lg border border-[var(--ot-control-border)] bg-[var(--ot-control)] px-3 py-1.5 text-[13px]"
          />
        </FormRow>
      </div>

      <div className="ot-card p-4 space-y-3">
        <CheckboxControl
          id="compress-target-toggle"
          label="Target file size limit"
          checked={useTargetSize}
          onChange={setUseTargetSize}
        />
        {useTargetSize && (
          <NumberField
            id="compress-target-mb"
            label="Maximum size"
            value={targetMb}
            min={0.1}
            max={500}
            step={0.5}
            unit="MB"
            onChange={(v) => setTargetMb(Math.max(0.1, v))}
          />
        )}
      </div>
    </FormShell>
  );
}

export function MetadataEditorTool({ session }: { session: ToolSessionPayload }) {
  const [fields, setFields] = useState<MetadataField[]>([]);
  const [loading, setLoading] = useState(true);
  const [query, setQuery] = useState("");
  const [removeSensitive, setRemoveSensitive] = useState(false);
  const [removeAll, setRemoveAll] = useState(false);
  const [busy, setBusy] = useState(false);

  useEffect(() => {
    invoke<MetadataField[]>("cmd_get_metadata", { path: session.files[0] })
      .then((res) => setFields(res))
      .catch(() => {})
      .finally(() => setLoading(false));
  }, [session.files]);

  const updateValue = (id: string, value: string) => {
    setFields((prev) => prev.map((f) => (f.id === id ? { ...f, value } : f)));
  };

  const apply = async () => {
    setBusy(true);
    await invoke("cmd_run_edit_metadata", {
      files: session.files,
      edits: fields,
      removeAll,
      removeSensitive,
    });
    closeToolSession(session.sessionId);
  };

  const visible = fields.filter((f) => {
    const q = query.trim().toLowerCase();
    if (!q) return true;
    return (
      f.key.toLowerCase().includes(q) ||
      f.group.toLowerCase().includes(q) ||
      f.value.toLowerCase().includes(q)
    );
  });

  const sensitiveCount = fields.filter((f) => f.sensitive).length;

  return (
    <FormShell
      title="Edit metadata"
      subtitle={
        session.files.length === 1
          ? fileBaseName(session.files[0])
          : `${session.files.length} files selected`
      }
      applyLabel={removeAll ? "Strip all metadata" : "Save metadata copy"}
      onApply={apply}
      onCancel={() => closeToolSession(session.sessionId)}
      busy={busy}
      footerLeft={`${fields.length} tag${fields.length === 1 ? "" : "s"} · ${sensitiveCount} sensitive`}
    >
      <div className="grid grid-cols-2 gap-2.5">
        <button
          type="button"
          onClick={() => {
            setRemoveSensitive((v) => !v);
            if (removeAll) setRemoveAll(false);
          }}
          className={`ot-btn flex items-center gap-2.5 p-3 rounded-xl border text-left ${
            removeSensitive && !removeAll
              ? "border-amber-500 bg-amber-500/10"
              : "border-[var(--ot-card-border)] bg-[var(--ot-card)]"
          }`}
        >
          <ShieldAlert className="w-4 h-4 text-amber-500 shrink-0" />
          <div>
            <div className="text-[13px] font-medium">Strip GPS & identity</div>
            <div className="text-[11px] text-[var(--ot-ink-muted)]">
              Remove location, serial numbers & author
            </div>
          </div>
        </button>

        <button
          type="button"
          onClick={() => setRemoveAll((v) => !v)}
          className={`ot-btn flex items-center gap-2.5 p-3 rounded-xl border text-left ${
            removeAll
              ? "border-rose-500 bg-rose-500/10"
              : "border-[var(--ot-card-border)] bg-[var(--ot-card)]"
          }`}
        >
          <Trash2 className="w-4 h-4 text-rose-500 shrink-0" />
          <div>
            <div className="text-[13px] font-medium">Strip ALL metadata</div>
            <div className="text-[11px] text-[var(--ot-ink-muted)]">
              Clean file with zero embedded properties
            </div>
          </div>
        </button>
      </div>

      <SidebarSection
        title="Inspect & edit fields"
        action={
          <div className="relative">
            <Search className="w-3.5 h-3.5 text-[var(--ot-ink-subtle)] absolute left-2.5 top-2 pointer-events-none" />
            <input
              type="search"
              placeholder="Filter tags…"
              spellCheck={false}
              value={query}
              onChange={(e) => setQuery(e.target.value)}
              className="ot-input pl-7 pr-2.5 py-1 text-[12px] rounded-lg border border-[var(--ot-control-border)] bg-[var(--ot-control)] w-44"
            />
          </div>
        }
      >
        <div className="ot-card overflow-hidden">
          {loading ? (
            <div className="p-6 text-center text-[13px] text-[var(--ot-ink-muted)]">
              Reading embedded tags…
            </div>
          ) : visible.length === 0 ? (
            <div className="p-6 text-center text-[13px] text-[var(--ot-ink-muted)]">
              No metadata tags found matching filter.
            </div>
          ) : (
            <div className="divide-y divide-[var(--ot-card-border)] max-h-[300px] overflow-y-auto">
              {visible.map((field) => {
                const disabled =
                  removeAll || (removeSensitive && field.sensitive) || !field.editable;
                return (
                  <div
                    key={field.id}
                    className="px-3.5 py-2 grid grid-cols-[150px_1fr] items-center gap-3 text-[12.5px]"
                  >
                    <div className="min-w-0">
                      <div className="font-medium truncate" title={field.key}>
                        {field.key}
                      </div>
                      <div className="flex items-center gap-1.5 text-[10.5px] text-[var(--ot-ink-subtle)]">
                        <span>{field.group}</span>
                        {field.sensitive && (
                          <span className="px-1 rounded bg-amber-500/15 text-amber-600 dark:text-amber-400">
                            Sensitive
                          </span>
                        )}
                      </div>
                    </div>
                    {field.editable ? (
                      <input
                        type="text"
                        spellCheck={false}
                        disabled={disabled}
                        value={removeAll || (removeSensitive && field.sensitive) ? "" : field.value}
                        placeholder={disabled ? "Removed on save" : "Empty"}
                        onChange={(e) => updateValue(field.id, e.target.value)}
                        className="ot-input w-full rounded-md border border-[var(--ot-control-border)] bg-[var(--ot-control)] px-2.5 py-1 text-[12.5px] disabled:opacity-45"
                      />
                    ) : (
                      <div className="text-[var(--ot-ink-muted)] truncate ot-tabular" title={field.value}>
                        {removeAll || (removeSensitive && field.sensitive) ? "— stripped —" : field.value}
                      </div>
                    )}
                  </div>
                );
              })}
            </div>
          )}
        </div>
      </SidebarSection>
    </FormShell>
  );
}
