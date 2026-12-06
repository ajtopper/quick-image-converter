export type OutputFormat = "webp" | "jpeg" | "png";
export type ResizeMode = "px" | "percent";

export interface AppSettings {
  format: OutputFormat;
  quality: number;
  preserveResolution: boolean;
  resizeMode: ResizeMode;
  maxPx: number;
  scalePercent: number;
  useCustomDir: boolean;
  customDir: string | null;
  stripExif: boolean;
  overwriteExisting: boolean;
  alwaysOnTop: boolean;
}

export const DEFAULT_SETTINGS: AppSettings = {
  format: "webp",
  quality: 85,
  preserveResolution: true,
  resizeMode: "px",
  maxPx: 1920,
  scalePercent: 75,
  useCustomDir: false,
  customDir: null,
  stripExif: true,
  overwriteExisting: false,
  alwaysOnTop: false,
};

export interface RuntimeInfo {
  portableWritable: boolean;
  dataDir: string;
}

export interface ItemResult {
  srcPath: string;
  fileName: string;
  outPath: string | null;
  outName: string | null;
  outDir: string;
  srcDims: string;
  dstDims: string | null;
  srcBytes: number;
  dstBytes: number | null;
  ok: boolean;
  renamedConflict: boolean;
  error: string | null;
}

export interface BatchSummary {
  okCount: number;
  errorCount: number;
  skippedCount: number;
  totalSrcBytes: number;
  totalDstBytes: number;
}

export type BatchEvent =
  | {
      event: "started";
      data: { totalFiles: number; skippedNonImages: number };
    }
  | {
      event: "itemFinished";
      data: ItemResult;
    };
