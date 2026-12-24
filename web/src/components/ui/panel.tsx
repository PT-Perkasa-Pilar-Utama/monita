import { createContext, useContext, useEffect, useRef } from "react";
import type { ReactElement, ReactNode, RefObject } from "react";
import { createPortal } from "react-dom";
import { cn } from "@/lib/utils";

/** The open side panel: its element, and what Escape closes before the panel itself. */
export type Panel = { el: HTMLElement; escape: RefObject<(() => void) | null> };

export const PanelContext = createContext<Panel | null>(null);

/** The side panel this component is in, or null on a page. */
export const usePanel = (): Panel | null => useContext(PanelContext);

/**
 * A second step inside a side panel, such as a question or a guide, in place of a dialog on top of
 * it. It covers the panel, and the rest of the panel takes no focus or clicks until it closes.
 * Escape closes this step only, and the focus goes back to where it was.
 */
export function PanelStep({ panel, onClose, className, children }: { panel: Panel; onClose: () => void; className?: string; children: ReactNode }): ReactElement {
  const self = useRef<HTMLDivElement>(null);
  const close = useRef(onClose);
  close.current = onClose;
  useEffect(() => {
    const before = document.activeElement;
    const rest = [...panel.el.children].filter((el): el is HTMLElement => el instanceof HTMLElement && el !== self.current && !el.inert);
    for (const el of rest) el.inert = true;
    self.current?.querySelector<HTMLElement>("[data-autofocus]")?.focus();
    panel.escape.current = () => close.current();
    return () => {
      panel.escape.current = null;
      for (const el of rest) el.inert = false;
      if (before instanceof HTMLElement && before.isConnected) before.focus();
    };
  }, [panel]);
  return createPortal(
    <div ref={self} className={cn("absolute inset-0 z-10 flex flex-col", className)}>
      {children}
    </div>,
    panel.el,
  );
}
