import { Toaster as Sonner, type ToasterProps } from "sonner";

export function Toaster(props: ToasterProps) {
  return (
    <Sonner
      position="top-center"
      offset={44}
      richColors={false}
      duration={2000}
      {...props}
      toastOptions={{
        classNames: {
          toast:
            "!left-0 !right-0 !mx-auto !w-fit !min-w-[160px] !max-w-[340px] !rounded-xl !border !border-border !bg-popover !px-3.5 !py-2.5 !font-sans !text-[13px] !text-popover-foreground !shadow-lift",
          title: "!leading-[1.35]",
          description: "!mt-0.5 !leading-[1.45] !text-muted-foreground",
          actionButton: "!rounded-md !bg-primary !text-primary-foreground",
          cancelButton: "!rounded-md !bg-muted !text-foreground",
          success: "!border-success/30",
          error: "!border-destructive/30",
          warning: "!border-warning/30",
        },
        ...props.toastOptions,
      }}
    />
  );
}
