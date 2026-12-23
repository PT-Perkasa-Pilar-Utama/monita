import type { ReactElement } from "react";
import { ImageIcon } from "@/components/icons";

/** A small picture and a number on a ticket that has images, and nothing on one that has none. */
export function ImageMark({ count }: { count: number }): ReactElement | null {
  if (count === 0) return null;
  const label = count === 1 ? "1 image" : `${count} images`;
  return (
    <span role="img" aria-label={label} title={label} className="inline-flex items-center gap-1 text-xs text-muted-foreground tabular-nums">
      <ImageIcon className="size-3.5" />
      {count}
    </span>
  );
}
