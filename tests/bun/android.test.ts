import { expect, test } from "bun:test";
import { cargoTest, commandTest } from "./suite";

cargoTest("platform unit tests", "-p", "plico-platform");

for (const target of ["aarch64-linux-android", "x86_64-linux-android"]) {
  commandTest(`Android example builds for ${target}`, [
    "cargo",
    "check",
    "--locked",
    "--profile",
    "ci",
    "--target",
    target,
    "-p",
    "android-counter",
  ]);
  test(`Android dependencies stay platform-neutral for ${target}`, () => {
    const tree = (...args: string[]): string => {
      const result = Bun.spawnSync([
        "cargo",
        "tree",
        "--locked",
        "--target",
        target,
        "-e",
        "normal",
        "--prefix",
        "none",
        "--format",
        "{p}",
        ...args,
      ]);
      expect(result.exitCode, result.stderr.toString()).toBe(0);
      return result.stdout.toString();
    };
    expect(tree("-p", "android-counter")).not.toMatch(
      /^(plico-desktop|plico-shell|arboard|tray-icon|rfd|winit) /m,
    );
    expect(
      tree(
        "-p",
        "plico-wgpu",
        "--no-default-features",
        "--features",
        "surface",
      ),
    ).not.toMatch(/^winit /m);
  }, 60_000);
}

commandTest(
  process.env.ANDROID_SERIAL
    ? "Android permission mapping, system dialogs and Activity teardown"
    : "Android Activity compiles and permission mapping follows SDK boundaries",
  ["bash", "scripts/test-android-permissions.sh", ...(process.env.ANDROID_SERIAL ? [] : ["--host-only"])],
);
