import { test } from "bun:test";
import { cargoTestCommand, commandTimeout, runCommand } from "./process";

export function commandTest(name: string, ...commands: string[][]) {
  test(
    name,
    async () => {
      for (const command of commands) await runCommand(command, commandTimeout);
    },
    commands.length * (commandTimeout + 5000),
  );
}

export function cargoTest(name: string, ...args: string[]) {
  commandTest(name, cargoTestCommand(args));
}
