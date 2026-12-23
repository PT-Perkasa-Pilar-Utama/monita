import { useState } from "react";
import type { ReactElement } from "react";
import { useOutletContext } from "react-router-dom";
import { MyTickets } from "@/components/app/MyTickets";
import { ReportForm } from "@/components/app/ReportForm";
import { PageHeader } from "@/components/layout/Page";
import { ToggleGroup, ToggleGroupItem } from "@/components/ui/toggle-group";
import { t } from "@/lib/i18n";
import type { PublicSite } from "@/lib/types";

type View = "report" | "mine";

/** The public Ticket tab: report a bug, or follow the ones you sent. Both take the reporter's ref
 * ID, which they type once. A sent report opens the reporter's tickets. */
export function Ticket(): ReactElement {
  const project = useOutletContext<PublicSite>();
  const [view, setView] = useState<View>("report");
  const [refId, setRefId] = useState("");
  const [made, setMade] = useState<number | null>(null);
  return (
    <>
      <PageHeader
        title={t("{project} tickets", { project: project.name })}
        actions={
          <ToggleGroup
            type="single"
            variant="outline"
            value={view}
            onValueChange={(v) => {
              if (!v) return;
              setView(v as View);
              setMade(null);
            }}
          >
            <ToggleGroupItem value="report" className="px-3">
              {t("Report a bug")}
            </ToggleGroupItem>
            <ToggleGroupItem value="mine" className="px-3">
              {t("Your tickets")}
            </ToggleGroupItem>
          </ToggleGroup>
        }
      />
      {/* The form stays in place behind the list, so a look at the tickets loses no text. */}
      <div hidden={view !== "report"}>
        <ReportForm
          key={made ?? "new"}
          slug={project.slug}
          refId={refId}
          onRefId={setRefId}
          onSent={(number) => {
            setMade(number);
            setView("mine");
          }}
        />
      </div>
      {view === "mine" && <MyTickets slug={project.slug} refId={refId} onRefId={setRefId} made={made} />}
    </>
  );
}
