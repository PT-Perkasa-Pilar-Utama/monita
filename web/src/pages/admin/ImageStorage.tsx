import { useState } from "react";
import type { ComponentProps, ReactElement } from "react";
import { ChoiceCards } from "@/components/app/ChoiceCards";
import { SettingsSection } from "@/components/app/SettingsSection";
import { Plug } from "@/components/icons";
import { PageHeader } from "@/components/layout/Page";
import { Alert, AlertDescription, AlertTitle } from "@/components/ui/alert";
import { Button } from "@/components/ui/button";
import { Field, FieldError, FieldGroup, FieldLabel } from "@/components/ui/field";
import { Input } from "@/components/ui/input";
import { Skeleton } from "@/components/ui/skeleton";
import { Spinner } from "@/components/ui/spinner";
import { api, ApiError, dropField, errorText } from "@/lib/api";
import type { StorageView } from "@/lib/types";
import { useApi } from "@/lib/useApi";
import { toast } from "sonner";

const PATH = "/admin/image-storage";
type Form = { place: StorageView["place"]; endpoint: string; region: string; bucket: string; access_key: string; secret_key: string };
type Text = Exclude<keyof Form, "place">;

function StorageSection({ view, onSaved }: { view: StorageView; onSaved: () => void }): ReactElement {
  const initial: Form = {
    place: view.place,
    endpoint: view.endpoint ?? "",
    region: view.region ?? "us-east-1",
    bucket: view.bucket ?? "",
    access_key: view.access_key ?? "",
    secret_key: "",
  };
  const [form, setForm] = useState(initial);
  const [error, setError] = useState<ApiError | null>(null);
  const [busy, setBusy] = useState<"save" | "test" | null>(null);
  const [tested, setTested] = useState<{ ok: boolean; error?: string } | null>(null);
  const set = (k: keyof Form, v: string): void => {
    setForm((f) => ({ ...f, [k]: v }));
    setError((e) => e && dropField(e, k));
    setTested(null);
  };
  const run = async (what: "save" | "test", call: () => Promise<void>): Promise<void> => {
    setBusy(what);
    setError(null);
    setTested(null);
    try {
      await call();
    } catch (e) {
      setError(e instanceof ApiError ? e : new ApiError(0, "error", errorText(e)));
    } finally {
      setBusy(null);
    }
  };
  const save = (): Promise<void> =>
    run("save", async () => {
      await api(PATH, "PUT", form);
      toast.success("Image storage saved, and the next image goes there.");
      onSaved();
    });
  const test = (): Promise<void> => run("test", async () => setTested(await api(`${PATH}/test`, "POST", form)));
  const text = (k: Text, label: string, extra: Partial<ComponentProps<typeof Input>> = {}): ReactElement => (
    <Field data-invalid={error?.fields[k] ? true : undefined}>
      <FieldLabel htmlFor={`storage-${k}`} required>
        {label}
      </FieldLabel>
      <Input id={`storage-${k}`} className="font-mono" autoComplete="off" spellCheck={false} aria-required aria-invalid={error?.fields[k] ? true : undefined} value={form[k]} onChange={(e) => set(k, e.target.value)} {...extra} />
      {error?.fields[k] && <FieldError>{error.fields[k]}</FieldError>}
    </Field>
  );
  const changed = JSON.stringify(form) !== JSON.stringify(initial);
  return (
    <SettingsSection
      id="image-storage"
      title="Ticket images"
      description="A change applies to new images, and the images already saved stay where they are."
      onSubmit={() => void save()}
      footerNote={error && Object.keys(error.fields).length === 0 ? <span className="text-destructive">{error.message}</span> : undefined}
      footer={
        <>
          {form.place === "bucket" && (
            <Button type="button" variant="secondary" disabled={busy !== null} onClick={() => void test()}>
              {busy === "test" ? <Spinner data-icon="inline-start" /> : <Plug data-icon="inline-start" />}
              Test connection
            </Button>
          )}
          <Button type="submit" disabled={busy !== null || !changed}>
            {busy === "save" && <Spinner data-icon="inline-start" />}
            Save changes
          </Button>
        </>
      }
    >
      <FieldGroup className="gap-5">
        <ChoiceCards
          id="storage-place"
          legend="Saved in"
          value={form.place}
          onChange={(v) => set("place", v)}
          choices={[
            { value: "local", title: "This server", description: `Images go in ${view.folder}, which the nightly backup does not copy.` },
            { value: "bucket", title: "S3-compatible bucket", description: "Images go to MinIO, Cloudflare R2, AWS S3 or another store that takes the S3 API." },
          ]}
        />
        {form.place === "bucket" && (
          <>
            {text("endpoint", "Endpoint URL", { type: "url", placeholder: "https://s3.company.co.id" })}
            <div className="grid gap-5 sm:grid-cols-2">
              {text("bucket", "Bucket name")}
              {text("region", "Region")}
              {text("access_key", "Access key ID")}
              {text("secret_key", "Secret access key", { type: "password", autoComplete: "new-password", placeholder: view.has_secret ? "Leave blank to keep the saved key" : undefined })}
            </div>
          </>
        )}
        {tested && (
          <Alert role="status" variant={tested.ok ? "default" : "destructive"}>
            <AlertTitle>{tested.ok ? "Monita wrote, read and deleted a test file in the bucket." : "Monita could not use the bucket."}</AlertTitle>
            {(tested.error || changed) && (
              <AlertDescription className={tested.ok ? undefined : "font-mono text-[13px] break-all"}>{tested.ok ? "Save changes to use these settings." : tested.error}</AlertDescription>
            )}
          </Alert>
        )}
      </FieldGroup>
    </SettingsSection>
  );
}

/** Admin, Image storage: the folder on this server, or one S3-compatible bucket. */
export function ImageStorage(): ReactElement {
  const res = useApi<StorageView>(PATH);
  return (
    <>
      <PageHeader title="Image storage" />
      {res.data ? <StorageSection key={JSON.stringify(res.data)} view={res.data} onSaved={res.reload} /> : <Skeleton className="h-96 rounded-xl" />}
    </>
  );
}
