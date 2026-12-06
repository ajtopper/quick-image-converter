import { useCallback, useRef, useState } from "react";
import { Channel, invoke } from "@tauri-apps/api/core";
import { open } from "@tauri-apps/plugin-dialog";
import { ConfigSidebar } from "./components/ConfigSidebar";
import { DropZone } from "./components/DropZone";
import { ResultsFeed } from "./components/ResultsFeed";
import { TitleBar } from "./components/TitleBar";
import { usePersistentSettings } from "./hooks/usePersistentSettings";
import { useTauriFileDrop } from "./hooks/useTauriFileDrop";
import { BatchEvent, BatchSummary, ItemResult } from "./types/converter";

export function App() {
  const {
    settings,
    runtimeInfo,
    updateSettings,
    persistNow,
    toggleAlwaysOnTop,
    latestSettingsRef,
  } = usePersistentSettings();

  const [isConverting, setIsConverting] = useState(false);
  const [progress, setProgress] = useState({ current: 0, total: 0 });
  const [results, setResults] = useState<ItemResult[]>([]);
  const [skippedNonImages, setSkippedNonImages] = useState(0);
  const [statusError, setStatusError] = useState<string | null>(null);
  const convertingRef = useRef(false);

  const handleDropPaths = useCallback(
    async (paths: string[]) => {
      if (convertingRef.current || paths.length === 0) return;

      convertingRef.current = true;
      setIsConverting(true);
      setStatusError(null);
      setProgress({ current: 0, total: 0 });

      const currentSettings = latestSettingsRef.current;
      await persistNow(currentSettings);

      const channel = new Channel<BatchEvent>();
      const batchItems: ItemResult[] = [];

      channel.onmessage = (msg) => {
        if (msg.event === "started") {
          setProgress({ current: 0, total: msg.data.totalFiles });
          setSkippedNonImages(msg.data.skippedNonImages);
        } else if (msg.event === "itemFinished") {
          batchItems.push(msg.data);
          setProgress((prev) => ({
            ...prev,
            current: batchItems.length,
          }));
          setResults((prev) => [msg.data, ...prev]);
        }
      };

      try {
        await invoke<BatchSummary>("convert_batch", {
          paths,
          settings: currentSettings,
          channel,
        });
      } catch (err) {
        setStatusError(String(err));
      } finally {
        convertingRef.current = false;
        setIsConverting(false);
      }
    },
    [latestSettingsRef, persistNow],
  );

  const isDragging = useTauriFileDrop(handleDropPaths);

  const handlePickCustomDir = useCallback(async () => {
    try {
      const selected = await open({
        directory: true,
        multiple: false,
        title: "Selecionar pasta de saída",
        defaultPath: latestSettingsRef.current.customDir ?? undefined,
      });
      if (typeof selected === "string" && selected.trim()) {
        updateSettings({
          customDir: selected.trim(),
          useCustomDir: true,
        });
      }
    } catch (err) {
      setStatusError(`Não foi possível abrir o seletor de pastas: ${err}`);
    }
  }, [latestSettingsRef, updateSettings]);

  const handleOpenFolder = useCallback(async (dir: string) => {
    try {
      await invoke("open_output_dir", { path: dir });
    } catch (err) {
      setStatusError(String(err));
    }
  }, []);

  const handleClear = useCallback(() => {
    setResults([]);
    setSkippedNonImages(0);
    setStatusError(null);
  }, []);

  const destPreview =
    settings.useCustomDir && settings.customDir
      ? settings.customDir
      : "Salva em <pasta raiz original>\\quick-converted-images\\";

  return (
    <div className="h-screen w-screen bg-slate-900 text-slate-100 flex flex-col overflow-hidden">
      <TitleBar
        alwaysOnTop={settings.alwaysOnTop}
        runtimeInfo={runtimeInfo}
        onTogglePin={toggleAlwaysOnTop}
      />

      <div className="flex-1 flex min-h-0">
        <ConfigSidebar
          settings={settings}
          onChange={updateSettings}
          onPickCustomDir={handlePickCustomDir}
        />

        <main className="flex-1 p-3 flex flex-col gap-2.5 min-w-0 min-h-0">
          <DropZone
            format={settings.format}
            isDragging={isDragging}
            isConverting={isConverting}
            compact={results.length > 0}
            progress={progress}
            destPreview={destPreview}
          />

          {statusError && (
            <div className="px-3 py-1.5 rounded-lg bg-rose-500/15 border border-rose-500/30 text-[11px] text-rose-200 shrink-0">
              {statusError}
            </div>
          )}

          <ResultsFeed
            results={results}
            skippedNonImages={skippedNonImages}
            onOpenFolder={handleOpenFolder}
            onPickCustomDir={handlePickCustomDir}
            onClear={handleClear}
          />
        </main>
      </div>
    </div>
  );
}

export default App;
