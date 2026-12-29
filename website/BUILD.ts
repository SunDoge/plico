import { commandRun, toolBuild } from "anvix/core";
import { bun } from "anvix/bun";

const site = bun.project();
const gallery = toolBuild({
  name: "gallery",
  tool: "bash",
  args: ["../crates/plico-web-host/web/build.sh"],
});
const pages = site.task("pages", {
  parse: true,
  inputs: ["src/**/*", "static/**/*", "scripts/**/*", "vite.config.js"],
  // Gallery examples and the documentation come from the parent workspace.
  cache: false,
});
const build = site.task("build", {
  after: [gallery],
  deps: [pages],
  script: "pack:gallery",
  inputs: ["scripts/pack-gallery.mjs"],
  outputs: ["dist/**"],
  cache: false,
});
site.service("dev");
site.service("preview", { deps: [build] });
commandRun({ name: "deploy", tool: "cf", args: ["deploy", "dist"], deps: [":build"] });
