// Images picked for a ticket. The server compresses them without loss and checks them again
// (src/platform/lossless), so the page sends each file as it is.
import { t } from "@/lib/i18n";

export const MAX_IMAGES = 4;
export const MAX_IMAGE_BYTES = 10 * 1024 * 1024;
/** All the images of one ticket together. */
export const MAX_TOTAL_BYTES = 15 * 1024 * 1024;
export const IMAGE_TYPES = ["image/png", "image/jpeg", "image/webp"];
const PREVIEW_PX = 160;

/** `id` tells two picks of the same file apart. */
export type PickedImage = { id: number; file: File };

type FileFacts = Pick<File, "name" | "type" | "size">;

/** The files that a ticket with the images `have` still takes, and why the first other stays out. */
export function takeImages<T extends FileFacts>(have: FileFacts[], files: T[]): { taken: T[]; error: string } {
  const taken: T[] = [];
  let error = "";
  let total = have.reduce((sum, f) => sum + f.size, 0);
  for (const f of files) {
    let why = "";
    if (!IMAGE_TYPES.includes(f.type)) why = t("{name} is not a PNG, JPEG or WebP image.", { name: f.name });
    else if (f.size > MAX_IMAGE_BYTES) why = t("{name} is over 10 MB.", { name: f.name });
    else if (have.length + taken.length >= MAX_IMAGES) why = t("A ticket takes up to 4 images.");
    else if (total + f.size > MAX_TOTAL_BYTES) why = t("The images of a ticket must be 15 MB or less together.");
    if (why === "") {
      taken.push(f);
      total += f.size;
    }
    error ||= why;
  }
  return { taken, error };
}

/** The body of a ticket form: JSON, or a form with the images after every other field, because
 * the server checks the fields before it keeps an image. */
export function ticketBody(fields: Record<string, string>, images: PickedImage[]): Record<string, string> | FormData {
  if (images.length === 0) return fields;
  const body = new FormData();
  for (const [name, value] of Object.entries(fields)) body.append(name, value);
  for (const { file } of images) body.append("images", file);
  return body;
}

/** A small copy of the image, whole, as a data URL, which the page's content policy allows. It fails
 * for a file the browser cannot read as a picture. */
export async function previewOf(file: File): Promise<string> {
  const picture = await createImageBitmap(file);
  const scale = Math.min(1, PREVIEW_PX / Math.max(picture.width, picture.height));
  const canvas = document.createElement("canvas");
  canvas.width = Math.max(1, Math.round(picture.width * scale));
  canvas.height = Math.max(1, Math.round(picture.height * scale));
  const ctx = canvas.getContext("2d");
  if (!ctx) throw new Error("no canvas");
  ctx.drawImage(picture, 0, 0, canvas.width, canvas.height);
  picture.close();
  return canvas.toDataURL("image/png");
}
