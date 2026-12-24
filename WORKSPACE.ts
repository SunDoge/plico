import { bun } from "anvix/bun";
import { workspace } from "anvix/workspace";

workspace({ name: "plico", members: ["website"] });

bun.toolchain({ version: "1.4.5" });
