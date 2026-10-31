// 图片导入与一次性轮廓描线 —— 移植自 yanami-sec/codex-startup-animation-windows 的 image-settings.js。
// Sobel 梯度 + 方向非极大值抑制 + 贪心路径行走，输出 1920x1080 坐标系的折线数组。

type Path = number[][];

export function vectorize(rgba: Uint8ClampedArray, width: number, height: number): Path[] {
  const count = width * height;
  const gray = new Float32Array(count);
  const mag = new Float32Array(count);
  const angle = new Uint8Array(count);
  const edge = new Uint8Array(count);
  for (let i = 0; i < count; i++) {
    gray[i] = rgba[i * 4] * 0.299 + rgba[i * 4 + 1] * 0.587 + rgba[i * 4 + 2] * 0.114;
  }
  for (let y = 1; y < height - 1; y++) {
    for (let x = 1; x < width - 1; x++) {
      const i = y * width + x;
      const gx =
        -gray[i - width - 1] + gray[i - width + 1] - 2 * gray[i - 1] + 2 * gray[i + 1] -
        gray[i + width - 1] + gray[i + width + 1];
      const gy =
        -gray[i - width - 1] - 2 * gray[i - width] - gray[i - width + 1] +
        gray[i + width - 1] + 2 * gray[i + width] + gray[i + width + 1];
      mag[i] = Math.hypot(gx, gy);
      const a = ((Math.atan2(gy, gx) * 180) / Math.PI + 180) % 180;
      angle[i] = a < 22.5 || a >= 157.5 ? 0 : a < 67.5 ? 1 : a < 112.5 ? 2 : 3;
    }
  }
  const pairs: Array<[number, number]> = [
    [1, -1],
    [width + 1, -width - 1],
    [width, -width],
    [width - 1, -width + 1],
  ];
  for (let y = 2; y < height - 2; y++) {
    for (let x = 2; x < width - 2; x++) {
      const i = y * width + x;
      const [a, b] = pairs[angle[i]];
      if (mag[i] > 32 && mag[i] >= mag[i + a] && mag[i] > mag[i + b]) edge[i] = 1;
    }
  }
  const neighbors = [-width - 1, -width, -width + 1, -1, 1, width - 1, width, width + 1];
  const visited = new Uint8Array(count);
  const paths: Path[] = [];
  const walk = (start: number) => {
    let current = start;
    let previous = -1;
    const points: number[][] = [];
    while (current >= 0 && !visited[current]) {
      visited[current] = 1;
      points.push([current % width, Math.floor(current / width)]);
      let next = -1;
      let best = -Infinity;
      for (const d of neighbors) {
        const n = current + d;
        if (n < 0 || n >= count || !edge[n] || visited[n]) continue;
        const dx = (n % width) - (current % width);
        const dy = Math.floor(n / width) - Math.floor(current / width);
        const score =
          previous < 0
            ? mag[n]
            : dx * ((current % width) - (previous % width)) +
              dy * (Math.floor(current / width) - Math.floor(previous / width));
        if (score > best) {
          best = score;
          next = n;
        }
      }
      previous = current;
      current = next;
    }
    if (points.length >= 8) {
      paths.push(
        points
          .filter((_, i) => i % 2 === 0 || i === points.length - 1)
          .map(([x, y]) => [Math.round((x * 1920) / width), Math.round((y * 1080) / height)]),
      );
    }
  };
  // 先从端点起笔，再走剩下的闭环。
  for (let i = 0; i < count; i++) {
    if (edge[i] && !visited[i] && neighbors.reduce((n, d) => n + (edge[i + d] || 0), 0) <= 1) walk(i);
  }
  for (let i = 0; i < count; i++) {
    if (edge[i] && !visited[i]) walk(i);
  }
  return paths.sort((a, b) => b.length - a.length).slice(0, 1200);
}

const ARTWORK_W = 2304;
const ARTWORK_H = 1296;
const TRACE_W = 960;
const TRACE_H = 540;

export interface ProcessedArtwork {
  image: string;
  contours: Path[];
}

/** 读取用户上传的图片：居中裁切到 16:9、生成存储用 JPEG，并按图片自动生成角色线稿。 */
export async function processArtworkFile(file: File): Promise<ProcessedArtwork> {
  if (file.size > 30 * 1024 * 1024) throw new Error("请选择小于 30 MB 的图片。");
  if (!["image/png", "image/jpeg", "image/webp"].includes(file.type)) {
    throw new Error("请选择 PNG、JPEG 或 WebP 图片。");
  }
  const url = URL.createObjectURL(file);
  const img = new Image();
  try {
    img.src = url;
    await img.decode();
    const canvas = document.createElement("canvas");
    canvas.width = ARTWORK_W;
    canvas.height = ARTWORK_H;
    const ctx = canvas.getContext("2d")!;
    ctx.fillStyle = "#08060d";
    ctx.fillRect(0, 0, ARTWORK_W, ARTWORK_H);
    const scale = Math.max(ARTWORK_W / img.naturalWidth, ARTWORK_H / img.naturalHeight);
    const w = img.naturalWidth * scale;
    const h = img.naturalHeight * scale;
    ctx.drawImage(img, (ARTWORK_W - w) / 2, (ARTWORK_H - h) / 2, w, h);
    const image = canvas.toDataURL("image/jpeg", 0.85);
    const small = document.createElement("canvas");
    small.width = TRACE_W;
    small.height = TRACE_H;
    const smallCtx = small.getContext("2d", { willReadFrequently: true })!;
    smallCtx.drawImage(canvas, 0, 0, TRACE_W, TRACE_H);
    const contours = vectorize(smallCtx.getImageData(0, 0, TRACE_W, TRACE_H).data, TRACE_W, TRACE_H);
    if (!contours.length) throw new Error("这张图片的轮廓太少，请换一张边缘更清晰的照片。");
    return { image, contours };
  } catch (error) {
    throw new Error((error as Error)?.message || "图片无法读取，请换一张图片。");
  } finally {
    URL.revokeObjectURL(url);
  }
}
