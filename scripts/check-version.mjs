#!/usr/bin/env node
// Vérifie que la version est la même partout, et qu'elle correspond au tag
// si un tag est passé en argument (`node scripts/check-version.mjs v0.2.0`).
//
// Trois manifestes portent la version et rien ne les synchronise : sans ce
// garde-fou, un tag v0.2.0 peut produire un binaire estampillé 0.1.0.

import { readFileSync } from 'node:fs';
import { dirname, join } from 'node:path';
import { fileURLToPath } from 'node:url';

const root = join(dirname(fileURLToPath(import.meta.url)), '..');
const read = (p) => readFileSync(join(root, p), 'utf8');

const sources = {
  'package.json': JSON.parse(read('package.json')).version,
  'src-tauri/tauri.conf.json': JSON.parse(read('src-tauri/tauri.conf.json')).version,
  // [workspace.package] du Cargo.toml racine : version héritée par les crates.
  'Cargo.toml': read('Cargo.toml')
    .split(/^\[/m)
    .find((section) => section.startsWith('workspace.package'))
    ?.match(/^version\s*=\s*"([^"]+)"/m)?.[1],
};

const problems = [];
for (const [file, version] of Object.entries(sources)) {
  if (!version) problems.push(`${file} : version introuvable`);
}

const versions = [...new Set(Object.values(sources).filter(Boolean))];
if (versions.length > 1) {
  problems.push(
    `versions divergentes : ${Object.entries(sources)
      .map(([f, v]) => `${f}=${v}`)
      .join(', ')}`,
  );
}

const tag = process.argv[2];
if (tag) {
  const expected = tag.replace(/^v/, '');
  if (versions.length === 1 && versions[0] !== expected) {
    problems.push(`le tag ${tag} annonce ${expected}, les manifestes disent ${versions[0]}`);
  }
}

if (problems.length) {
  console.error('Cohérence des versions — échec :');
  for (const p of problems) console.error(`  - ${p}`);
  console.error("\nCorrigez package.json, src-tauri/tauri.conf.json et Cargo.toml, puis retaguez.");
  process.exit(1);
}

console.log(`Version cohérente partout : ${versions[0]}${tag ? ` (tag ${tag})` : ''}`);
