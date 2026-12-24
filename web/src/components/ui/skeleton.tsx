import type { ReactElement } from "react";
import { cn } from "@/lib/utils";

function Skeleton({ className, ...props }: React.HTMLAttributes<HTMLDivElement>): ReactElement {
  return <div className={cn("shimmer rounded-md bg-muted", className)} {...props} />;
}

const NAME = ["w-40", "w-28", "w-52", "w-36", "w-44"];

/** The loading shape of every list: rows as tall as a table's, with a name, the line under it and a value at the right. */
function RowsSkeleton({ rows = 5 }: { rows?: number }): ReactElement {
  return (
    <div aria-hidden="true" className="divide-y">
      {Array.from({ length: rows }, (_, i) => (
        <div key={i} className="flex h-[57px] items-center justify-between gap-6 px-5">
          <div className="flex min-w-0 flex-col gap-2">
            <Skeleton className={cn("h-3 max-w-full", NAME[i % NAME.length])} />
            <Skeleton className="h-2.5 w-64 max-w-full" />
          </div>
          <Skeleton className="h-3 w-16 shrink-0" />
        </div>
      ))}
    </div>
  );
}

/** The same rows in a card with its band, while a whole page or section loads. */
function CardSkeleton({ rows }: { rows?: number }): ReactElement {
  return (
    <div aria-hidden="true" className="overflow-hidden rounded-xl border bg-card">
      <div className="flex h-[52px] items-center border-b bg-paper px-5">
        <Skeleton className="h-3 w-24" />
      </div>
      <RowsSkeleton {...(rows === undefined ? {} : { rows })} />
    </div>
  );
}

export { CardSkeleton, RowsSkeleton, Skeleton };
