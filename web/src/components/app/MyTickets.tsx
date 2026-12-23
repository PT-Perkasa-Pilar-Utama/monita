import { useEffect, useState } from "react";
import type { FormEvent, ReactElement } from "react";
import { RefIdField } from "@/components/app/RefIdField";
import { CheckCircle } from "@/components/icons";
import { TableEmpty } from "@/components/list/TableEmpty";
import { Alert, AlertTitle } from "@/components/ui/alert";
import { Badge } from "@/components/ui/badge";
import { Button } from "@/components/ui/button";
import { Card } from "@/components/ui/card";
import { Spinner } from "@/components/ui/spinner";
import { Table, TableBody, TableCell, TableHead, TableHeader, TableRow } from "@/components/ui/table";
import { api, ApiError, asApiError } from "@/lib/api";
import { said, t } from "@/lib/i18n";
import { reasonLabel, stageLabel } from "@/lib/tickets";
import { stamp } from "@/lib/time";
import type { MyTicket } from "@/lib/types";

/** A reporter's own tickets: title, number, column and when each last moved. It reads them at once
 * when the ref ID is already known. `made` is the ticket a report just became. */
export function MyTickets({ slug, refId, onRefId, made }: { slug: string; refId: string; onRefId: (v: string) => void; made: number | null }): ReactElement {
  const [tickets, setTickets] = useState<MyTicket[] | null>(null);
  const [error, setError] = useState<ApiError | null>(null);
  const [looking, setLooking] = useState(false);
  const show = async (): Promise<void> => {
    setLooking(true);
    setError(null);
    try {
      setTickets((await api<{ tickets: MyTicket[] }>(`/public/${slug}/mine`, "POST", { ref_id: refId.trim() })).tickets);
    } catch (e) {
      setTickets(null);
      setError(asApiError(e));
    } finally {
      setLooking(false);
    }
  };
  useEffect(() => {
    if (refId.trim() !== "") void show();
    // Once, for the ref ID the form already holds; a new one waits for the button.
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, []);
  const look = (e: FormEvent): void => {
    e.preventDefault();
    void show();
  };
  const message = error?.fields.ref_id ?? error?.message;
  return (
    <div className="flex flex-col gap-5">
      {made !== null && (
        <Alert role="status">
          <CheckCircle />
          <AlertTitle>{t("Thanks, your report is ticket #{n}.", { n: made })}</AlertTitle>
        </Alert>
      )}
      <Card className="gap-0 overflow-hidden py-0">
        <form onSubmit={look} noValidate className="flex flex-wrap items-end gap-3 px-5 py-5">
          <RefIdField
            id="m-ref"
            className="min-w-0 flex-1 basis-64 sm:max-w-md"
            value={refId}
            error={message && said(message)}
            onChange={(v) => {
              onRefId(v);
              setError(null);
            }}
          />
          <Button type="submit" variant="secondary" disabled={looking || refId.trim() === ""} className={message ? "mb-7" : undefined}>
            {looking && <Spinner data-icon="inline-start" />}
            {t("Show my tickets")}
          </Button>
        </form>
        {tickets && (
          <div className="border-t">
            {tickets.length === 0 ? (
              <TableEmpty title={t("No tickets yet")} description={t("Your reports will show here once you send one.")} />
            ) : (
              <Table>
                <TableHeader>
                  <TableRow>
                    <TableHead>{t("Ticket")}</TableHead>
                    <TableHead>{t("Column")}</TableHead>
                    <TableHead className="text-right max-sm:hidden">{t("Updated")}</TableHead>
                  </TableRow>
                </TableHeader>
                <TableBody>
                  {tickets.map((ticket) => (
                    <TableRow key={ticket.number}>
                      <TableCell className="max-w-44 whitespace-normal sm:max-w-96">
                        <span className="font-medium">{ticket.title}</span>
                        <div className="font-mono text-xs text-muted-foreground">#{ticket.number}</div>
                      </TableCell>
                      <TableCell>
                        <span className="flex flex-wrap gap-1.5">
                          <Badge variant="neutral">{stageLabel(ticket.stage)}</Badge>
                          {ticket.close_reason && <Badge variant="outline">{reasonLabel(ticket.close_reason)}</Badge>}
                        </span>
                      </TableCell>
                      <TableCell className="text-right font-mono text-[13px] text-muted-foreground max-sm:hidden">{stamp(ticket.updated_at)}</TableCell>
                    </TableRow>
                  ))}
                </TableBody>
              </Table>
            )}
          </div>
        )}
      </Card>
    </div>
  );
}
