import { appendFileSync, mkdirSync, writeFileSync } from "node:fs";
import { join, resolve } from "node:path";
import { nativeTimeout } from "./commands";

export class NativeReport {
  readonly directory: string;
  private readonly summary: string;

  constructor(
    platform: "linux" | "macos",
    directory: string | undefined,
    details: string[],
  ) {
    const stamp = new Date().toISOString().replace(/[:.]/g, "-");
    this.directory = resolve(
      directory || `reports/${platform}-native/${stamp}-${process.pid}`,
    );
    this.summary = join(this.directory, "summary.txt");
    mkdirSync(this.directory, { recursive: true });

    const gitStatus = this.info("git", "status", "--short");
    writeFileSync(
      this.summary,
      [
        `Plico commit: ${this.info("git", "rev-parse", "HEAD")}`,
        gitStatus
          ? `Worktree: dirty (results include local changes)\n${gitStatus}`
          : "Worktree: clean",
        ...details,
        `Async surface setting: ${process.env.PLICO_WGPU_ASYNC_SURFACE || "default"}`,
        this.info("rustc", "--version"),
        this.info("cargo", "--version"),
      ].join("\n") + "\n",
    );
    console.log(`Native check reports: ${this.directory}`);
  }

  private info(...command: string[]): string {
    const result = Bun.spawnSync(command);
    if (result.exitCode !== 0) {
      throw new Error(
        `${command.join(" ")} failed: ${result.stderr.toString()}`,
      );
    }
    return result.stdout.toString().trim();
  }

  private record(text: string) {
    appendFileSync(this.summary, `${text}\n`);
  }

  async stage(
    name: string,
    command: string[],
    verify: (output: string) => string,
  ) {
    const log = join(this.directory, `${name}.log`);
    writeFileSync(log, "");
    const tee = async (stream: ReadableStream<Uint8Array>) => {
      for await (const chunk of stream) {
        appendFileSync(log, chunk);
        process.stdout.write(chunk);
      }
    };

    try {
      const child = Bun.spawn(command, {
        stdin: "ignore",
        stdout: "pipe",
        stderr: "pipe",
        timeout: nativeTimeout - 5_000,
      });
      const [status] = await Promise.all([
        child.exited,
        tee(child.stdout),
        tee(child.stderr),
      ]);
      if (status !== 0) {
        throw new Error(
          `${command.join(" ")} exited with ${child.signalCode ?? status}`,
        );
      }
      this.record(`PASS ${name} ${verify(await Bun.file(log).text())}`);
    } catch (error) {
      this.record(`FAIL ${name}: ${String(error)}`);
      throw error;
    }
  }
}

export function cargoPassed(output: string): string {
  const count = Array.from(
    output.matchAll(/^test result: ok\. (\d+) passed;/gm),
    (match) => Number(match[1]),
  ).reduce((total, passed) => total + passed, 0);
  if (count === 0) throw new Error("No native tests executed");
  return `(${count} tests)`;
}

export function windowPassed(output: string): string[] {
  const lines = output.split(/\r?\n/);
  const marker = lines.find((line) =>
    line.startsWith("surface-lifecycle: PASS "),
  );
  if (!marker) throw new Error("Live window completion marker missing");
  const adapter = lines.filter((line) => line.startsWith("surface-adapter: "));
  return [marker, ...adapter];
}
