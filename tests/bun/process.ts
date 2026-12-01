import { fileURLToPath } from "node:url";

const root = fileURLToPath(new URL("../../", import.meta.url));
export const commandTimeout = 20 * 60 * 1000;

export async function runCommand(command: string[], timeout?: number) {
  const child = Bun.spawn(command, {
    cwd: root,
    stdin: "ignore",
    stdout: "inherit",
    stderr: "inherit",
    timeout,
  });
  const status = await child.exited;
  if (status !== 0) {
    throw new Error(
      `${command.join(" ")} exited with ${child.signalCode ?? status}`,
    );
  }
}

export function cargoTestCommand(args: string[]): string[] {
  return ["cargo", "test", "--locked", "--profile", "ci", ...args];
}

if (import.meta.main) {
  await runCommand(cargoTestCommand(process.argv.slice(2)));
}
