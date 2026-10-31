import {
  AlertDialog,
  AlertDialogAction,
  AlertDialogCancel,
  AlertDialogContent,
  AlertDialogDescription,
  AlertDialogFooter,
  AlertDialogHeader,
  AlertDialogTitle,
} from "@/components/ui/alert-dialog";
import type { ComfyNodeView } from "@/types";

interface ComfyNodeUninstallDialogProps {
  node: ComfyNodeView | null;
  onClose: () => void;
  onConfirm: () => void;
}

export function ComfyNodeUninstallDialog({
  node,
  onClose,
  onConfirm,
}: ComfyNodeUninstallDialogProps) {
  return (
    <AlertDialog open={Boolean(node)} onOpenChange={(value) => !value && onClose()}>
      <AlertDialogContent>
        <AlertDialogHeader>
          <AlertDialogTitle>卸载这个节点？</AlertDialogTitle>
          <AlertDialogDescription>
            「{node?.name}」的整个节点目录会被删除，此操作无法撤销。
          </AlertDialogDescription>
        </AlertDialogHeader>
        <AlertDialogFooter>
          <AlertDialogCancel>取消</AlertDialogCancel>
          <AlertDialogAction destructive onClick={onConfirm}>
            卸载
          </AlertDialogAction>
        </AlertDialogFooter>
      </AlertDialogContent>
    </AlertDialog>
  );
}
