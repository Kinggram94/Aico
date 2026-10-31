import { create } from "zustand";
import type { ImageContinueMode } from "@/lib/imageContinue";

export interface ImageContinueSource {
  name: string;
  path: string;
  thumbPath?: string | null;
  prompt?: string;
  negativePrompt?: string;
  workflowFilename?: string;
  attachmentId?: string;
  assetId?: string;
  projectId?: string | null;
  mode?: ImageContinueMode;
}

interface ImageContinueState {
  source: ImageContinueSource | null;
  open: (source: ImageContinueSource) => void;
  close: () => void;
}

export const useImageContinueStore = create<ImageContinueState>((set) => ({
  source: null,
  open: (source) => set({ source }),
  close: () => set({ source: null }),
}));
