import { useId, useState } from "react";
import type { ReactElement, ReactNode } from "react";
import { Slot } from "@radix-ui/react-slot";
import {
  AlertDialog,
  AlertDialogAction,
  AlertDialogCancel,
  AlertDialogContent,
  AlertDialogDescription,
  AlertDialogFooter,
  AlertDialogHeader,
  AlertDialogTitle,
  AlertDialogTrigger,
} from "@/components/ui/alert-dialog";
import { Button } from "@/components/ui/button";
import { PanelStep, usePanel } from "@/components/ui/panel";
import { errorText } from "@/lib/api";
import { useCanEdit } from "@/lib/session";
import { toast } from "sonner";

/**
 * Asks before a risky action: delete, revoke, disable. Cancel takes the focus, so Enter never
 * confirms by default. The confirm button repeats the action's label. Every use changes
 * something, so a supervisor sees neither the dialog nor its trigger.
 */
export function ConfirmDialog({
  trigger,
  open: shown,
  onOpenChange,
  title,
  description,
  action,
  onConfirm,
}: {
  /** The button that opens it. Leave it out and pass `open` to open it from a menu. */
  trigger?: ReactNode;
  open?: boolean;
  onOpenChange?: (open: boolean) => void;
  title: string;
  description: string;
  action: string;
  onConfirm: () => Promise<void>;
}): ReactElement | null {
  const [own, setOwn] = useState(false);
  const open = shown ?? own;
  const setOpen = (o: boolean): void => {
    onOpenChange?.(o);
    if (shown === undefined) setOwn(o);
  };
  const panel = usePanel();
  const [busy, setBusy] = useState(false);
  const heading = useId();
  if (!useCanEdit()) return null;
  const confirm = (): void => {
    setBusy(true);
    onConfirm()
      .then(() => setOpen(false))
      .catch((err: unknown) => toast.error(errorText(err)))
      .finally(() => setBusy(false));
  };
  // Inside a side panel the question takes the panel's foot instead of a dialog on top of it.
  if (panel) {
    return (
      <>
        {trigger && <Slot onClick={() => setOpen(true)}>{trigger}</Slot>}
        {open && (
          <PanelStep panel={panel} onClose={() => setOpen(false)} className="justify-end bg-background/75">
            <div role="alertdialog" aria-labelledby={heading} aria-describedby={`${heading}-text`} className="flex flex-wrap items-end justify-between gap-x-6 gap-y-3 border-t bg-card px-6 py-4">
              <div className="flex max-w-prose min-w-0 flex-col gap-1">
                <h3 id={heading} className="font-semibold">
                  {title}
                </h3>
                <p id={`${heading}-text`} className="text-sm text-muted-foreground">
                  {description}
                </p>
              </div>
              <div className="ml-auto flex gap-2">
                <Button type="button" variant="outline" data-autofocus onClick={() => setOpen(false)}>
                  Cancel
                </Button>
                <Button type="button" variant="destructive" disabled={busy} onClick={confirm}>
                  {action}
                </Button>
              </div>
            </div>
          </PanelStep>
        )}
      </>
    );
  }
  return (
    <AlertDialog open={open} onOpenChange={setOpen}>
      {trigger && <AlertDialogTrigger asChild>{trigger}</AlertDialogTrigger>}
      <AlertDialogContent onOpenAutoFocus={(e) => e.preventDefault()}>
        <AlertDialogHeader>
          <AlertDialogTitle>{title}</AlertDialogTitle>
          <AlertDialogDescription>{description}</AlertDialogDescription>
        </AlertDialogHeader>
        <AlertDialogFooter>
          <AlertDialogCancel autoFocus>Cancel</AlertDialogCancel>
          <AlertDialogAction
            variant="destructive"
            disabled={busy}
            onClick={(e) => {
              e.preventDefault();
              confirm();
            }}
          >
            {action}
          </AlertDialogAction>
        </AlertDialogFooter>
      </AlertDialogContent>
    </AlertDialog>
  );
}
