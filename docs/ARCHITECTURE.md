# Architecture d'OpenIAW

## Vue d'ensemble

```
openiaw/
├── crates/iaw-core/       # cœur protocole PUR (zéro dépendance UI/Tauri)
├── src-tauri/             # app Tauri v2 : commandes IPC, bridge, logs
├── src/                   # frontend SvelteKit (Svelte 5) + TypeScript
└── docs/                  # PLAN.md, PROTOCOL.md, ce fichier, STATUS.md
```

Trois couches strictement séparées : `iaw-core` sait parler aux ECU et ne
connaît ni Tauri ni l'UI ; `src-tauri` traduit l'IPC en commandes iaw-core
et relaie les événements ; le frontend n'a aucune logique protocole.

## iaw-core (Rust)

| Module | Rôle |
|---|---|
| `transport.rs` | Trait `Transport` (set_baud, write, read_byte bloquant, discard, has_echo, sleep) — 3 impls |
| `serial.rs` | Série réelle (crate serialport, 7680 bauds via IOSSIOSPEED, filtre `cu.*` macOS, détection FTDI VID 0403) |
| `sim.rs` | Faux ECU 16F : broadcast ISO, écho, ADM, animation déterministe, fautes injectables. `new()` = instantané (tests), `new_realtime()` = rythme réel d'un câble + scénario banc (moteur arrêté, défauts de démo) |
| `protocol.rs` | Primitives : réveil, query avec écho, ISO/CODRIC, entrée/sortie ADM |
| `detect.rs` | Cascade d'identification ISO → CODRIC (sentinelle 16F incluse) |
| `model.rs` | Structures déclaratives : ParamDef/TestDef/AdjustDef/ErrorDef/EcuDef (sérialisables → catalogue JSON pour l'UI) |
| `decode.rs` | Enum `Formula` fermé (linéaires u8/i8/u16/i16 BE, RpmPeriod, Bit) + `describe()` (doc auto) + variantes de décodage d'erreurs Style16F/StyleCode |
| `defs/` | 1 module par famille — V1 : `iaw16f.rs` seul, port ligne-à-ligne du C# avec références |
| `session.rs` | Thread dédié : machine à états WaitingIso→Initializing→PassiveDiag⇄ADM, scheduler (union dédupliquée des requêtes, erreurs 1/5 cycles, CommLost à 2 échecs), commandes mpsc `SessionCmd` → événements `SessionEvent` |
| `recording.rs` | Log brut JSONL niveau requête (rejouable, entête avec date) + **export CSV enrichi** (entête commenté, horodatage/secondes/événements-défauts, libellés fournis par l'UI, formules en pied) |
| `replay.rs` | Moteur de replay : frames reconstruits par cycle, timeline normalisée à 0, play/pause/seek/vitesse, émet les **mêmes SessionEvent** que le live |
| `examples/probe.rs` | CLI du gate matériel : `--list`, `--sim`, port réel, `--record` |

### Décisions structurantes

- **Defs = données statiques Rust** (pas de fichiers + parseur) : le jeu de
  formules est fermé et minuscule, le compilateur vérifie tout, serde exporte
  le catalogue vers l'UI.
- **Thread bloquant, pas d'async** : protocole half-duplex maître-esclave à
  délais courts ; les temporisations passent par `Transport::sleep` (le sim
  les court-circuite pour des tests instantanés).
- **Enregistrement au niveau requête brute** : le replay et l'export CSV
  re-décodent — une correction de formule profite rétroactivement aux
  captures, qui servent de fixtures de non-régression.
- **Le replay émet des SessionEvent** : aucun écran n'a de mode spécial ;
  seule différence côté store : en replay les valeurs sont **remplacées**
  (instantané) au lieu de fusionnées (marche arrière fidèle).

## src-tauri

- `commands.rs` : 17 commandes fines (ports, catalogue, connect sim/série,
  sélection, tests, effacement, réglages, recording, load_replay/replay_ctl,
  export_csv avec libellés) ; threads relais session/replay → event
  `session-event` vers la webview.
- `logs.rs` : niveau de log à chaud (`log::set_max_level`), ouverture du
  dossier de logs, **export ZIP sur le Bureau** (logs + rapport de
  diagnostic) avec notification système.
- `lib.rs` : plugins opener/notification/dialog/log (fichier rotatif 5 Mo
  KeepAll dans le dossier de logs de l'app + stdout). Le pont
  **tracing→log** (feature `log` de tracing, activée au workspace) fait
  atterrir tous les événements iaw-core dans les fichiers.

## Frontend (src/)

- `lib/api.ts` : invoke/listen typés (miroir des commandes et SessionEvent).
- `lib/session.ts` : store à **réducteur pur** (`reduceSession`) hydraté par
  les événements — testable sans Tauri.
- `lib/selection.ts` : **union centralisée** des besoins en paramètres
  (cases Paramètres + canaux Graphes + jauges Dashboard) poussée à la
  session — aucun écran n'écrase la sélection des autres.
- `lib/i18n.ts` : dictionnaires plats EN/FR (`messages/*.json`), clés = ids
  d'iaw-core ; un test garantit la parité des clés.
- `lib/format.ts`, `gauge.ts`, `ring.ts`, `prefs.ts` : formatage, maths des
  jauges SVG, ring buffer des graphes, préférences localStorage — tous testés.
- Écrans (`routes/`) : Connexion (+ panneau Logs + bouton enregistrement),
  Paramètres, Graphes (uPlot 4 canaux), Défauts, Tests, Réglages, Dashboard
  (jauges SVG maison), Replay. `ReplayBar` global au-dessus des onglets.

## Politique qualité (non négociable)

- Couverture maximale des deux côtés ; **tout bugfix = test de
  non-régression dans le même commit** ; CI bloquante (fmt, clippy
  `-D warnings`, tests Rust + vitest + build, 3 OS) ; aucune release si un
  test échoue.
- Logs : diagnostic terrain possible **uniquement** depuis l'export ZIP.
- Mentions BSD de Tomasz Orczyk conservées partout (THIRD-PARTY-NOTICES.md).
