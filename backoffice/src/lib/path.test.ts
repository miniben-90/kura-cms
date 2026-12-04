import { expect, it } from "vitest";
import { appPath } from "./path";

it("removes the /admin prefix", () => {
  expect(appPath("/admin")).toBe("/");
  expect(appPath("/admin/")).toBe("/");
  expect(appPath("/admin/library")).toBe("/library");
  expect(appPath("/admin/library/album/3")).toBe("/library/album/3");
  expect(appPath("/library")).toBe("/library");
  expect(appPath("/administrator")).toBe("/administrator");
});

it("prefixes application paths with /admin (links and navigation)", async () => {
  const { appHref: href } = await import("./path");
  expect(href("/")).toBe("/admin");
  expect(href("/library")).toBe("/admin/library");
  expect(href("/library/album/3?x=1")).toBe("/admin/library/album/3?x=1");
  expect(href("text/4")).toBe("/admin/text/4");
});
