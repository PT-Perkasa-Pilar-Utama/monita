import { useEffect, useId, useRef, useState } from "react";
import type { ReactElement } from "react";
import { X } from "@/components/icons";
import { Button } from "@/components/ui/button";
import { Field, FieldDescription, FieldError, FieldLabel } from "@/components/ui/field";
import { said, t } from "@/lib/i18n";
import { IMAGE_TYPES, MAX_IMAGES, previewOf, takeImages } from "@/lib/ticketImages";
import type { PickedImage } from "@/lib/ticketImages";
import { cn } from "@/lib/utils";

let lastId = 0;

/** A small copy of a picked file, or its name when the browser cannot read it as a picture. */
function Preview({ file }: { file: File }): ReactElement {
  const [src, setSrc] = useState<string | null>(null);
  const [unreadable, setUnreadable] = useState(false);
  useEffect(() => {
    let shown = true;
    previewOf(file).then(
      (url) => shown && setSrc(url),
      () => shown && setUnreadable(true),
    );
    return () => {
      shown = false;
    };
  }, [file]);
  const box = "size-20 rounded-md border bg-muted";
  if (src) return <img src={src} alt={file.name} title={file.name} className={`${box} object-contain`} />;
  return <div className={`${box} overflow-hidden p-1.5 pt-8 text-xs wrap-anywhere text-muted-foreground`}>{unreadable && file.name}</div>;
}

const hasFiles = (d: DataTransfer | null): d is DataTransfer => d !== null && d.types.includes("Files");

/**
 * The images of a ticket form. A person drops them anywhere on the page, pastes a screenshot, or
 * picks files; each shows small, with a button that takes it out.
 */
export function ImagesField({ images, error, onChange, className }: { images: PickedImage[]; error: string | undefined; onChange: (images: PickedImage[]) => void; className?: string }): ReactElement {
  const id = useId();
  const [refused, setRefused] = useState("");
  const [over, setOver] = useState(false);
  const box = useRef<HTMLDivElement>(null);
  const add = (files: File[]): void => {
    const { taken, error: why } = takeImages(
      images.map((i) => i.file),
      files,
    );
    setRefused(why);
    if (taken.length > 0) onChange([...images, ...taken.map((file) => ({ id: ++lastId, file }))]);
  };
  useEffect(() => {
    // The Ticket page keeps its form while it shows the reporter's tickets; a hidden one takes nothing.
    const hidden = (): boolean => !box.current?.checkVisibility();
    const onPaste = (e: ClipboardEvent): void => {
      const files = [...(e.clipboardData?.files ?? [])];
      if (files.length === 0 || hidden()) return;
      e.preventDefault();
      add(files);
    };
    // The whole page takes a drop: a file let go beside the box would open in place of the form.
    const onDragOver = (e: DragEvent): void => {
      if (!hasFiles(e.dataTransfer) || hidden()) return;
      e.preventDefault();
      setOver(true);
    };
    const onDragLeave = (e: DragEvent): void => {
      if (e.relatedTarget === null) setOver(false);
    };
    const onDrop = (e: DragEvent): void => {
      if (!hasFiles(e.dataTransfer) || hidden()) return;
      e.preventDefault();
      setOver(false);
      add([...e.dataTransfer.files]);
    };
    document.addEventListener("paste", onPaste);
    document.addEventListener("dragover", onDragOver);
    document.addEventListener("dragleave", onDragLeave);
    document.addEventListener("drop", onDrop);
    return () => {
      document.removeEventListener("paste", onPaste);
      document.removeEventListener("dragover", onDragOver);
      document.removeEventListener("dragleave", onDragLeave);
      document.removeEventListener("drop", onDrop);
    };
    // `add` reads the images picked so far, so the listeners follow every render.
  });
  const message = refused || (error && said(error));
  return (
    <Field data-invalid={message ? true : undefined} className={className}>
      <FieldLabel htmlFor={id}>{t("Images")}</FieldLabel>
      <div
        ref={box}
        className={cn(
          "flex min-h-28 flex-1 flex-wrap content-center items-center justify-center gap-3 rounded-lg border border-dashed border-input p-3 text-center text-sm text-muted-foreground transition-colors",
          over && "border-foreground bg-accent",
        )}
      >
        {images.length > 0 && (
          <ul className="flex flex-wrap justify-center gap-3">
            {images.map((image) => (
              <li key={image.id} className="relative">
                <Preview file={image.file} />
                <Button
                  type="button"
                  variant="secondary"
                  size="icon-sm"
                  className="absolute top-0.5 right-0.5 size-6"
                  aria-label={t("Remove {name}", { name: image.file.name })}
                  onClick={() => {
                    setRefused("");
                    onChange(images.filter((i) => i.id !== image.id));
                  }}
                >
                  <X />
                </Button>
              </li>
            ))}
          </ul>
        )}
        {images.length < MAX_IMAGES && (
          <div className="flex flex-wrap items-center justify-center gap-x-2 gap-y-1.5">
            {images.length === 0 && <span className="max-sm:hidden">{t("Drop or paste images here, or")}</span>}
            {/* The label is the button, so the file input itself stays hidden and lends it its focus ring. */}
            <input
              id={id}
              type="file"
              multiple
              accept={IMAGE_TYPES.join(",")}
              className="peer sr-only"
              aria-describedby={`${id}-limit`}
              aria-invalid={message ? true : undefined}
              onChange={(e) => {
                const files = [...(e.target.files ?? [])];
                // Cleared, so the same file can be picked again after it is taken out.
                e.target.value = "";
                add(files);
              }}
            />
            <Button asChild variant="outline" size="sm" className="peer-focus-visible:ring-[3px] peer-focus-visible:ring-ring">
              <label htmlFor={id} className="cursor-pointer">
                {t("Add images")}
              </label>
            </Button>
          </div>
        )}
      </div>
      <FieldDescription id={`${id}-limit`}>{t("Up to 4 PNG, JPEG or WebP images, 10 MB each and 15 MB together.")}</FieldDescription>
      {message && <FieldError>{message}</FieldError>}
    </Field>
  );
}
