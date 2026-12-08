import { beforeAll, test } from "bun:test";
import { mkdir, rename, rm } from "node:fs/promises";
import { dirname, join } from "node:path";
import { cargoTestCommand, commandTimeout, root, runCommand } from "./process";

type Target = "lib" | { test: string } | { example: string };
export type Selection = {
  title: string;
  package: string;
  directory?: "apps";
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

type BuildOptions = {
  features?: string[];
  noDefaultFeatures?: boolean;
};

async function compile(selections: Selection[], { features = [], noDefaultFeatures }: BuildOptions) {
  const packages = new Set(selections.map(selection => selection.package));
  const targets = selections.flatMap(selection => selection.targets);
  const tests = new Set(targets.flatMap(target => target !== "lib" && "test" in target ? [target.test] : []));
  const examples = new Set(targets.flatMap(target => target !== "lib" && "example" in target ? [target.example] : []));
  const command = cargoTestCommand([
    ...[...packages].flatMap(pkg => ["-p", pkg]),
    ...(targets.includes("lib") ? ["--lib"] : []),
    ...[...tests].flatMap(name => ["--test", name]),
    ...[...examples].flatMap(name => ["--example", name]),
    ...(noDefaultFeatures ? ["--no-default-features"] : []),
    ...(features.length ? ["--features", features.join(",")] : []),
    "--no-run",
    "--message-format=json",
  ]);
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
  return artifacts;
}

export function compiledTests(selections: Selection[], options: BuildOptions = {}) {
  registerTests(selections, () => compile(selections, options));
}

const manifestPath = join(root, "reports", "bun", `gpu-${process.platform}-${process.arch}.json`);

export async function buildGpuTests(selections: Selection[], options: BuildOptions) {
  await rm(manifestPath, { force: true });
  const artifacts = await compile(selections, options);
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
  registerTests(selections, async () => {
    const manifest = Bun.file(manifestPath);
    if (!(await manifest.exists())) {
      throw new Error("Build the GPU test executables with bun run build:gpu-tests");
    }
    return await manifest.json() as Artifact[];
  }, " Run bun run build:gpu-tests.");
}

function registerTests(selections: Selection[], prepare: () => Promise<Artifact[]>, missingHint = "") {
  let artifacts: Artifact[];
  beforeAll(async () => {
    artifacts = await prepare();
  }, commandTimeout + 5000);

  for (const { title, package: pkg, directory = "crates", targets, args = [] } of selections) {
    test(title, async () => {
      const manifest = join(root, directory, pkg, "Cargo.toml");
      for (const target of targets) {
        const kind = target === "lib" ? "lib" : "test" in target ? "test" : "example";
        const name = target === "lib" ? "lib" : "test" in target ? target.test : target.example;
        const artifact = artifacts.find(artifact =>
          artifact.manifest_path === manifest &&
          (target === "lib"
            ? artifact.target.kind.some(kind => kind === "lib" || kind === "rlib")
            : artifact.target.kind.includes(kind) && artifact.target.name === name),
        );
        if (!artifact?.executable || !(await Bun.file(artifact.executable).exists())) {
          throw new Error(`No test executable for ${pkg}/${name}.${missingHint}`);
        }
        await runCommand([artifact.executable, ...args], commandTimeout, "rust-tests", dirname(manifest));
      }
    }, targets.length * (commandTimeout + 5000));
  }
}
