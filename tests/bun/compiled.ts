import { beforeAll, test } from "bun:test";
import { dirname, join } from "node:path";
import { cargoTestCommand, commandTimeout, root, runCommand } from "./process";

type Target = "lib" | { test: string };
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
  const tests = new Set(targets.flatMap(target => target === "lib" ? [] : [target.test]));
  const command = cargoTestCommand([
    ...[...packages].flatMap(pkg => ["-p", pkg]),
    ...(targets.includes("lib") ? ["--lib"] : []),
    ...[...tests].flatMap(name => ["--test", name]),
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

/** Build the selected native test harnesses together, then run their libtest filters from Bun. */
export function compiledTests(selections: Selection[], options: BuildOptions = {}) {
  let artifacts: Artifact[];
  beforeAll(async () => {
    artifacts = await compile(selections, options);
  }, commandTimeout + 5000);

  for (const { title, package: pkg, directory = "crates", targets, args = [] } of selections) {
    test(title, async () => {
      const manifest = join(root, directory, pkg, "Cargo.toml");
      for (const target of targets) {
        const artifact = artifacts.find(artifact =>
          artifact.manifest_path === manifest &&
          (target === "lib"
            ? artifact.target.kind.some(kind => kind === "lib" || kind === "rlib")
            : artifact.target.kind.includes("test") && artifact.target.name === target.test),
        );
        if (!artifact?.executable) {
          throw new Error(`No test executable for ${pkg}/${target === "lib" ? target : target.test}`);
        }
        await runCommand([artifact.executable, ...args], commandTimeout, "rust-tests", dirname(manifest));
      }
    }, targets.length * (commandTimeout + 5000));
  }
}
