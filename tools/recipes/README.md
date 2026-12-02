# Plico recipe authoring

Private repository tooling: TypeScript imports and helpers generate a versioned
JSON plan for a statically compiled Rust runner. The Bun version selected by the root mise.toml manages dependencies,
executes TypeScript, and type-checks the tests before running them.

The application runner lives in the separate Plicowarden checkout. From that
repository's root:

```sh
python3 scripts/run-recipes.py
python3 scripts/run-recipes.py --no-build --semantic
```

The current command targets Plicowarden's synthetic fixtures. No C# or embedded JS
engine is needed. [Protocol, examples, reports and limits](../../docs/recipes.md).

Run the authoring tests from the Plico repository root.

```sh
mise install bun
bun install --frozen-lockfile
bun run --cwd tools/recipes check
bun run test:recipes
```
