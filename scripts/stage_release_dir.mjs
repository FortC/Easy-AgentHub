// 汇总目录版产物至 dist-release/EasyAgentHub/，用于 DownloadCenter 灰度增量更新发布。
import { copyFileSync, existsSync, mkdirSync, rmSync } from "node:fs";
import { resolve } from "node:path";

const root = resolve(import.meta.dirname, "..");
const targetRelease = resolve(root, "src-tauri", "target", "release");
const outDir = resolve(root, "dist-release", "EasyAgentHub");

rmSync(outDir, { recursive: true, force: true });
mkdirSync(outDir, { recursive: true });

const files = ["EasyAgentHub.exe", "easy-agenthub-cli.exe"];
for (const name of files) {
  const src = resolve(targetRelease, name);
  if (!existsSync(src)) {
    throw new Error(`Missing release binary: ${src}`);
  }
  copyFileSync(src, resolve(outDir, name));
  console.log("staged:", name);
}
console.log("directory release staged at:", outDir);
