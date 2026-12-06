import { useCallback, useEffect, useRef, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import { getCurrentWindow } from "@tauri-apps/api/window";
import { AppSettings, DEFAULT_SETTINGS, RuntimeInfo } from "../types/converter";

export function usePersistentSettings() {
  const [settings, setSettings] = useState<AppSettings>(DEFAULT_SETTINGS);
  const [runtimeInfo, setRuntimeInfo] = useState<RuntimeInfo | null>(null);
  const [loaded, setLoaded] = useState(false);
  const debounceTimer = useRef<number | null>(null);
  const latestSettings = useRef<AppSettings>(DEFAULT_SETTINGS);

  useEffect(() => {
    let cancelled = false;

    async function bootstrap() {
      try {
        const [initialSettings, info] = await Promise.all([
          invoke<AppSettings>("load_settings"),
          invoke<RuntimeInfo>("get_runtime_info"),
        ]);
        if (cancelled) return;
        latestSettings.current = initialSettings;
        setSettings(initialSettings);
        setRuntimeInfo(info);
        await getCurrentWindow().setAlwaysOnTop(initialSettings.alwaysOnTop);
      } catch (err) {
        console.error("Failed to load initial settings:", err);
      } finally {
        if (!cancelled) setLoaded(true);
      }
    }

    bootstrap();
    return () => {
      cancelled = true;
      if (debounceTimer.current !== null) {
        window.clearTimeout(debounceTimer.current);
      }
    };
  }, []);

  const persistNow = useCallback(async (next: AppSettings) => {
    if (debounceTimer.current !== null) {
      window.clearTimeout(debounceTimer.current);
      debounceTimer.current = null;
    }
    try {
      await invoke("save_settings", { settings: next });
    } catch (err) {
      console.error("Failed to persist settings:", err);
    }
  }, []);

  const updateSettings = useCallback(
    (updater: Partial<AppSettings> | ((prev: AppSettings) => AppSettings)) => {
      setSettings((prev) => {
        const next =
          typeof updater === "function" ? updater(prev) : { ...prev, ...updater };
        latestSettings.current = next;

        if (loaded) {
          if (debounceTimer.current !== null) {
            window.clearTimeout(debounceTimer.current);
          }
          debounceTimer.current = window.setTimeout(() => {
            void invoke("save_settings", { settings: latestSettings.current }).catch(
              (err) => console.error("Debounced save failed:", err),
            );
          }, 250);
        }

        return next;
      });
    },
    [loaded],
  );

  const toggleAlwaysOnTop = useCallback(async () => {
    const nextPinned = !latestSettings.current.alwaysOnTop;
    try {
      await getCurrentWindow().setAlwaysOnTop(nextPinned);
      updateSettings({ alwaysOnTop: nextPinned });
    } catch (err) {
      console.error("Failed to toggle alwaysOnTop:", err);
    }
  }, [updateSettings]);

  return {
    settings,
    runtimeInfo,
    loaded,
    updateSettings,
    persistNow,
    toggleAlwaysOnTop,
    latestSettingsRef: latestSettings,
  };
}
