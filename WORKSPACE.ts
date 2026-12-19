import { git } from "anvix/git";
import { workspace } from "anvix/workspace";

workspace({ name: "plico" });

git.repository({
  name: "tyle",
  url: "https://github.com/SunDoge/tyle.git",
  pushUrl: "ssh://git@github.com/SunDoge/tyle.git",
  branch: "feature/plico",
});
