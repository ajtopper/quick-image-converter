import { ArrowDownToLine, Loader2 } from "lucide-react";
import { OutputFormat } from "../types/converter";

interface DropZoneProps {
  format: OutputFormat;
  isDragging: boolean;
  isConverting: boolean;
  compact: boolean;
  progress: { current: number; total: number };
  destPreview: string;
}

export function DropZone({
  format,
  isDragging,
  isConverting,
  compact,
  progress,
  destPreview,
}: DropZoneProps) {
  const pct =
    progress.total > 0
      ? Math.round((progress.current / progress.total) * 100)
      : 0;

  return (
    <div
      className={`rounded-xl border-2 border-dashed transition-all flex flex-col items-center justify-center text-center px-4 ${
        compact ? "h-32 shrink-0 py-3" : "flex-1 py-6"
      } ${
        isDragging
          ? "border-sky-400 bg-sky-500/15 drop-stripes scale-[1.01]"
          : isConverting
            ? "border-indigo-400/60 bg-indigo-500/10"
            : "border-slate-700 bg-slate-950/45"
      }`}
    >
      {isConverting ? (
        <>
          <div className="flex items-center gap-2 text-sm font-semibold text-indigo-300">
            <Loader2 className="w-4 h-4 animate-spin" />
            <span>
              Convertendo {progress.current} de {progress.total}...
            </span>
          </div>
          <div className="w-56 h-1.5 bg-slate-800 rounded-full overflow-hidden mt-2.5">
            <div
              className="h-full bg-indigo-400 transition-all duration-150"
              style={{ width: `${pct}%` }}
            />
          </div>
        </>
      ) : isDragging ? (
        <>
          <div className="text-base font-semibold text-sky-300">
            Solte para converter agora → {format.toUpperCase()}
          </div>
          <div className="text-xs text-sky-200/80 mt-1 max-w-xs truncate">
            {destPreview}
          </div>
        </>
      ) : (
        <>
          <div className="w-9 h-9 rounded-full bg-sky-500/15 text-sky-300 flex items-center justify-center mb-2">
            <ArrowDownToLine className="w-4 h-4" />
          </div>
          <div className="text-sm font-semibold text-slate-100">
            Arraste e solte imagens ou pastas aqui
          </div>
          <div className="text-[11px] text-slate-400 mt-1">
            Conversão imediata para{" "}
            <strong className="text-slate-200">{format.toUpperCase()}</strong> •
            JPEG, PNG, WebP, BMP, TIFF e GIF
          </div>
        </>
      )}
    </div>
  );
}
