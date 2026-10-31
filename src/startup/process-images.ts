import { processArtworkFile } from "./vectorize";

export { processArtworkFile };

const AVATAR_SIZE = 640;
const IMAGE_TYPES = ["image/png", "image/jpeg", "image/webp"];

function validate(file: File) {
  if (file.size > 30 * 1024 * 1024) throw new Error("请选择小于 30 MB 的图片。");
  if (!IMAGE_TYPES.includes(file.type)) {
    throw new Error("请选择 PNG、JPEG 或 WebP 图片。");
  }
}

/** 居中裁成方形头像，压缩为启动动画使用的小图。 */
export async function processAvatarFile(file: File): Promise<string> {
  validate(file);
  const url = URL.createObjectURL(file);
  const image = new Image();
  try {
    image.src = url;
    await image.decode();
    const canvas = document.createElement("canvas");
    canvas.width = AVATAR_SIZE;
    canvas.height = AVATAR_SIZE;
    const context = canvas.getContext("2d")!;
    context.fillStyle = "#0b0a10";
    context.fillRect(0, 0, AVATAR_SIZE, AVATAR_SIZE);
    const scale = Math.max(
      AVATAR_SIZE / image.naturalWidth,
      AVATAR_SIZE / image.naturalHeight,
    );
    const width = image.naturalWidth * scale;
    const height = image.naturalHeight * scale;
    context.drawImage(
      image,
      (AVATAR_SIZE - width) / 2,
      (AVATAR_SIZE - height) / 2,
      width,
      height,
    );
    return canvas.toDataURL("image/jpeg", 0.86);
  } catch (error) {
    throw new Error((error as Error)?.message || "头像无法读取，请换一张图片。");
  } finally {
    URL.revokeObjectURL(url);
  }
}
