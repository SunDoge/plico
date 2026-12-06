import { beforeAll, test } from "bun:test";
import { dirname, join } from "node:path";
import { cargoTestCommand, commandTimeout, root, runCommand } from "./process";

type Target = "lib" | { test: string };
type Selection = {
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

async function compile(selections: Selection[], features: string[]) {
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

/** Build the selected native GPU harnesses together, then run their libtest filters from Bun. */
export function compiledGpuTests(selections: Selection[], features: string[] = []) {
  let artifacts: Artifact[];
  beforeAll(async () => {
    artifacts = await compile(selections, features);
  }, commandTimeout + 5000);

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
        if (!artifact?.executable) {
          throw new Error(`No test executable for ${pkg}/${target === "lib" ? target : target.test}`);
        }
        await runCommand([artifact.executable, ...args], commandTimeout, "rust-tests", dirname(manifest));
      }
    }, targets.length * (commandTimeout + 5000));
  }
}
