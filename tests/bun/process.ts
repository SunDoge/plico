import { once } from "node:events";
import { fileURLToPath } from "node:url";

export const root = fileURLToPath(new URL("../../", import.meta.url));
export const commandTimeout = 20 * 60 * 1000;

function countRustTests(output: string): number {
  let count = 0;
  for (const result of Bun.stripANSI(output).matchAll(/^test result: ok\. (\d+) passed;/gm)) {
    count += Number(result[1]);
  }
  return count;
}

export function cargoPassed(output: string): string {
  const count = countRustTests(output);
  if (!count) throw new Error("No Rust tests executed");
  return `(${count} tests)`;
}

// Cargo exits successfully when a stale filter matches zero tests. Forward its
// stdout as it arrives, keeping just the incomplete line between chunks.
async function relayRustResults(stream: ReadableStream<Uint8Array>) {
  let carry = "";
  let passed = 0;
  const decoder = new TextDecoder();
  for await (const chunk of stream) {
    if (!process.stdout.write(chunk)) await once(process.stdout, "drain");
    const lines = carry + decoder.decode(chunk, { stream: true });
    const end = lines.lastIndexOf("\n") + 1;
    passed += countRustTests(lines.slice(0, end));
    carry = lines.slice(end);
  }
  return passed + countRustTests(carry + decoder.decode());
}

export async function runCommand(command: string[], timeout?: number, verify?: "rust-tests", cwd = root) {
  const child = Bun.spawn(command, {
    cwd,
    stdin: "ignore",
    stdout: verify ? "pipe" : "inherit",
    stderr: "inherit",
    timeout,
  });
  const [status, passed] = await Promise.all([
    child.exited,
    verify ? relayRustResults(child.stdout!) : undefined,
  ]);
  if (status !== 0) {
    throw new Error(
      `${command.join(" ")} exited with ${child.signalCode ?? status}`,
    );
  }
  if (passed === 0) throw new Error(`No Rust tests executed: ${command.join(" ")}`);
}

export function cargoTestCommand(args: string[]): string[] {
  return ["cargo", "test", "--locked", "--profile", "ci", ...args];
}

if (import.meta.main) {
  const args = process.argv.slice(2);
  const inspection = args.some(arg => ["--no-run", "--list", "--help", "-h", "--version", "-V"].includes(arg));
  await runCommand(cargoTestCommand(args), undefined, inspection ? undefined : "rust-tests");
}
