#!/usr/bin/env bun
/** Check the exact standalone GPUI family or one coherent NyaTerm fork revision. */
import { readFileSync } from "node:fs";
import { join, resolve } from "node:path";

const manifestPath = process.argv[2] ?? join(resolve(import.meta.dir, ".."), "Cargo.toml");
const manifest = Bun.TOML.parse(readFileSync(manifestPath, "utf8")) as {
  workspace?: { dependencies?: Record<string, string | { package?: string; version?: string; git?: string; rev?: string }> };
};
const deps = Object.entries(manifest.workspace?.dependencies ?? {}).map(([alias, spec]) =>
  typeof spec === "string" ? { pkg: alias, version: spec, git: undefined, rev: undefined }
    : { pkg: spec.package ?? alias, version: spec.version, git: spec.git, rev: spec.rev },
);
const required = ["gpui", "gpui_platform", "gpui_platform_apple", "gpui_platform_web", "gpui-macros", "gpui_sum_tree"];
const errors: string[] = [];
const family = deps.filter(dep => required.includes(dep.pkg));
for (const pkg of required) {
  if (!family.some(dep => dep.pkg === pkg)) errors.push(`missing GPUI family member ${pkg}`);
}
const fork = family.some(dep => dep.git !== undefined);
if (fork) {
  const revisions = new Set(family.map(dep => dep.rev));
  for (const dep of family) {
    if (dep.git !== "https://github.com/nyakang/gpui" || !/^[0-9a-f]{40}$/.test(dep.rev ?? "")) {
      errors.push(`${dep.pkg} must pin a full revision of nyakang/gpui`);
    }
  }
  if (revisions.size !== 1) errors.push("GPUI fork revisions disagree");
} else {
  for (const dep of family) {
    if (!/^=\d+\.\d+\.\d+$/.test(dep.version ?? "")) errors.push(`${dep.pkg} must use an exact version`);
  }
  if (new Set(family.map(dep => dep.version)).size !== 1) errors.push("official GPUI versions disagree");
}
for (const dep of deps) {
  if (dep.pkg.startsWith("gpui-pre")) errors.push(`obsolete snapshot dependency: ${dep.pkg}`);
}
if (errors.length) {
  for (const error of errors) console.error(`::error file=Cargo.toml::${error}`);
  process.exit(1);
}
console.log("GPUI dependencies form one coherent standalone family");
