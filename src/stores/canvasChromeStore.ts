import { create } from "zustand";
import type { ComfyLocalState, ConnectorState } from "@/types";

interface CanvasChromeStatus {
  running: boolean;
  localState: ComfyLocalState;
  mcpState: ConnectorState;
  mcpTools: number;
}

interface CanvasChromeState extends CanvasChromeStatus {
  start: (() => void) | null;
  stop: (() => void) | null;
  busy: boolean;
  detached: boolean;
  setStatus: (status: CanvasChromeStatus) => void;
  setActions: (actions: {
    start: (() => void) | null;
    stop: (() => void) | null;
  }) => void;
  setBusy: (busy: boolean) => void;
  setDetached: (detached: boolean) => void;
}

export const useCanvasChromeStore = create<CanvasChromeState>((set) => ({
  running: false,
  localState: "stopped",
  mcpState: "stopped",
  mcpTools: 0,
  start: null,
  stop: null,
  busy: false,
  detached: false,
  setStatus: (status) => set(status),
  setActions: (actions) => set(actions),
  setBusy: (busy) => set({ busy }),
  setDetached: (detached) => set({ detached }),
}));
