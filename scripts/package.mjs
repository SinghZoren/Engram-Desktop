// Package a release build using the operating system's archive tool.
import { execFileSync } from "node:child_process";
import { copyFileSync, mkdirSync, mkdtempSync, rmSync, writeFileSync } from "node:fs";
import { join, resolve } from "node:path";
import { tmpdir } from "node:os";

const windows = process.platform === "win32";
const mac = process.platform === "darwin";
const intel = process.argv.includes("--intel");
if (intel && !mac) throw Error("--intel is only for the macOS cross-build");
const os = { win32: "Windows", darwin: "macOS", linux: "Linux" }[process.platform];
if (!os) throw Error("Unsupported platform");
const arch = intel ? "x64" : process.arch;
const from = intel ? "target/x86_64-apple-darwin/release" : "target/release";
const version = JSON.parse(execFileSync("cargo", ["metadata", "--format-version", "1", "--locked", "--no-deps"], { encoding: "utf8" }))
  .packages.find((p) => p.name === "engram-desktop").version;
const tar = windows ? join(process.env.SystemRoot, "System32", "tar.exe") : "tar";
const archive = resolve("dist", "Engram-" + os + "-" + arch + (windows ? ".zip" : ".tar.gz"));
mkdirSync("dist", { recursive: true });
const staging = mkdtempSync(join(tmpdir(), "engram-package-"));
try {
  const root = join(staging, "Engram");
  const bundle = join(root, "Engram.app", "Contents");
  const binaries = mac ? join(bundle, "MacOS") : root;
  mkdirSync(binaries, { recursive: true });
  for (const file of ["engram-desktop", "engram", "engram-daemon", "engram-gateway", "engram-mcp"]) {
    const name = file + (windows ? ".exe" : "");
    const destination = join(binaries, name);
    copyFileSync(join(from, name), destination);
    // Intel cross-builds can contain unsigned helpers. Sign nested code first.
    if (mac && file !== "engram-desktop") {
      execFileSync("/usr/bin/codesign", ["--force", "--sign", "-", "--identifier", "org.engram.desktop." + file, destination]);
    }
  }
  for (const file of ["LICENSE", "apps/native/GPUI-LICENSE", "apps/native/LUCIDE-LICENSE", "docs/Lobe-Icons-LICENSE.txt", "docs/release-notes.md"]) {
    copyFileSync(file, join(root, file.split("/").pop()));
  }
  const source = "apps/native/icons/icon.png";
  if (process.platform === "linux") copyFileSync(source, join(root, "engram.png"));
  if (mac) {
    // Generate every size directly from the full-resolution transparent mark.
    const resources = join(bundle, "Resources");
    const iconset = join(staging, "Engram.iconset");
    mkdirSync(resources);
    mkdirSync(iconset);
    for (const size of [16, 32, 128, 256, 512]) {
      for (const scale of [1, 2]) {
        const pixels = size * scale;
        const file = join(iconset, `icon_${size}x${size}${scale === 2 ? "@2x" : ""}.png`);
        if (pixels === 1024) copyFileSync(source, file);
        else execFileSync("/usr/bin/sips", ["-z", String(pixels), String(pixels), source, "--out", file]);
      }
    }
    execFileSync("/usr/bin/iconutil", ["-c", "icns", iconset, "-o", join(resources, "Engram.icns")]);
    writeFileSync(join(bundle, "Info.plist"), `<?xml version="1.0" encoding="UTF-8"?>
<plist version="1.0"><dict>
<key>CFBundleExecutable</key><string>engram-desktop</string>
<key>CFBundleIdentifier</key><string>org.engram.desktop</string>
<key>CFBundleName</key><string>Engram</string>
<key>CFBundleDisplayName</key><string>Engram</string>
<key>CFBundleIconFile</key><string>Engram.icns</string>
<key>CFBundleShortVersionString</key><string>${version.split("-")[0]}</string>
<key>CFBundlePackageType</key><string>APPL</string>
<key>CFBundleVersion</key><string>${version.split("-")[0]}</string>
<key>NSHighResolutionCapable</key><true/>
</dict></plist>`);
    const app = join(root, "Engram.app");
    execFileSync("/usr/bin/codesign", ["--force", "--sign", "-", app]);
    execFileSync("/usr/bin/codesign", ["--verify", "--deep", "--strict", app]);
  }
  execFileSync(tar, [windows ? "-acf" : "-czf", archive, "-C", staging, "Engram"]);
  console.log(archive);
} finally {
  rmSync(staging, { recursive: true, force: true });
}
