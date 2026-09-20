#!/usr/bin/env node
// Écrit la même version dans les trois manifestes :
//   node scripts/bump-version.mjs 0.2.0
// Puis : git commit, git tag v0.2.0, git push --follow-tags.

import { readFileSync, writeFileSync } from 'node:fs';
import { dirname, join } from 'node:path';
import { fileURLToPath } from 'node:url';

const root = join(dirname(fileURLToPath(import.meta.url)), '..');
const version = (process.argv[2] ?? '').replace(/^v/, '');

if (!/^\d+\.\d+\.\d+$/.test(version)) {
  console.error('usage : node scripts/bump-version.mjs X.Y.Z');
  process.exit(2);
}

const edit = (file, transform) => {
  const path = join(root, file);
  const before = readFileSync(path, 'utf8');
  const after = transform(before);
  if (before === after) {
    console.error(`${file} : version inchangée (motif introuvable ?)`);
    process.exit(1);
  }
  writeFileSync(path, after);
  console.log(`${file} → ${version}`);
};

// Remplacement ciblé sur la première clé "version" de chaque fichier, pour
// ne pas toucher aux versions des dépendances.
edit('package.json', (s) => s.replace(/"version":\s*"[^"]+"/, `"version": "${version}"`));
edit('src-tauri/tauri.conf.json', (s) =>
  s.replace(/"version":\s*"[^"]+"/, `"version": "${version}"`),
);
edit('Cargo.toml', (s) =>
  s.replace(
    /(\[workspace\.package\][\s\S]*?version\s*=\s*)"[^"]+"/,
    `$1"${version}"`,
  ),
);

// `cargo check` régénère Cargo.lock, qui porte aussi la version des crates
// du workspace : sans lui, le lock reste en retard sur les manifestes.
console.log(
  [
    '',
    'Puis, pour publier :',
    '  cargo check --workspace   # met Cargo.lock à jour',
    `  git commit -am "Version ${version}"`,
    `  git tag v${version}`,
    '  git push --follow-tags',
  ].join('\n'),
);
