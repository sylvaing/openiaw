#!/usr/bin/env node
// Importe les traductions d'IAW-Scan 2 (.resx) vers src/lib/messages/*.json.
//
//   node scripts/import-legacy-translations.mjs ~/IA/perso/fiat/ecuscan/IES_2_0_85/IES_2/Res
//
// Les catalogues legacy ne couvrent que le vocabulaire métier (paramètres,
// défauts, tests, réglages), dont les clés sont les mêmes ids qu'iaw-core.
// L'habillage de l'interface d'OpenIAW (nav.*, connect.*, replay.*…) n'a pas
// d'équivalent : ces clés restent absentes et `translate` retombe sur
// l'anglais. On n'importe donc que les clés déjà connues d'en.json — une clé
// legacy inconnue viendrait d'une famille d'ECU pas encore portée (V2) et
// n'aurait rien à traduire aujourd'hui.

import { readFileSync, writeFileSync } from 'node:fs';
import { dirname, join } from 'node:path';
import { fileURLToPath } from 'node:url';

const root = join(dirname(fileURLToPath(import.meta.url)), '..');
const resDir = process.argv[2];

if (!resDir) {
  console.error('usage : node scripts/import-legacy-translations.mjs <dossier Res d\'IES_2>');
  process.exit(2);
}

// Codes de langue : fichier legacy → locale OpenIAW.
const LOCALES = {
  'lang.de.resx': 'de',
  'lang.it.resx': 'it',
  'lang.nl.resx': 'nl',
  'lang.pl.resx': 'pl',
  'lang.pt.resx': 'pt',
  'lang.hr.resx': 'hr',
  'lang.sr.resx': 'sr',
};

/** Extrait les paires clé/valeur d'un .resx (entrées texte uniquement). */
function parseResx(path) {
  const xml = readFileSync(path, 'utf8');
  const entries = {};
  const re = /<data name="([^"]+)"[^>]*xml:space="preserve"[^>]*>\s*<value>([\s\S]*?)<\/value>/g;
  let m;
  while ((m = re.exec(xml))) {
    const value = m[2]
      .replace(/&lt;/g, '<')
      .replace(/&gt;/g, '>')
      .replace(/&quot;/g, '"')
      .replace(/&apos;/g, "'")
      .replace(/&amp;/g, '&')
      .trim();
    if (value) entries[m[1]] = value;
  }
  return entries;
}

const en = JSON.parse(readFileSync(join(root, 'src/lib/messages/en.json'), 'utf8'));
const knownKeys = Object.keys(en);

for (const [file, locale] of Object.entries(LOCALES)) {
  const legacy = parseResx(join(resDir, file));
  // Ordre d'en.json : les fichiers restent comparables entre eux.
  const imported = {};
  for (const key of knownKeys) {
    if (legacy[key]) imported[key] = legacy[key];
  }
  const path = join(root, `src/lib/messages/${locale}.json`);
  writeFileSync(path, JSON.stringify(imported, null, 2) + '\n');
  const pct = Math.round((Object.keys(imported).length / knownKeys.length) * 100);
  console.log(
    `${locale} : ${Object.keys(imported).length}/${knownKeys.length} clés (${pct} %) ` +
      `— ${Object.keys(legacy).length} disponibles dans ${file}`,
  );
}

console.log('\nPenser à déclarer les nouvelles locales dans src/lib/i18n.ts.');
