# État d'avancement — 20/09/2026

Résumé : **M0 → M4 terminés**, **gate matériel M1 validé sur véhicule réel**
(Punto 55 1.1 SPI, 06/09) avec sa première fixture versionnée, **pipeline de
release en place** (M5 1/3). 92 tests verts (64 Rust + 28 vitest), CI verte
sur macOS/Linux/Windows. Il reste la doc matériel et les traductions pour
clore M5, puis la V2 (autres familles d'ECU).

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
- ✅ **Gate matériel validé le 06/09 sur la Punto** (voir plus bas).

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

### Gate matériel M1 — validé sur route (06/09)
Probe branché sur la **Fiat Punto 55 1.1 SPI** de Sylvain (câble KKL FTDI,
`/dev/cu.usbserial-A50285BI`) : broadcast ISO reçu à 1200 bauds, réveil OK,
ISO `55D085029440` + CODRIC `6160206301` lus, modèle détecté
`Punto 55 1.1 SPI 5M/6M ECE F2`, FIAT CODE présent, valeurs plausibles
contact mis moteur arrêté (eau 27 °C, batterie 12 V, papillon 7°), défaut
mémorisé `ErrLinkDown [S]`. Véhicules : la voiture d'essai IAW est la
**Punto** (la Panda du foyer est une 2013, hors périmètre pré-OBD2).

Bug trouvé et corrigé à cette occasion : `--record` du probe ne produisait
jamais de fichier — `wait_iso` consommait et jetait les commandes reçues
pendant l'attente de l'ISO (dont `StartRecording` envoyé au lancement).
Les commandes pré-connexion sont maintenant différées puis rejouées une
fois connecté ; test de non-régression
`recording_requested_before_connection_is_honored`.

### Première fixture réelle (06/09 après-midi)
Trois captures probe refaites sur la Punto avec le `--record` corrigé. La
dernière est versionnée :
`crates/iaw-core/tests/fixtures/punto55-20260906-contact.jsonl` + tests
golden (`golden_punto.rs`) : identité de l'entête, valeurs décodées exactes
(V_BATT 12.625 V, eau 54 °C moteur chaud arrêté, PERIODE 0), une ligne CSV
par cycle. La fixture garde sa fin tronquée (probe interrompu) : `read_log`
tolère désormais la dernière ligne coupée d'un enregistrement interrompu
(2e bug terrain corrigé — le replay refusait ces fichiers).

Leçon d'usage : l'ISO complet (→ modèle de voiture) n'est vu que si le
contact est mis PENDANT `waiting_iso` — l'ECU ne l'émet qu'une fois à la
mise du contact. Contact déjà mis = sentinelle `55D085??????`, famille
détectée via CODRIC mais modèle inconnu.

### M5 (1/3) — Pipeline de release (20/09)
`release.yml` : un tag `vX.Y.Z` déclenche une vérification sur les trois OS
(fmt, clippy, tests Rust, checks et tests frontend) **dont dépend** la
construction — pas de paquet si les tests sont rouges. Paquets produits :
`.dmg` universel macOS (Intel + Apple Silicon), `.msi`/`.exe`, `.AppImage`
et `.deb` ; release créée **en brouillon**, publication à la main.
`workflow_dispatch` permet une répétition générale sans rien publier.
Versioning outillé : `scripts/bump-version.mjs` écrit la version dans les
trois manifestes, `scripts/check-version.mjs` (aussi `npm run
version:check`) refuse un tag qui ne leur correspond pas — sans quoi un
binaire sortirait mal estampillé. Secrets de signature Apple déjà câblés
dans le workflow, inertes tant qu'ils sont vides. Mode d'emploi :
[RELEASE.md](RELEASE.md).

## Reste à faire

### 1. Capture de référence « complète » (Sylvain + la Punto)
Refaire une capture avec la procédure contact (couper le contact ~10 s,
lancer le probe, remettre le contact sur `waiting_iso`) pour avoir l'ISO
complet, idéalement avec démarrage moteur pendant la fenêtre : fixture
riche (régime, injection, papillon) pour compléter la fixture contact-mis.
`RUST_LOG=trace` pour le dump octet par octet en cas de problème.

### 2. M5 (2/3 et 3/3) — Docs & traductions
- `docs/HARDWARE.md` (câble KKL, adaptateur 3 broches, brochage prise Fiat,
  procédure contact pour obtenir l'ISO complet) + règle udev FTDI Linux,
  référencée depuis [RELEASE.md](RELEASE.md).
- Import des 8 traductions legacy (.resx → messages/*.json).
- Première release réelle : `v0.1.0` à taguer quand la doc suivra.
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
  — Architecture : [ARCHITECTURE.md](ARCHITECTURE.md) — Publier une version :
  [RELEASE.md](RELEASE.md)
- Sources d'origine analysées : `~/IA/perso/fiat/ecuscan/` (IES_2 v0.85 = la
  référence ; v1 pour la détection d'interface non-KKL et le garde-fou moteur).
