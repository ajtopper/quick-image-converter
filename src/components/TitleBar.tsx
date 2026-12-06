import { Pin } from "lucide-react";
import { RuntimeInfo } from "../types/converter";

interface TitleBarProps {
  alwaysOnTop: boolean;
  runtimeInfo: RuntimeInfo | null;
  onTogglePin: () => void;
}

export function TitleBar({
  alwaysOnTop,
  runtimeInfo,
  onTogglePin,
}: TitleBarProps) {
  const isPortable = runtimeInfo?.portableWritable ?? true;

  return (
    <header className="h-10 px-3.5 bg-slate-900/95 border-b border-white/10 flex items-center justify-between shrink-0">
      <div className="flex items-center gap-2 min-w-0">
        <span className="w-5 h-5 rounded-md bg-gradient-to-br from-sky-400 to-indigo-500 flex items-center justify-center text-[11px] font-bold text-slate-950 shrink-0">
          Q
        </span>
        <span className="text-xs font-semibold tracking-tight text-slate-100 truncate">
          Quick Image Converter
        </span>
        <span
          title={
            runtimeInfo
              ? `Dados e configurações em: ${runtimeInfo.dataDir}`
              : "Modo portátil"
          }
          className={`text-[10px] px-1.5 py-0.5 rounded border shrink-0 ${
            isPortable
              ? "bg-emerald-500/15 text-emerald-300 border-emerald-500/20"
              : "bg-amber-500/15 text-amber-300 border-amber-500/25"
          }`}
        >
          {isPortable ? "Portable" : "Modo Sistema"}
        </span>
      </div>

      <button
        type="button"
        onClick={onTogglePin}
        title="Manter janela sempre no topo"
        className={`px-2 py-1 rounded text-[11px] font-medium border transition flex items-center gap-1 cursor-pointer ${
          alwaysOnTop
            ? "bg-sky-500/20 text-sky-300 border-sky-400/40"
            : "bg-slate-800/80 text-slate-400 border-white/10 hover:text-slate-200"
        }`}
      >
        <Pin className="w-3 h-3" />
        <span>{alwaysOnTop ? "No topo" : "Fixar"}</span>
      </button>
    </header>
  );
}
