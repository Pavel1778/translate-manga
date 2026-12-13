import { describe, expect, it } from "vitest";
import { resolveStartupAction } from "./startupPath";

describe("resolveStartupAction", () => {
  it("opens saved .zpproj projects as projects", () => {
    expect(resolveStartupAction("/tmp/mts-data/ch1.zpproj")).toBe("project");
    expect(resolveStartupAction("C:\\Users\\me\\chapter.zpproj")).toBe("project");
    expect(resolveStartupAction("/tmp/ch1.zpproj/")).toBe("project");
    expect(resolveStartupAction("  /tmp/Ch1.ZPPROJ  ")).toBe("project");
  });

  it("imports archives", () => {
    expect(resolveStartupAction("/tmp/ch1.zip")).toBe("archive");
    expect(resolveStartupAction("/tmp/ch1.CBZ")).toBe("archive");
  });

  it("imports plain folders", () => {
    expect(resolveStartupAction("/tmp/mts-data/ch1")).toBe("folder");
    expect(resolveStartupAction("/tmp/ch1.zpproj.bak")).toBe("folder");
  });
});
