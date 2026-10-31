import { useImageContinueStore } from "@/stores/imageContinueStore";
import { ImageContinueDialog } from "./ImageContinueDialog";

export function ImageContinueHost() {
  const source = useImageContinueStore((state) => state.source);
  const close = useImageContinueStore((state) => state.close);
  if (!source) return null;
  return <ImageContinueDialog key={source.path} source={source} onClose={close} />;
}
