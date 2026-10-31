const WIDTH = 2304;
const HEIGHT = 1296;

/** 居中裁切为 16:9 并压缩为存储用 JPEG。 */
export async function processWallpaperFile(file: File): Promise<string> {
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
    canvas.width = WIDTH;
    canvas.height = HEIGHT;
    const ctx = canvas.getContext("2d")!;
    ctx.fillStyle = "#08060d";
    ctx.fillRect(0, 0, WIDTH, HEIGHT);
    const scale = Math.max(WIDTH / img.naturalWidth, HEIGHT / img.naturalHeight);
    const width = img.naturalWidth * scale;
    const height = img.naturalHeight * scale;
    ctx.drawImage(
      img,
      (WIDTH - width) / 2,
      (HEIGHT - height) / 2,
      width,
      height,
    );
    return canvas.toDataURL("image/jpeg", 0.85);
  } catch (error) {
    throw new Error((error as Error)?.message || "图片无法读取，请换一张图片。");
  } finally {
    URL.revokeObjectURL(url);
  }
}
