import { FolderOpen, Trash2 } from "lucide-react";
import { ItemResult } from "../types/converter";

interface ResultsFeedProps {
  results: ItemResult[];
  skippedNonImages: number;
  onOpenFolder: (dir: string) => void;
  onPickCustomDir: () => void;
  onClear: () => void;
}

function formatBytes(bytes: number): string {
  if (bytes >= 1_000_000) return `${(bytes / 1_000_000).toFixed(2)} MB`;
  if (bytes >= 1_000) return `${Math.round(bytes / 1_000)} KB`;
  return `${bytes} B`;
}

function formatSavings(srcBytes: number, dstBytes: number): { label: string; positive: boolean } {
  if (srcBytes === 0) return { label: "0%", positive: true };
  const diff = srcBytes - dstBytes;
  const pct = Math.round((Math.abs(diff) / srcBytes) * 100);
  if (diff >= 0) return { label: `-${pct}%`, positive: true };
  return { label: `+${pct}%`, positive: false };
}

export function ResultsFeed({
  results,
  skippedNonImages,
  onOpenFolder,
  onPickCustomDir,
  onClear,
}: ResultsFeedProps) {
  if (results.length === 0) {
    return (
      <div className="text-center text-[11px] text-slate-500 pb-1">
        {skippedNonImages > 0
          ? `${skippedNonImages} arquivo(s) não-imagem ignorado(s) no último drop`
          : "Nenhum lote convertido nesta sessão ainda"}
      </div>
    );
  }

  const okItems = results.filter((r) => r.ok);
  const errCount = results.length - okItems.length;
  const totalSrc = okItems.reduce((acc, r) => acc + r.srcBytes, 0);
  const totalDst = okItems.reduce((acc, r) => acc + (r.dstBytes ?? 0), 0);
  const totalDiff = totalSrc - totalDst;
  const totalPct = totalSrc > 0 ? Math.round((Math.abs(totalDiff) / totalSrc) * 100) : 0;
  const firstOutDir = okItems[0]?.outDir;

  return (
    <div className="flex-1 min-h-0 rounded-xl bg-slate-950/75 border border-white/10 overflow-hidden flex flex-col">
      <div className="px-3 py-2 bg-slate-900/85 border-b border-white/10 flex items-center justify-between gap-2 text-[11px] shrink-0">
        <div className="flex items-center gap-2 min-w-0 truncate">
          <span className="font-semibold text-emerald-300">
            {okItems.length} ok
          </span>
          {errCount > 0 && (
            <span className="font-semibold text-rose-400">
              {errCount} erro
            </span>
          )}
          {okItems.length > 0 && (
            <span className="text-slate-400 truncate">
              • {totalDiff >= 0 ? "Economia" : "Variação"}{" "}
              <strong className="text-slate-200">
                {totalDiff >= 0 ? `-${totalPct}%` : `+${totalPct}%`}
              </strong>{" "}
              ({formatBytes(Math.abs(totalDiff))})
            </span>
          )}
          {skippedNonImages > 0 && (
            <span className="text-slate-500">
              • {skippedNonImages} ignorado(s)
            </span>
          )}
        </div>

        <div className="flex items-center gap-1.5 shrink-0">
          {firstOutDir && (
            <button
              type="button"
              onClick={() => onOpenFolder(firstOutDir)}
              className="px-2 py-0.5 rounded bg-sky-500/20 hover:bg-sky-500/30 text-sky-300 font-medium flex items-center gap-1 cursor-pointer"
            >
              <FolderOpen className="w-3 h-3" />
              <span>Abrir pasta</span>
            </button>
          )}
          <button
            type="button"
            onClick={onClear}
            className="px-2 py-0.5 rounded bg-slate-800 hover:bg-slate-700 text-slate-300 flex items-center gap-1 cursor-pointer"
          >
            <Trash2 className="w-3 h-3" />
            <span>Limpar</span>
          </button>
        </div>
      </div>

      <div className="flex-1 overflow-y-auto divide-y divide-white/5">
        {results.map((item, idx) => {
          if (!item.ok) {
            return (
              <div
                key={`${item.srcPath}-${idx}`}
                className="px-3 py-2 flex items-center justify-between gap-2 text-[11px] bg-rose-500/5"
              >
                <div className="min-w-0">
                  <div className="font-medium text-rose-300 truncate">
                    {item.fileName}
                  </div>
                  <div className="text-[10px] text-rose-300/80">
                    {item.error}
                  </div>
                </div>
                <button
                  type="button"
                  onClick={onPickCustomDir}
                  className="shrink-0 px-2 py-0.5 rounded bg-rose-500/20 hover:bg-rose-500/30 text-rose-200 text-[10px] cursor-pointer"
                >
                  Definir pasta
                </button>
              </div>
            );
          }

          const dstBytes = item.dstBytes ?? 0;
          const savings = formatSavings(item.srcBytes, dstBytes);

          return (
            <div
              key={`${item.srcPath}-${idx}`}
              className="px-3 py-1.5 flex items-center justify-between gap-2 text-[11px] hover:bg-white/[0.02]"
            >
              <div className="min-w-0">
                <div className="font-medium text-slate-200 truncate">
                  {item.fileName} →{" "}
                  <span className="text-sky-300">{item.outName}</span>
                </div>
                <div className="text-[10px] text-slate-400 truncate">
                  {item.dstDims} • {formatBytes(item.srcBytes)} →{" "}
                  {formatBytes(dstBytes)}
                  {item.renamedConflict ? " • Renomeado para evitar conflito" : ""}
                </div>
              </div>

              <div className="flex items-center gap-2 shrink-0">
                <span
                  className={`px-1.5 py-0.5 rounded font-mono font-semibold ${
                    savings.positive
                      ? "bg-emerald-500/15 text-emerald-300"
                      : "bg-amber-500/15 text-amber-300"
                  }`}
                >
                  {savings.label}
                </span>
                <button
                  type="button"
                  onClick={() => onOpenFolder(item.outDir)}
                  title={`Abrir ${item.outDir}`}
                  className="text-slate-400 hover:text-sky-300 p-1 cursor-pointer"
                >
                  <FolderOpen className="w-3.5 h-3.5" />
                </button>
              </div>
            </div>
          );
        })}
      </div>
    </div>
  );
}
