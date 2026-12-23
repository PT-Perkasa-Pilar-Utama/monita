import { expect, test } from "bun:test";
import { MAX_IMAGE_BYTES, takeImages, ticketBody } from "@/lib/ticketImages";

const file = (name: string, type = "image/png", size = 1000) => ({ name, type, size });

test("a ticket takes images until it has four", () => {
  const three = [file("a"), file("b"), file("c")];
  expect(takeImages(0, three)).toEqual({ taken: three, error: "" });
  expect(takeImages(2, three)).toEqual({ taken: three.slice(0, 2), error: "A ticket takes up to 4 images." });
  expect(takeImages(4, [file("a")]).taken).toEqual([]);
});

test("a file of another type or over 10 MB stays out and is named, and the others are kept", () => {
  const good = file("shot.png", "image/png", MAX_IMAGE_BYTES);
  expect(takeImages(0, [file("clip.gif", "image/gif"), good])).toEqual({ taken: [good], error: "clip.gif is not a PNG, JPEG or WebP image." });
  expect(takeImages(0, [good, file("photo.jpg", "image/jpeg", MAX_IMAGE_BYTES + 1)])).toEqual({ taken: [good], error: "photo.jpg is over 10 MB." });
});

test("a ticket with images goes as a form with the images last, and one without goes as JSON", () => {
  const fields = { title: "Export", description: "x" };
  expect(ticketBody(fields, [])).toBe(fields);
  const body = ticketBody(fields, [{ file: new File(["1"], "a.png"), preview: "" }, { file: new File(["2"], "b.png"), preview: "" }]) as FormData;
  expect([...body.keys()]).toEqual(["title", "description", "images", "images"]);
});
