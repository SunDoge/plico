import { bun } from "anvix/bun";
import { git } from "anvix/git";
import { workspace } from "anvix/workspace";

workspace({ name: "plico", members: ["website"] });

bun.toolchain({ version: "1.4.5" });

git.repository({
  name: "tyle",
  url: "https://github.com/SunDoge/tyle.git",
  pushUrl: "ssh://git@github.com/SunDoge/tyle.git",
  branch: "main",
});
