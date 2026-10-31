import { useEffect, useState } from "react";
import { Loader2, PenLine, Play } from "lucide-react";
import { assetUrl } from "@/lib/assets";
import { api } from "@/lib/api";
import { notify } from "@/lib/toast";
import { useChatStore } from "@/stores/chatStore";
import type { Asset } from "@/types";

interface ComposerAssetPickerProps {
  query: string;
  onSelect: (asset: Asset) => void;
  onClose: () => void;
}

function AssetThumb({ asset }: { asset: Asset }) {
  if (asset.kind === "prompt") {
    return (
      <span className="flex size-9 shrink-0 items-center justify-center rounded-md border border-border/60 bg-muted/50 text-muted-foreground">
        <PenLine className="size-3.5" />
      </span>
    );
  }
  return (
    <span className="relative flex size-9 shrink-0 items-center justify-center overflow-hidden rounded-md border border-border/60 bg-muted/50">
      {asset.thumbPath ? (
        <img
          src={assetUrl(asset.thumbPath)}
          alt=""
          loading="lazy"
          className="size-full object-cover"
        />
      ) : asset.kind === "video" ? (
        <video
          src={assetUrl(asset.path)}
          muted
          playsInline
          preload="metadata"
          className="size-full object-cover"
          onLoadedMetadata={(event) => {
            try {
              event.currentTarget.currentTime = 0.1;
            } catch {
              /* 帧预览不可用时保留黑底 */
            }
          }}
        />
      ) : (
        <img
          src={assetUrl(asset.path)}
          alt=""
          loading="lazy"
          className="size-full object-cover"
        />
      )}
      {asset.kind === "video" ? (
        <span className="pointer-events-none absolute inset-0 flex items-center justify-center bg-black/20 text-white">
          <Play className="size-3.5 fill-current" />
        </span>
      ) : null}
    </span>
  );
}

function kindLabel(kind: string) {
  if (kind === "image") return "图片";
  if (kind === "video") return "视频";
  return "提示词";
}

export function ComposerAssetPicker({
  query,
  onSelect,
  onClose,
}: ComposerAssetPickerProps) {
  const projectId = useChatStore(
    (state) =>
      state.conversations.find((item) => item.id === state.currentId)?.projectId ??
      null,
  );
  const [assets, setAssets] = useState<Asset[]>([]);
  const [loading, setLoading] = useState(true);

  useEffect(() => {
    let alive = true;
    void Promise.all([
      api.listAssets("prompt", null, projectId, !projectId),
      api.listAssets("image", null, projectId, !projectId),
      api.listAssets("video", null, projectId, !projectId),
    ])
      .then(([prompts, images, videos]) => {
        if (alive) setAssets([...images, ...videos, ...prompts]);
      })
      .catch((error) => {
        if (alive) notify.error("加载资产失败", error);
      })
      .finally(() => {
        if (alive) setLoading(false);
      });
    return () => {
      alive = false;
    };
  }, [projectId]);

  const keyword = query.trim().toLowerCase();
  const items = assets
    .filter(
      (asset) =>
        !keyword ||
        [asset.name, asset.content, asset.model].some((value) =>
          value.toLowerCase().includes(keyword),
        ),
    )
    .slice(0, 14);

  return (
    <div
      onMouseDown={(event) => event.preventDefault()}
      className="absolute bottom-full left-0 right-0 z-30 mb-2 overflow-hidden rounded-lg border border-border bg-popover/95 shadow-pop backdrop-blur-xl"
    >
      <div className="flex items-center justify-between border-b border-border/60 px-3 py-2 text-[10px] text-muted-foreground">
        <span>引用资产</span>
        <button
          type="button"
          onClick={onClose}
          className="rounded px-1.5 py-0.5 text-[9.5px] hover:bg-muted"
        >
          Esc
        </button>
      </div>
      <div className="max-h-64 overflow-y-auto p-1">
        {loading ? (
          <div className="flex items-center gap-2 px-3 py-4 text-[11px] text-muted-foreground">
            <Loader2 className="size-3.5 animate-spin" /> 正在加载资产…
          </div>
        ) : items.length === 0 ? (
          <div className="px-3 py-4 text-[11px] text-muted-foreground">
            {keyword ? "没有匹配的资产" : "资产库还是空的，先在资产页导入或保存提示词。"}
          </div>
        ) : (
          items.map((asset) => (
            <button
              key={asset.id}
              type="button"
              onClick={() => onSelect(asset)}
              className="flex w-full items-center gap-2 rounded-lg px-2 py-1.5 text-left transition-colors hover:bg-muted/60"
            >
              <AssetThumb asset={asset} />
              <span className="min-w-0 flex-1">
                <span className="block truncate text-[11.5px]">{asset.name}</span>
                <span className="block truncate text-[9.5px] text-muted-foreground">
                  {asset.kind === "image" || asset.kind === "video"
                    ? `${kindLabel(asset.kind)} · 作为附件引用`
                    : asset.content.slice(0, 80) || asset.model}
                </span>
              </span>
              <span className="shrink-0 rounded bg-muted/60 px-1 py-0.5 text-[8.5px] text-muted-foreground">
                {kindLabel(asset.kind)}
              </span>
            </button>
          ))
        )}
      </div>
    </div>
  );
}
