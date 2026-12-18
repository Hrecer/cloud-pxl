import { useEffect, useRef, useState } from "react";
import {
  ArrowDown,
  ArrowUp,
  Copy,
  Eraser,
  Eye,
  EyeOff,
  Layers2,
  Plus,
  Trash2,
} from "lucide-react";
import { useAppStore } from "@/store/useAppStore";
import { tr } from "@/lib/i18n";
import {
  layerAdd,
  layerClear,
  layerDelete,
  layerDuplicate,
  layerMergeDown,
  layerMetaBegin,
  layerMetaCommit,
  layerMove,
  layerRename,
  layerSetActive,
  layerSetBlend,
  layerSetOpacity,
  layerSetVisible,
  layerThumbnail,
} from "@/lib/api";

const BLEND_MODE_KEYS = [
  "blend.0", "blend.1", "blend.2", "blend.3", "blend.4", "blend.5",
];

interface CtxMenu {
  index: number;
  x: number;
  y: number;
}

export function LayersPanel() {
  const doc = useAppStore((s) => s.doc);
  const [renaming, setRenaming] = useState<number | null>(null);
  const [renameText, setRenameText] = useState("");
  const [ctx, setCtx] = useState<CtxMenu | null>(null);
  const [thumbs, setThumbs] = useState<Map<number, string>>(new Map());
  const dragRef = useRef<{ y: number; index: number; started: boolean } | null>(null);

  // 图层缩略图按稳定图层 ID 缓存，避免重排时闪现错位缩略图；200ms 去抖降低高频开销。
  useEffect(() => {
    if (!doc || doc.width === 0) return;
    let alive = true;
    const handle = window.setTimeout(() => {
      Promise.all(
        doc.layers.map((layer, i) =>
          layerThumbnail(i)
            .then((t) => [layer.id ?? i, `data:image/png;base64,${t.png}`] as const)
            .catch(() => null),
        ),
      ).then((pairs) => {
        if (!alive) return;
        const m = new Map<number, string>();
        for (const p of pairs) if (p) m.set(p[0], p[1]);
        setThumbs(m);
      });
    }, 200);
    return () => {
      alive = false;
      window.clearTimeout(handle);
    };
  }, [doc]);

  // F2 重命名激活层
  useEffect(() => {
    const begin = () => {
      const s = useAppStore.getState();
      if (!s.doc || s.doc.width === 0) return;
      const i = s.doc.activeLayer;
      setRenaming(i);
      setRenameText(s.doc.layers[i]?.name ?? "");
    };
    window.addEventListener("cloudpxl-layer-rename", begin);
    return () => window.removeEventListener("cloudpxl-layer-rename", begin);
  }, []);

  // 右键菜单：点击其他位置/Esc 关闭
  useEffect(() => {
    if (!ctx) return;
    const close = () => setCtx(null);
    const onKey = (e: KeyboardEvent) => {
      if (e.key === "Escape") {
        e.preventDefault();
        e.stopPropagation();
        close();
      }
    };
    document.addEventListener("pointerdown", close);
    window.addEventListener("keydown", onKey, true);
    return () => {
      document.removeEventListener("pointerdown", close);
      window.removeEventListener("keydown", onKey, true);
    };
  }, [ctx]);

  // 拖拽排序（6px 阈值，开始拖拽时创建 meta checkpoint，松手提交单次撤销记录）
  useEffect(() => {
    const onMove = (e: PointerEvent) => {
      const d = dragRef.current;
      if (!d) return;
      if (!d.started) {
        if (Math.abs(e.clientY - d.y) <= 6) return;
        d.started = true;
        void layerMetaBegin();
      }
      const s = useAppStore.getState();
      const currentDoc = s.doc;
      if (!currentDoc || currentDoc.width === 0) return;
      const el = document.elementFromPoint(e.clientX, e.clientY)?.closest(".layer-item") as HTMLElement | null;
      if (!el) return;
      const hover = Number(el.dataset.index);
      const active = d.index;
      if (!Number.isInteger(hover) || hover === active) return;
      const dir = hover > active ? 1 : -1;
      d.index = active + dir;
      void layerMove(active, dir, false);
    };
    const onUp = () => {
      const d = dragRef.current;
      dragRef.current = null;
      if (d?.started) {
        void layerMetaCommit();
      }
    };
    window.addEventListener("pointermove", onMove);
    window.addEventListener("pointerup", onUp);
    return () => {
      window.removeEventListener("pointermove", onMove);
      window.removeEventListener("pointerup", onUp);
    };
  }, []);

  if (!doc) {
    return (
      <div className="panel layers-panel">
        <div className="panel-title">{tr("panel.layers")}</div>
        <div className="panel-empty">{tr("layers.noDoc")}</div>
      </div>
    );
  }

  const commitRename = () => {
    if (renaming !== null) void layerRename(renaming, renameText);
    setRenaming(null);
  };

  const ctxItem = (label: string, enabled: boolean, action: () => void) => (
    <button
      key={label}
      className="ctx-item"
      disabled={!enabled}
      onPointerDown={(e) => e.stopPropagation()}
      onClick={() => {
        setCtx(null);
        action();
      }}
    >
      {label}
    </button>
  );

  // 视觉顺序：顶层（index 最大）在最上方，底层（index 0）在最下方
  const displayIndices = Array.from(
    { length: doc.layers.length },
    (_, k) => doc.layers.length - 1 - k,
  );

  return (
    <div className="panel layers-panel">
      <div className="panel-title">{tr("panel.layers")}</div>
      <div className="layer-actions">
        <button title={tr("layers.new")} onClick={() => void layerAdd()}>
          <Plus size={14} />
        </button>
        <button
          title={tr("layers.duplicate")}
          onClick={() => void layerDuplicate(doc.activeLayer)}
        >
          <Copy size={14} />
        </button>
        <button
          title={tr("layers.mergeDown")}
          onClick={() => void layerMergeDown(doc.activeLayer)}
          disabled={doc.activeLayer <= 0}
        >
          <Layers2 size={14} />
        </button>
        <button
          title={tr("layers.clear")}
          onClick={() => void layerClear()}
          disabled={doc.layers.length === 0}
        >
          <Eraser size={14} />
        </button>
        <button
          title={tr("layers.up")}
          onClick={() => void layerMove(doc.activeLayer, 1)}
          disabled={doc.activeLayer >= doc.layers.length - 1}
        >
          <ArrowUp size={14} />
        </button>
        <button
          title={tr("layers.down")}
          onClick={() => void layerMove(doc.activeLayer, -1)}
          disabled={doc.activeLayer <= 0}
        >
          <ArrowDown size={14} />
        </button>
        <button
          title={tr("layers.delete")}
          onClick={() => void layerDelete(doc.activeLayer)}
          disabled={doc.layers.length <= 1}
        >
          <Trash2 size={14} />
        </button>
      </div>
      {displayIndices.map((i) => {
        const l = doc.layers[i];
        const key = l.id ?? i;
        return (
          <div
            key={key}
            data-index={i}
            className={
              i === doc.activeLayer
                ? "layer-item active"
                : dragRef.current?.started && dragRef.current.index === i
                  ? "layer-item dragging"
                  : "layer-item"
            }
            onPointerDown={(e) => {
              if (e.button === 0) {
                dragRef.current = { y: e.clientY, index: i, started: false };
                if (i !== useAppStore.getState().doc?.activeLayer) void layerSetActive(i);
              }
            }}
            onClick={() => void layerSetActive(i)}
            onContextMenu={(e) => {
              e.preventDefault();
              e.stopPropagation();
              void layerSetActive(i);
              setCtx({ index: i, x: e.clientX, y: e.clientY });
            }}
          >
            <img
              className="layer-thumb"
              src={thumbs.get(key)}
              alt=""
              draggable={false}
              width={28}
              height={28}
            />
            <button
              className="icon-btn"
              title={l.visible ? tr("layers.hide") : tr("layers.show")}
              onPointerDown={(e) => e.stopPropagation()}
              onClick={(e) => {
                e.stopPropagation();
                void layerSetVisible(i, !l.visible);
              }}
            >
              {l.visible ? <Eye size={13} /> : <EyeOff size={13} />}
            </button>
            {renaming === i ? (
              <input
                className="rename-input"
                value={renameText}
                autoFocus
                onPointerDown={(e) => e.stopPropagation()}
                onChange={(e) => setRenameText(e.target.value)}
                onBlur={commitRename}
                onKeyDown={(e) => {
                  if (e.key === "Enter") commitRename();
                  if (e.key === "Escape") {
                    e.stopPropagation();
                    setRenaming(null);
                  }
                }}
                onClick={(e) => e.stopPropagation()}
              />
            ) : (
              <span
                className="layer-name"
                onDoubleClick={(e) => {
                  e.stopPropagation();
                  setRenaming(i);
                  setRenameText(l.name);
                }}
                title={tr("layers.dblRename")}
              >
                {l.name}
              </span>
            )}
          </div>
        );
      })}
      {ctx && (
        <div className="ctx-menu" style={{ left: ctx.x, top: ctx.y }}>
          {ctxItem(tr("layers.rename"), true, () => {
            setRenaming(ctx.index);
            setRenameText(doc.layers[ctx.index]?.name ?? "");
          })}
          {ctxItem(tr("layers.duplicate"), true, () => void layerDuplicate(ctx.index))}
          {ctxItem(tr("layers.mergeDown"), ctx.index > 0, () => void layerMergeDown(ctx.index))}
          <div className="ctx-sep" />
          {ctxItem(tr("layers.up"), ctx.index < doc.layers.length - 1, () => void layerMove(ctx.index, 1))}
          {ctxItem(tr("layers.down"), ctx.index > 0, () => void layerMove(ctx.index, -1))}
          <div className="ctx-sep" />
          {ctxItem(tr("layers.clearItem"), true, () => void layerClear(ctx.index))}
          {ctxItem(tr("layers.delete"), doc.layers.length > 1, () => void layerDelete(ctx.index))}
        </div>
      )}
      {(() => {
        const l = doc.layers[doc.activeLayer];
        if (!l) return null;
        return (
          <div className="layer-props">
            <label>
              {tr("panel.opacity")} {Math.round((l.opacity / 255) * 100)}%
              <input
                type="range"
                min={0}
                max={255}
                value={l.opacity}
                onPointerDown={() => void layerMetaBegin()}
                onPointerUp={() => void layerMetaCommit()}
                onBlur={() => void layerMetaCommit()}
                onChange={(e) => void layerSetOpacity(doc.activeLayer, Number(e.target.value), false)}
              />
            </label>
            <label>
              {tr("layers.blend")}
              <select
                value={l.blendMode}
                onChange={(e) => void layerSetBlend(doc.activeLayer, Number(e.target.value))}
              >
                {BLEND_MODE_KEYS.map((key, i) => (
                  <option key={i} value={i}>
                    {tr(key)}
                  </option>
                ))}
              </select>
            </label>
          </div>
        );
      })()}
    </div>
  );
}
