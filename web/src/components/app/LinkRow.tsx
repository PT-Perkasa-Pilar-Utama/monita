import type { CSSProperties, MouseEvent, ReactElement, ReactNode } from "react";
import { useNavigate } from "react-router-dom";
import { TableRow } from "@/components/ui/table";
import { BASE } from "@/lib/base";
import { cn } from "@/lib/utils";

// A control inside the row keeps its own click.
const OWN_CLICK = "a, button, input, select, textarea, label, [role=checkbox], [role=menuitem]";

/**
 * A table row that opens `to` from a click anywhere on it. The row's first cell still holds a
 * real link, for the keyboard and for a screen reader; Cmd or Ctrl opens a new tab. With no `to`
 * it is a plain row.
 */
export function LinkRow({ to, state, className, style, children }: { to: string | null; state?: unknown; className?: string; style?: CSSProperties | undefined; children: ReactNode }): ReactElement {
  const navigate = useNavigate();
  if (to === null) {
    return (
      <TableRow className={className} style={style}>
        {children}
      </TableRow>
    );
  }
  const open = (e: MouseEvent<HTMLTableRowElement>): void => {
    if (e.target instanceof Element && e.target.closest(OWN_CLICK)) return;
    if (e.metaKey || e.ctrlKey) window.open(BASE + to, "_blank", "noopener");
    else navigate(to, { state });
  };
  return (
    <TableRow className={cn("cursor-pointer hover:bg-accent", className)} style={style} onClick={open}>
      {children}
    </TableRow>
  );
}

/** The row's own link: plain text that the row's hover already marks. */
export const ROW_LINK = "font-medium outline-none focus-visible:underline";
