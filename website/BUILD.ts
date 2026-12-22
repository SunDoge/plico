import { commandRun } from "anvix/core";
import { bun } from "anvix/bun";

const site = bun.project();
const build = site.task("build", {
  inputs: ["src/**/*", "static/**/*", "scripts/**/*", "vite.config.js"],
  outputs: ["dist/**"],
  // Cargo tracks Gallery inputs outside this Bun package.
  cache: false,
});
site.service("dev");
site.service("preview", { deps: [build] });
commandRun({ name: "deploy", tool: "cf", args: ["deploy", "dist"], deps: [":build"] });
