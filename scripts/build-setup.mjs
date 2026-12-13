// Builds the branded installer (setup/) around the NSIS installer of the main app.
//   1. npm run tauri build        -> src-tauri/target/release/bundle/nsis/Helios_<v>_x64-setup.exe
//   2. npm run build:setup        -> src-tauri/target/release/bundle/setup/Helios-Instalador-<v>.exe
import { execSync } from "node:child_process";
import fs from "node:fs";
import path from "node:path";
import { fileURLToPath } from "node:url";

const root = path.resolve(path.dirname(fileURLToPath(import.meta.url)), "..");
const version = JSON.parse(fs.readFileSync(path.join(root, "package.json"), "utf8")).version;
const release = path.join(root, "src-tauri", "target", "release");
const payload = path.join(release, "bundle", "nsis", `Helios_${version}_x64-setup.exe`);
const appExe = path.join(release, "helios.exe");

if (!fs.existsSync(payload)) {
  console.error(`No existe ${payload}\nEjecuta primero: npm run tauri build`);
  process.exit(1);
}
const run = (cmd, opts = {}) => execSync(cmd, { stdio: "inherit", cwd: root, ...opts });

run("npx vite build --config vite.setup.config.ts");
run("npx tauri build --no-bundle", {
  cwd: path.join(root, "setup"),
  env: {
    ...process.env,
    HELIOS_PAYLOAD: payload,
    HELIOS_APP_BYTES: String(fs.existsSync(appExe) ? fs.statSync(appExe).size : 12_000_000),
  },
});

const built = path.join(root, "setup", "src-tauri", "target", "release", "helios-setup.exe");
const outDir = path.join(release, "bundle", "setup");
fs.mkdirSync(outDir, { recursive: true });
const out = path.join(outDir, `Helios-Instalador-${version}.exe`);
fs.copyFileSync(built, out);
console.log(`\nInstalador listo: ${out}`);