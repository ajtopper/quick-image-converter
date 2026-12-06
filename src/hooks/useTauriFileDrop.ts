import { useEffect, useRef, useState } from "react";
import { getCurrentWebview } from "@tauri-apps/api/webview";

export function useTauriFileDrop(onDropPaths: (paths: string[]) => void) {
  const [isDragging, setIsDragging] = useState(false);
  const callbackRef = useRef(onDropPaths);
  callbackRef.current = onDropPaths;

  useEffect(() => {
    let active = true;
    let unlisten: (() => void) | undefined;

    getCurrentWebview()
      .onDragDropEvent((event) => {
        if (!active) return;
        const { payload } = event;
        if (payload.type === "enter" || payload.type === "over") {
          setIsDragging(true);
        } else if (payload.type === "drop") {
          setIsDragging(false);
          if (payload.paths.length > 0) {
            callbackRef.current(payload.paths);
          }
        } else if (payload.type === "leave") {
          setIsDragging(false);
        }
      })
      .then((fn) => {
        if (active) {
          unlisten = fn;
        } else {
          fn();
        }
      })
      .catch((err) => {
        console.error("Failed to attach Tauri drag-drop listener:", err);
      });

    return () => {
      active = false;
      unlisten?.();
    };
  }, []);

  return isDragging;
}
