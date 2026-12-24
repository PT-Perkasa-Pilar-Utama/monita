import type { ReactElement } from "react";
import type { ListSummary } from "@/lib/types";
import { cn } from "@/lib/utils";

/** One sentence over a list that sums up its state: "1 of 4 monitors is down." It takes a colour
 * only when something needs a look. */
export function Overall({ summary }: { summary: ListSummary }): ReactElement {
  return (
    <p
      className={cn(
        "mb-4 rounded-xl border bg-card px-5 py-3 text-[15px] font-medium",
        summary.kind === "down" && "border-down/30 bg-down/8",
        summary.kind === "issue" && "border-issue/30 bg-issue/8",
      )}
    >
      {summary.text}
    </p>
  );
}
