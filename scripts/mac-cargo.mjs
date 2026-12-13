// GPUI 0.3 fixes its window renderer at compile time. Build the exact locked
// crate with a window renderer adapter. Cargo's path override uses the same
// dependencies and features. Never change the registry or the user's config.
import { execFileSync } from "node:child_process";
import { cpSync, readFileSync, writeFileSync, mkdirSync } from "node:fs";
import { dirname, join, resolve } from "node:path";

const args = process.argv.slice(2);
const cargo = (args, opts) => execFileSync("cargo", args, opts);
if (process.platform !== "darwin" && args[0] !== "tree") {
  throw Error("Use cargo directly on this platform");
}
const target = args[args.indexOf("--target") + 1];
const triple = target?.endsWith("apple-darwin") ? target :
  (process.arch === "arm64" ? "aarch64" : "x86_64") + "-apple-darwin";
const data = JSON.parse(cargo(["metadata", "--format-version", "1", "--locked",
  "--filter-platform", triple], { encoding: "utf8", maxBuffer: 32 * 1024 * 1024 }));
const pkg = data.packages.find(p => p.name === "gpui_platform_macos");
if (pkg?.version !== "0.3.0" || !pkg.source?.startsWith("registry+")) {
  throw Error("Check the window renderer adapter against the new GPUI version");
}
const folder = resolve(data.target_directory, "engram-mac", pkg.version);
mkdirSync(folder, {recursive: true});
const original = dirname(pkg.manifest_path);
const update = (file, contents) => {
  const destination = join(folder, file);
  try { if (readFileSync(destination, "utf8") === contents) return; }
  catch (err) { if (err.code !== "ENOENT") throw err; }
  writeFileSync(destination, contents);
};
const edit = (file, replacements) => {
  let text = readFileSync(join(original, file), "utf8");
  for (const [from, to] of replacements) {
    if (text.split(from).length !== 2) throw Error("GPUI adapter mismatch in " + file);
    text = text.replace(from, to);
  }
  update(file, text);
};
cpSync(join(original, "src"), join(folder, "src"), { recursive: true, force: false });
if (!readFileSync(join(original, "Cargo.toml"), "utf8").includes("gpui_platform_macos")) throw Error("Invalid GPUI package");
update("Cargo.toml", readFileSync(join(original, "Cargo.toml"), "utf8"));
edit("src/gpui_platform_macos.rs", [["use gpui_platform_apple::metal_renderer as renderer;", "mod renderer;"]]);
edit("src/window.rs", [
  ["state.renderer.layer()", "state.renderer.metal().and_then(|m| m.layer())"],
  ["fn gpu_specs(&self) -> Option<gpui::GpuSpecs> {\n        None", "fn gpu_specs(&self) -> Option<gpui::GpuSpecs> {\n        self.0.lock().renderer.gpu_specs()"],
]);
update("src/renderer.rs", readFileSync("apps/native/macos/renderer.rs", "utf8"));
cargo(["--config", "paths=" + JSON.stringify([folder]), ...args], {stdio:"inherit"});
