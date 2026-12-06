import { beforeAll, test } from "bun:test";
import { mkdir, rename, rm } from "node:fs/promises";
import { dirname, join } from "node:path";
import { cargoTestCommand, commandTimeout, root, runCommand } from "./process";

type Target = "lib" | { test: string };
export type Selection = {
  title: string;
  package: string;
  targets: Target[];
  args?: string[];
};

type Artifact = {
  reason: "compiler-artifact";
  manifest_path: string;
  target: { name: string; kind: string[] };
  profile: { test: boolean };
  executable: string | null;
};

const manifestPath = join(root, "reports", "bun", `gpu-${process.platform}-${process.arch}.json`);

export async function buildGpuTests(selections: Selection[], features: string[]) {
  const packages = new Set(selections.map(selection => selection.package));
  const targets = selections.flatMap(selection => selection.targets);
  const tests = new Set(targets.flatMap(target => target === "lib" ? [] : [target.test]));
  const command = cargoTestCommand([
    ...[...packages].flatMap(pkg => ["-p", pkg]),
    ...(targets.includes("lib") ? ["--lib"] : []),
    ...[...tests].flatMap(name => ["--test", name]),
    ...(features.length ? ["--features", features.join(",")] : []),
    "--no-run",
    "--message-format=json",
  ]);
  // An unsuccessful rebuild must not leave a manifest for the previous binaries.
  await rm(manifestPath, { force: true });
  const child = Bun.spawn(command, {
    cwd: root,
    stdin: "ignore",
    stdout: "pipe",
    stderr: "inherit",
    timeout: commandTimeout,
  });
  const [status, output] = await Promise.all([child.exited, new Response(child.stdout).text()]);
  const artifacts: Artifact[] = [];
  for (const line of output.trim().split("\n")) {
    if (!line.startsWith("{")) continue;
    const message = JSON.parse(line) as Artifact | {
      reason: "compiler-message";
      message: { rendered: string | null };
    };
    if (message.reason === "compiler-artifact" && message.executable && message.profile.test) {
      artifacts.push(message);
    } else if (message.reason === "compiler-message" && message.message.rendered) {
      process.stderr.write(message.message.rendered);
    }
  }
  if (status !== 0) throw new Error(`${command.join(" ")} exited with ${child.signalCode ?? status}`);
  await mkdir(dirname(manifestPath), { recursive: true });
  const temporary = `${manifestPath}.${process.pid}.tmp`;
  try {
    await Bun.write(temporary, JSON.stringify(artifacts));
    await rename(temporary, manifestPath);
  } finally {
    await rm(temporary, { force: true });
  }
}

/** Run libtest filters without invoking Cargo. */
export function runCompiledGpuTests(selections: Selection[]) {
  let artifacts: Artifact[];
  beforeAll(async () => {
    const manifest = Bun.file(manifestPath);
    if (!(await manifest.exists())) {
      throw new Error("Build the GPU test executables with bun run build:gpu-tests");
    }
    artifacts = await manifest.json() as Artifact[];
  });

  for (const { title, package: pkg, targets, args = [] } of selections) {
    test(title, async () => {
      const manifest = join(root, "crates", pkg, "Cargo.toml");
      for (const target of targets) {
        const artifact = artifacts.find(artifact =>
          artifact.manifest_path === manifest &&
          (target === "lib"
            ? artifact.target.kind.includes("lib")
            : artifact.target.kind.includes("test") && artifact.target.name === target.test),
        );
        if (!artifact?.executable || !(await Bun.file(artifact.executable).exists())) {
          throw new Error(`Missing executable for ${pkg}/${target === "lib" ? target : target.test}. Run bun run build:gpu-tests.`);
        }
        await runCommand([artifact.executable, ...args], commandTimeout, "rust-tests", dirname(manifest));
      }
    }, targets.length * (commandTimeout + 5000));
  }
}
