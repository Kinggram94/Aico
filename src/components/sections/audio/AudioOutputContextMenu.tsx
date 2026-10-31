import { useState } from "react";
import { createPortal } from "react-dom";
import {
  ArrowRightLeft,
  AudioLines,
  FolderPlus,
  Loader2,
  Pencil,
  Save,
} from "lucide-react";
import { api } from "@/lib/api";
import { notify } from "@/lib/toast";
import type { AudioOutput } from "@/types";
import { formatAudioTime } from "./audioUi";

export interface AudioOutputMenuState {
  x: number;
  y: number;
  output: AudioOutput;
}

export function AudioOutputContextMenu({
  menu,
  onClose,
  onUseAsReference,
  onSendToConvert,
  onRename,
  onSaveVoice,
}: {
  menu: AudioOutputMenuState;
  onClose: () => void;
  onUseAsReference: (output: AudioOutput) => void;
  onSendToConvert: (output: AudioOutput) => void;
  onRename: (output: AudioOutput) => void;
  onSaveVoice: (output: AudioOutput) => void;
}) {
  const [saving, setSaving] = useState(false);

  const addToAssets = async () => {
    if (!menu.output.outputPath || saving) return;
    setSaving(true);
    try {
      await api.importAsset(
        menu.output.outputPath,
        "audio",
        "other",
        null,
        `${menu.output.label} ${formatAudioTime(menu.output.durationSec)}`,
      );
      notify.success("已添加到资产库");
      onClose();
    } catch (error) {
      notify.error("添加到资产库失败", error);
    } finally {
      setSaving(false);
    }
  };

  const run = (action: () => void) => {
    action();
    onClose();
  };

  const items = [
    {
      icon: AudioLines,
      label: "用作参考声音",
      run: () => run(() => onUseAsReference(menu.output)),
    },
    {
      icon: ArrowRightLeft,
      label: "发送到声音变换",
      run: () => run(() => onSendToConvert(menu.output)),
    },
    {
      icon: Save,
      label: "保存为音色",
      run: () => run(() => onSaveVoice(menu.output)),
    },
    {
      icon: Pencil,
      label: "重命名",
      run: () => run(() => onRename(menu.output)),
    },
  ];

  return createPortal(
    <>
      <div
        className="fixed inset-0 z-[90]"
        onMouseDown={onClose}
        onContextMenu={(event) => {
          event.preventDefault();
          onClose();
        }}
      />
      <div
        className="fixed z-[91] w-56 rounded-lg border border-border/80 bg-popover/95 p-1 shadow-lift backdrop-blur-xl"
        style={{ left: menu.x, top: menu.y }}
      >
        <div className="truncate px-2.5 py-1.5 text-[9.5px] text-muted-foreground/60">
          {menu.output.label} · {formatAudioTime(menu.output.durationSec)}
        </div>
        {items.map((item) => (
          <button
            key={item.label}
            type="button"
            onClick={item.run}
            className="flex w-full items-center gap-2 rounded-md px-2.5 py-1.5 text-left text-[11px] transition-colors hover:bg-muted/60"
          >
            <item.icon className="size-3.5 shrink-0 text-muted-foreground" />
            {item.label}
          </button>
        ))}
        <button
          type="button"
          disabled={saving}
          onClick={() => void addToAssets()}
          className="flex w-full items-center gap-2 rounded-md px-2.5 py-1.5 text-left text-[11px] transition-colors hover:bg-muted/60 disabled:opacity-60"
        >
          {saving ? (
            <Loader2 className="size-3.5 shrink-0 animate-spin text-muted-foreground" />
          ) : (
            <FolderPlus className="size-3.5 shrink-0 text-muted-foreground" />
          )}
          添加到资产库
        </button>
      </div>
    </>,
    document.body,
  );
}
