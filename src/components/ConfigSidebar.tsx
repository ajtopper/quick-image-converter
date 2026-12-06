import { AppSettings, OutputFormat } from "../types/converter";

interface ConfigSidebarProps {
  settings: AppSettings;
  onChange: (
    updater: Partial<AppSettings> | ((prev: AppSettings) => AppSettings),
  ) => void;
  onPickCustomDir: () => void;
}

const FORMATS: OutputFormat[] = ["webp", "jpeg", "png"];
const QUALITY_PRESETS = [
  { label: "Compacta", value: 70 },
  { label: "Balanceada", value: 85 },
  { label: "Alta", value: 95 },
] as const;

export function ConfigSidebar({
  settings,
  onChange,
  onPickCustomDir,
}: ConfigSidebarProps) {
  const isWebpLossless = settings.format === "webp" && settings.quality === 100;
  const activeDestPreview =
    settings.useCustomDir && settings.customDir
      ? settings.customDir
      : "<origem>\\quick-converted-images\\";

  return (
    <aside className="w-[275px] shrink-0 bg-slate-950/60 border-r border-white/10 p-3 flex flex-col justify-between overflow-y-auto">
      <div className="space-y-3">
        <div>
          <div className="text-[10px] uppercase tracking-wider text-slate-400 font-semibold mb-1.5">
            Formato de saída
          </div>
          <div className="grid grid-cols-3 gap-1.5 bg-slate-950/80 p-1 rounded-lg border border-white/10">
            {FORMATS.map((fmt) => (
              <button
                key={fmt}
                type="button"
                onClick={() => onChange({ format: fmt })}
                className={`py-1.5 rounded-md text-xs font-semibold transition cursor-pointer ${
                  settings.format === fmt
                    ? "bg-sky-500 text-slate-950 shadow"
                    : "text-slate-300 hover:bg-slate-800/80"
                }`}
              >
                {fmt.toUpperCase()}
              </button>
            ))}
          </div>
        </div>

        {settings.format === "png" ? (
          <div className="rounded-lg bg-slate-900/80 border border-white/10 px-3 py-2 flex items-center justify-between gap-2">
            <div>
              <div className="text-xs font-medium text-slate-200">
                Compressão PNG
              </div>
              <div className="text-[11px] text-slate-400">
                Sem perda • Otimizado (oxipng)
              </div>
            </div>
            <span className="text-[10px] font-semibold px-2 py-0.5 rounded bg-indigo-500/20 text-indigo-300 border border-indigo-400/30 shrink-0">
              Lossless
            </span>
          </div>
        ) : (
          <div className="space-y-1.5">
            <div className="flex items-center justify-between">
              <span className="text-xs text-slate-300 font-medium">
                Qualidade
              </span>
              <span
                className={`text-xs font-mono font-bold ${
                  isWebpLossless ? "text-emerald-300" : "text-sky-300"
                }`}
              >
                {settings.quality}
              </span>
            </div>

            <div className="grid grid-cols-3 gap-1">
              {QUALITY_PRESETS.map((preset) => (
                <button
                  key={preset.value}
                  type="button"
                  onClick={() => onChange({ quality: preset.value })}
                  className={`px-1.5 py-0.5 rounded text-[10px] font-medium border transition cursor-pointer ${
                    settings.quality === preset.value
                      ? "bg-sky-500/20 text-sky-300 border-sky-400/40"
                      : "bg-slate-800/90 text-slate-400 border-white/5 hover:text-slate-200"
                  }`}
                >
                  {preset.label} {preset.value}
                </button>
              ))}
            </div>

            <input
              type="range"
              min={1}
              max={100}
              value={settings.quality}
              onChange={(e) => onChange({ quality: Number(e.target.value) })}
              className="w-full accent-sky-400 h-1.5 bg-slate-800 rounded-lg cursor-pointer"
            />

            {isWebpLossless && (
              <div className="text-[11px] text-emerald-300">
                WebP 100 = modo Lossless ativado
              </div>
            )}
          </div>
        )}

        <div className="pt-2 border-t border-white/10 space-y-2">
          <label className="flex items-center justify-between cursor-pointer">
            <span className="text-xs text-slate-300 font-medium">
              Preservar resolução original
            </span>
            <input
              type="checkbox"
              checked={settings.preserveResolution}
              onChange={(e) =>
                onChange({ preserveResolution: e.target.checked })
              }
              className="accent-sky-400 w-3.5 h-3.5 cursor-pointer"
            />
          </label>

          {!settings.preserveResolution && (
            <div className="space-y-1.5 bg-slate-900/75 border border-white/10 rounded-lg p-2">
              <div className="flex items-center gap-1.5">
                <div className="flex rounded bg-slate-800 p-0.5 text-[11px]">
                  <button
                    type="button"
                    onClick={() => onChange({ resizeMode: "px" })}
                    className={`px-2 py-0.5 rounded cursor-pointer ${
                      settings.resizeMode === "px"
                        ? "bg-sky-500 text-slate-950 font-semibold"
                        : "text-slate-300"
                    }`}
                  >
                    Máx px
                  </button>
                  <button
                    type="button"
                    onClick={() => onChange({ resizeMode: "percent" })}
                    className={`px-2 py-0.5 rounded cursor-pointer ${
                      settings.resizeMode === "percent"
                        ? "bg-sky-500 text-slate-950 font-semibold"
                        : "text-slate-300"
                    }`}
                  >
                    Escala %
                  </button>
                </div>

                {settings.resizeMode === "px" ? (
                  <input
                    type="number"
                    min={16}
                    max={65535}
                    value={settings.maxPx}
                    onChange={(e) =>
                      onChange({
                        maxPx: Math.max(16, Number(e.target.value) || 1920),
                      })
                    }
                    className="w-20 bg-slate-950 border border-white/15 rounded px-2 py-0.5 text-xs text-slate-100 font-mono"
                  />
                ) : (
                  <div className="flex items-center gap-1">
                    <input
                      type="number"
                      min={5}
                      max={100}
                      value={settings.scalePercent}
                      onChange={(e) =>
                        onChange({
                          scalePercent: Math.min(
                            100,
                            Math.max(5, Number(e.target.value) || 75),
                          ),
                        })
                      }
                      className="w-16 bg-slate-950 border border-white/15 rounded px-2 py-0.5 text-xs text-slate-100 font-mono"
                    />
                    <span className="text-[11px] text-slate-400">%</span>
                  </div>
                )}
              </div>

              {settings.resizeMode === "px" && (
                <div className="flex items-center justify-between gap-1">
                  {[1920, 1280, 800].map((px) => (
                    <button
                      key={px}
                      type="button"
                      onClick={() => onChange({ maxPx: px })}
                      className={`flex-1 text-[10px] py-0.5 rounded border cursor-pointer ${
                        settings.maxPx === px
                          ? "bg-sky-500/20 text-sky-300 border-sky-400/40"
                          : "bg-slate-800 text-slate-300 border-white/5 hover:bg-slate-700"
                      }`}
                    >
                      {px}px
                    </button>
                  ))}
                </div>
              )}
            </div>
          )}
        </div>

        <div className="pt-2 border-t border-white/10 space-y-2">
          <div className="flex items-center justify-between gap-2">
            <div className="min-w-0">
              <div className="text-xs text-slate-300 font-medium">
                Destino da saída
              </div>
              <div
                className="text-[11px] text-slate-400 truncate"
                title={activeDestPreview}
              >
                {settings.useCustomDir && settings.customDir
                  ? settings.customDir
                  : "Pasta raiz + quick-converted-images"}
              </div>
            </div>
            <div className="flex items-center gap-1 shrink-0">
              {settings.useCustomDir && (
                <button
                  type="button"
                  onClick={() => onChange({ useCustomDir: false })}
                  className="px-2 py-1 rounded text-[11px] bg-slate-800 hover:bg-slate-700 text-slate-300 border border-white/10 cursor-pointer"
                >
                  Padrão
                </button>
              )}
              <button
                type="button"
                onClick={onPickCustomDir}
                className="px-2 py-1 rounded text-[11px] bg-slate-800 hover:bg-slate-700 text-sky-300 border border-white/10 cursor-pointer"
              >
                Alterar...
              </button>
            </div>
          </div>

          <div className="flex items-center justify-between gap-2 pt-1 border-t border-white/5 text-[11px] text-slate-400">
            <label
              className="flex items-center gap-1.5 cursor-pointer"
              title="Remove GPS, câmera e dados EXIF, mantendo o perfil de cor ICC e orientação correta"
            >
              <input
                type="checkbox"
                checked={settings.stripExif}
                onChange={(e) => onChange({ stripExif: e.target.checked })}
                className="accent-sky-400 cursor-pointer"
              />
              <span>Remover EXIF</span>
            </label>

            <label className="flex items-center gap-1.5 cursor-pointer">
              <input
                type="checkbox"
                checked={settings.overwriteExisting}
                onChange={(e) =>
                  onChange({ overwriteExisting: e.target.checked })
                }
                className="accent-sky-400 cursor-pointer"
              />
              <span>Sobrescrever</span>
            </label>
          </div>
        </div>
      </div>

      <div
        className="mt-2 pt-2 border-t border-white/10 text-[10px] text-slate-400 font-mono truncate"
        title={`Saída: ${activeDestPreview}`}
      >
        → {activeDestPreview}
      </div>
    </aside>
  );
}
