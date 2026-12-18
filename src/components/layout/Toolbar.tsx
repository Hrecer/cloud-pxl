import {
  ArrowLeftRight,
  Brush,
  Check,
  Circle,
  Eraser,
  FlipHorizontal2,
  FlipVertical2,
  Lasso,
  Minus,
  Move,
  PaintBucket,
  Pipette,
  Square,
  SquareDashed,
  Wand2,
} from "lucide-react";
import {
  selectionFloatBegin,
  selectionFloatCommit,
  setCurrentRadius,
  setFgColorPref,
  setToolPref,
  setWandTolerancePref,
} from "@/lib/api";
import { tr } from "@/lib/i18n";
import { useAppStore } from "@/store/useAppStore";
import type { ToolName } from "@/lib/types";

const TOOLS: { name: ToolName; icon: React.ReactNode; labelKey: string; key: string }[] = [
  { name: "brush", icon: <Brush size={15} />, labelKey: "tool.brush", key: "B" },
  { name: "eraser", icon: <Eraser size={15} />, labelKey: "tool.eraser", key: "E" },
  { name: "fill", icon: <PaintBucket size={15} />, labelKey: "tool.fill", key: "F/G" },
  { name: "picker", icon: <Pipette size={15} />, labelKey: "tool.picker", key: "I" },
  { name: "line", icon: <Minus size={15} />, labelKey: "tool.line", key: "K" },
  { name: "rect", icon: <Square size={15} />, labelKey: "tool.rect", key: "R" },
  { name: "ellipse", icon: <Circle size={15} />, labelKey: "tool.ellipse", key: "O" },
  { name: "select", icon: <SquareDashed size={15} />, labelKey: "tool.select", key: "V/S" },
  { name: "wand", icon: <Wand2 size={15} />, labelKey: "tool.wand", key: "M/W" },
  { name: "lasso", icon: <Lasso size={15} />, labelKey: "tool.lasso", key: "U/L" },
];

export function Toolbar() {
  const tool = useAppStore((s) => s.tool);
  const fgColor = useAppStore((s) => s.fgColor);
  const bgColor = useAppStore((s) => s.bgColor);
  const swapColors = useAppStore((s) => s.swapColors);
  const setBgColor = useAppStore((s) => s.setBgColor);
  const radius = useAppStore((s) => s.radius);
  const wandTolerance = useAppStore((s) => s.wandTolerance);
  const mirrorX = useAppStore((s) => s.mirrorX);
  const mirrorY = useAppStore((s) => s.mirrorY);
  const shapeFilled = useAppStore((s) => s.shapeFilled);
  const setMirrorX = useAppStore((s) => s.setMirrorX);
  const setMirrorY = useAppStore((s) => s.setMirrorY);
  const setShapeFilled = useAppStore((s) => s.setShapeFilled);
  const hasSelection = useAppStore((s) => Boolean(s.doc?.selection));
  const moveSel = useAppStore((s) => s.moveSel);
  const hasRadius =
    tool === "brush" ||
    tool === "eraser" ||
    tool === "line" ||
    tool === "rect" ||
    tool === "ellipse";

  return (
    <div className="toolbar">
      {TOOLS.map((t) => (
        <button
          key={t.name}
          className={tool === t.name ? "tool-btn active" : "tool-btn"}
          title={`${tr(t.labelKey)} (${t.key})`}
          onClick={() => void setToolPref(t.name)}
        >
          {t.icon}
        </button>
      ))}
      <span className="menu-sep" />
      <button
        className={mirrorX ? "tool-btn active" : "tool-btn"}
        title={tr("tool.mirrorX")}
        onClick={() => setMirrorX(!mirrorX)}
      >
        <FlipHorizontal2 size={15} />
      </button>
      <button
        className={mirrorY ? "tool-btn active" : "tool-btn"}
        title={tr("tool.mirrorY")}
        onClick={() => setMirrorY(!mirrorY)}
      >
        <FlipVertical2 size={15} />
      </button>
      {(tool === "rect" || tool === "ellipse") && (
        <button
          className={shapeFilled ? "tool-btn active" : "tool-btn"}
          title={shapeFilled ? tr("tool.filled") : tr("tool.outline")}
          onClick={() => setShapeFilled(!shapeFilled)}
        >
          <span>{shapeFilled ? tr("tool.filled") : tr("tool.outline")}</span>
        </button>
      )}
      {hasRadius && (
        <label className="radius-label" title={`${radius * 2 + 1}×${radius * 2 + 1} px`}>
          {tr("tool.radius")}
          <input
            type="range"
            min={0}
            max={32}
            value={radius}
            onChange={(e) => void setCurrentRadius(Number(e.target.value))}
          />
          <input
            type="number"
            min={0}
            max={32}
            value={radius}
            onChange={(e) => void setCurrentRadius(Math.max(0, Math.min(32, Number(e.target.value) || 0)))}
          />
          <span className="radius-px">({radius * 2 + 1}px)</span>
        </label>
      )}
      {tool === "wand" && (
        <label className="radius-label">
          {tr("tool.wandTolerance")}
          <input
            type="range"
            min={0}
            max={255}
            value={wandTolerance}
            onChange={(e) => void setWandTolerancePref(Number(e.target.value))}
          />
          <input
            type="number"
            min={0}
            max={255}
            value={wandTolerance}
            onChange={(e) => void setWandTolerancePref(Math.max(0, Math.min(255, Number(e.target.value) || 0)))}
          />
        </label>
      )}
      {hasSelection && (
        <button
          className={moveSel ? "tool-btn active" : "tool-btn"}
          title={`${tr("edit.moveSel")} (Ctrl+T)`}
          onClick={() => {
            if (moveSel) void selectionFloatCommit();
            else void selectionFloatBegin();
          }}
        >
          {moveSel ? <Check size={14} /> : <Move size={14} />}
          <span>{moveSel ? tr("dlg.apply") : tr("edit.moveSel")}</span>
        </button>
      )}
      <span className="spacer" />
      <div className="dual-colors">
        <input
          type="color"
          title={tr("tool.fgColor")}
          value={`#${hex(fgColor.r)}${hex(fgColor.g)}${hex(fgColor.b)}`}
          onChange={(e) => {
            const v = e.target.value;
            void setFgColorPref({
              r: parseInt(v.slice(1, 3), 16),
              g: parseInt(v.slice(3, 5), 16),
              b: parseInt(v.slice(5, 7), 16),
              a: fgColor.a,
            });
          }}
        />
        <button
          className="tool-btn swap-btn"
          title={tr("tool.swapColor")}
          onClick={() => {
            swapColors();
            const nextFg = useAppStore.getState().fgColor;
            void setFgColorPref(nextFg);
          }}
        >
          <ArrowLeftRight size={13} />
        </button>
        <input
          type="color"
          title={tr("tool.bgColor")}
          value={`#${hex(bgColor.r)}${hex(bgColor.g)}${hex(bgColor.b)}`}
          onChange={(e) => {
            const v = e.target.value;
            setBgColor({
              r: parseInt(v.slice(1, 3), 16),
              g: parseInt(v.slice(3, 5), 16),
              b: parseInt(v.slice(5, 7), 16),
              a: bgColor.a,
            });
          }}
        />
      </div>
    </div>
  );
}

function hex(n: number): string {
  return n.toString(16).padStart(2, "0");
}
