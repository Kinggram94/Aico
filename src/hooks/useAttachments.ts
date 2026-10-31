import { useCallback, useEffect, useState } from "react";
import { getCurrentWebview } from "@tauri-apps/api/webview";
import { open } from "@tauri-apps/plugin-dialog";
import { api } from "@/lib/api";
import { notify } from "@/lib/toast";
import type { Attachment } from "@/types";

const MAX_ATTACHMENTS = 8;
const MAX_IMAGES = 6;

const FILTERS = [
  {
    name: "图片、视频与文本文件",
    extensions: [
      "png", "jpg", "jpeg", "webp", "gif", "bmp",
      "mp4", "webm", "mov", "m4v",
      "txt", "md", "json", "csv", "yaml", "yml", "toml", "xml",
      "js", "ts", "tsx", "jsx", "py", "rs", "go", "java", "c", "cpp",
      "h", "hpp", "cs", "sh", "ps1", "sql", "log", "ini", "css", "html",
    ],
  },
];

export function useAttachments() {
  const [attachments, setAttachments] = useState<Attachment[]>([]);
  const [adding, setAdding] = useState(false);
  const [dragging, setDragging] = useState(false);

  const addPaths = useCallback(async (paths: string[]) => {
    if (!paths.length) return;
    setAdding(true);
    try {
      const current = attachments;
      const room = MAX_ATTACHMENTS - current.length;
      if (room <= 0) {
        notify.warning(`一次最多添加 ${MAX_ATTACHMENTS} 个附件`);
        return;
      }
      let imageCount = current.filter((item) => item.kind === "image").length;
      const added: Attachment[] = [];
      for (const path of paths.slice(0, room)) {
        try {
          const attachment = await api.saveAttachment(path);
          if (attachment.kind === "image") {
            if (imageCount >= MAX_IMAGES) {
              await api.deleteAttachment(attachment.id).catch(() => undefined);
              notify.warning(`一次最多添加 ${MAX_IMAGES} 张图片`);
              continue;
            }
            imageCount += 1;
          }
          added.push(attachment);
        } catch (error) {
          notify.error(`无法添加 ${path.split(/[\\/]/).pop()}`, error);
        }
      }
      if (added.length) {
        setAttachments((value) => [...value, ...added]);
      }
    } finally {
      setAdding(false);
    }
  }, [attachments]);

  const pickFiles = useCallback(async () => {
    const selected = await open({ multiple: true, filters: FILTERS });
    if (!selected) return;
    await addPaths(Array.isArray(selected) ? selected : [selected]);
  }, [addPaths]);

  const addClipboardImages = useCallback(async (files: File[]) => {
    if (!files.length) return;
    setAdding(true);
    try {
      const room = MAX_ATTACHMENTS - attachments.length;
      const images = attachments.filter((item) => item.kind === "image").length;
      const allowed = Math.min(
        room,
        Math.max(0, MAX_IMAGES - images),
        files.length,
      );
      if (allowed <= 0) {
        notify.warning("附件或图片数量已达上限");
        return;
      }
      const added: Attachment[] = [];
      for (const file of files.slice(0, allowed)) {
        const dataUrl = await fileToDataUrl(file);
        const base64 = dataUrl.split(",")[1] ?? "";
        try {
          const attachment = await api.savePastedImage(
            file.name || `粘贴图片-${Date.now()}.png`,
            file.type || "image/png",
            base64,
          );
          added.push(attachment);
        } catch (error) {
          notify.error("粘贴图片失败", error);
        }
      }
      if (added.length) setAttachments((value) => [...value, ...added]);
    } finally {
      setAdding(false);
    }
  }, [attachments]);

  const remove = useCallback(async (id: string) => {
    setAttachments((value) => value.filter((item) => item.id !== id));
    await api.deleteAttachment(id).catch(() => undefined);
  }, []);

  const clear = useCallback(() => setAttachments([]), []);

  useEffect(() => {
    let unlisten: (() => void) | undefined;
    void getCurrentWebview()
      .onDragDropEvent((event) => {
        const payload = event.payload;
        if (payload.type === "enter" || payload.type === "over") {
          setDragging(true);
        } else if (payload.type === "leave") {
          setDragging(false);
        } else if (payload.type === "drop") {
          setDragging(false);
          void addPaths(payload.paths);
        }
      })
      .then((callback) => {
        unlisten = callback;
      })
      .catch(() => undefined);
    return () => unlisten?.();
  }, [addPaths]);

  return {
    attachments,
    adding,
    dragging,
    addPaths,
    pickFiles,
    addClipboardImages,
    remove,
    clear,
  };
}

function fileToDataUrl(file: File) {
  return new Promise<string>((resolve, reject) => {
    const reader = new FileReader();
    reader.onload = () => resolve(String(reader.result));
    reader.onerror = () => reject(reader.error ?? new Error("读取剪贴板图片失败"));
    reader.readAsDataURL(file);
  });
}
