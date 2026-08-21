# État d'avancement — 17/08/2026

Résumé : **M0 → M4 terminés** (validés en mode Simulation), ~88 tests verts,
CI verte sur macOS/Linux/Windows. Il reste M5 (packaging/docs/traductions),
le **gate matériel** sur la Panda, et la V2 (autres familles d'ECU).

## Fait

### M0 — Scaffold (17/08)
Workspace cargo (iaw-core + src-tauri + SvelteKit), CI 3 OS bloquante
(fmt, clippy -D warnings, tests Rust + vitest + build), dépôt GitHub privé
`sylvaing/openiaw`, THIRD-PARTY-NOTICES (BSD Orczyk), sources privées
(décision du 14/08 : pas open source, licence UNLICENSED).

### M1 — Cœur protocole (17/08)
- Famille **IAW-6F/16F portée intégralement** (31 paramètres, 8 tests,
  6 réglages, 24+8 défauts, 18 véhicules) avec références ligne-à-ligne au C#.
- Transport série réel (7680 bauds OK par conception sur FTDI/macOS),
  simulateur, protocole complet (réveil, query/écho, ISO/CODRIC, ADM),
  session (machine à états + scheduler + CommLost), détection, enregistrement
  JSONL, CLI de probe (`cargo run -p iaw-core --example probe`).
- ⏳ **Gate matériel en attente** (voir Reste à faire).

### M2 — UI de base + logs (17/08)
Bridge Tauri (commandes + relais d'événements), écrans Connexion (ports
FTDI détectés, mode Simulation) / Paramètres / Graphes (uPlot 4 canaux),
i18n FR/EN complète (parité des clés testée), logs debug : fichier rotatif,
pont tracing→log, niveau réglable à chaud, ouverture du dossier, **export
ZIP sur le Bureau + notification** avec rapport de diagnostic.

### M3 — Défauts / Tests / Réglages (17/08)
Écrans Défauts (badges actif/mémorisé, causes traduites, effacement avec
confirmation deux temps), Tests actionneurs (état en cours, résultats),
Réglages (toggles + consignes un octet avec relecture). **Garde-fou
WrongConditions** : test refusé si l'état moteur contredit ses prérequis
(fidèle à la v1). Sim temps réel = scénario banc (moteur arrêté, défauts de
démo effaçables, `set_engine()`).

### M4 — Replay / Dashboard / Export (17/08)
Moteur de replay (frames par cycle, play/pause/seek/vitesse ×0.5-×10,
mêmes événements que le live → tous les écrans marchent en replay), barre
de transport **globale au-dessus des onglets**, bouton d'enregistrement,
dashboard 6 jauges SVG + barre papillon + voyants, préférences persistées
(port, sélection, niveau de log).

### Post-M4 — corrections d'usage (17/08)
- Sim : rythme temps réel (le polling tournait à des centaines de Hz).
- Replay : marche arrière fidèle (remplacement des valeurs), timeline
  normalisée à 0:00, sélection **union** (Paramètres + Graphes + Dashboard —
  plus d'écrasement mutuel), dashboard alimenté par la capture.
- **Export CSV enrichi** (format analyse externe/IA, inspiré MovanoDiag) :
  entête commenté (app, date/durée, ECU, véhicule, CODRIC), colonnes
  horodatage/secondes/événement + libellés traduits avec unités, transitions
  de défauts dérivées du brut, formules de décodage en pied de fichier.
  Entête JSONL : champ `date` ajouté (rétro-compatible).

## Reste à faire

### 1. Gate matériel M1 (Sylvain + la Panda + câble KKL)
```
cargo run -p iaw-core --example probe -- --list
cargo run -p iaw-core --example probe -- /dev/cu.usbserial-XXXX --seconds 60 --record capture-panda.jsonl
```
Critères : ISO vu à 1200 bauds, init OK, ISO/CODRIC lus, valeurs plausibles.
La capture devient la première fixture réelle (`tests/fixtures/` à créer).
L'app graphique fonctionne aussi directement sur le port série.
`RUST_LOG=trace` pour le dump octet par octet en cas de problème.

### 2. M5 — Packaging & docs
- `release.yml` (tauri-action sur tag `v*`, artefacts .dmg/.msi/.AppImage/.deb,
  **bloqué si tests rouges**), versioning.
- macOS non signé au départ (documenter clic-droit-Ouvrir) ; secrets Apple
  prêts à brancher. Linux : règle udev FTDI + doc dialout.
- `docs/HARDWARE.md` (câble, adaptateur 3 broches, brochage prise Fiat).
- Import des 8 traductions legacy (.resx → messages/*.json).
- Golden replay tests en CI sur les captures réelles.

### 3. V2 — Autres familles d'ECU (portage mécanique)
iaw18f (+ décodage Style18F à 3 états actif/vérifié/mémorisé), iaw8f_68,
iaw18fd, iaw04k (sans réveil 1200 bauds, ISO 0x30-0x35, table NTC, régime
30e6 — chemins déjà prévus dans le modèle), code (immobilizer standalone).
Fixtures + profils sim par famille. Validation opportuniste (pas de
véhicule de test).

### 4. Backlog divers
- Interrupteur « moteur tournant » dans le mode Simulation (retrouver les
  graphes animés + tester le garde-fou depuis l'UI).
- Choix de langue dans l'UI (aujourd'hui : langue du système).
- Dashboard configurable (choix des jauges, plages par véhicule).
- Reconnexion automatique après CommLost (proposer, pas imposer).
- Rapport de couverture en CI (cargo-llvm-cov + vitest).
- Tests E2E `tauri-driver` si coût raisonnable, sinon checklist release.
- Compat mode (délai 20 ms) exposé dans l'UI si du matériel réel le demande.

## Références

- Plan détaillé : [PLAN.md](PLAN.md) — Protocole : [PROTOCOL.md](PROTOCOL.md)
  — Architecture : [ARCHITECTURE.md](ARCHITECTURE.md)
- Sources d'origine analysées : `~/IA/perso/fiat/ecuscan/` (IES_2 v0.85 = la
  référence ; v1 pour la détection d'interface non-KKL et le garde-fou moteur).
