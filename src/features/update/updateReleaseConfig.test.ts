import { readFileSync } from "node:fs";
import { resolve } from "node:path";
import { describe, expect, it } from "vitest";

function readWorkspaceFile(relativePath: string): string {
  return readFileSync(resolve(process.cwd(), relativePath), "utf8");
}

describe("update release configuration", () => {
  it("disables the updater in tauri.conf.json (self-hosted build)", () => {
    const config = JSON.parse(readWorkspaceFile("src-tauri/tauri.conf.json")) as {
      plugins?: { updater?: { active?: boolean; endpoints?: string[] } };
      bundle?: { createUpdaterArtifacts?: boolean };
    };

    expect(config.plugins?.updater?.active).toBe(false);
    expect(config.bundle?.createUpdaterArtifacts).toBe(false);
    expect(config.plugins?.updater?.endpoints ?? []).toEqual([]);
  });

  it("generates latest.json asset URLs from the FlynnCoding repo", () => {
    const workflow = readWorkspaceFile(".github/workflows/release.yml");

    expect(workflow).toContain("flynncoding/FlynnCoding/releases/download");
    expect(workflow).not.toContain("zhukunpenglinyutong/desktop-flynncoding/releases/download");
  });
});
