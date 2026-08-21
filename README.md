# OpenIAW

Outil de diagnostic moderne et multiplateforme (macOS, Windows, Linux) pour les ECU
Magneti-Marelli IAW des Fiat / Lancia / Alfa Romeo des années 90 (pré-OBD2) :
IAW-6F/16F, 8F/18F, 18FD, 04K et immobilizer FIAT CODE.

Réécriture en **Tauri v2** (cœur Rust + interface Svelte) d'[IAW-Scan 2] de Tomasz Orczyk,
via un câble KKL USB (FTDI) et un adaptateur FIAT 3 broches.

> **Projet à sources privées.** Ce dépôt n'est pas public. Les portions portées
> depuis IAW-Scan 2 restent couvertes par la licence BSD 3-clauses de leur auteur —
> voir [THIRD-PARTY-NOTICES.md](THIRD-PARTY-NOTICES.md).

## Documentation

- [docs/STATUS.md](docs/STATUS.md) — **état détaillé : fait / reste à faire**
- [docs/PROTOCOL.md](docs/PROTOCOL.md) — le protocole IAW rétro-ingéniéré
- [docs/ARCHITECTURE.md](docs/ARCHITECTURE.md) — structure du code et décisions
- [docs/PLAN.md](docs/PLAN.md) — le plan de développement d'origine

## État (17/08/2026)

| Jalon | Contenu | État |
|---|---|---|
| M0 | Scaffold workspace, app qui boote, CI 3 OS | ✅ terminé |
| M1 | Cœur protocole (iaw-core) : defs 16F, session, simulateur, série, recording, CLI de probe | ✅ code complet (46 tests) — ⏳ **gate matériel en attente** (essai sur la Panda) |
| M2 | UI : connexion, paramètres live, graphes, i18n, logs debug (niveau à chaud, export ZIP Bureau + notification) | ✅ terminé |
| M3 | Défauts, tests actionneurs, réglages (UI) + garde-fou état moteur | ✅ terminé (validé en simulation) |
| M4 | Replay des captures, dashboard jauges, export CSV, enregistrement UI, préférences | ✅ terminé (validé en simulation) |
| M5 | Packaging 3 OS, docs, traductions legacy | à faire |
| V2 | Autres familles d'ECU (18F, 8F_68, 18FD, 04K, CODE standalone) | à faire |

### Reste à faire notable

- **Gate matériel M1** : sur la Panda, `cargo run -p iaw-core --example probe -- --list`
  puis `probe /dev/cu.usbserial-XXXX --seconds 60 --record capture-panda.jsonl`.
  La capture devient une fixture de non-régression (`tests/fixtures/`).
- M5 : packaging 3 OS (release.yml), docs HARDWARE/PROTOCOL, import des 8 traductions legacy, signature macOS optionnelle.
- Divers : interrupteur "moteur tournant" dans le mode Simulation (retrouver les graphes animés), choix de langue dans l'UI, dashboard configurable.

## Développement

Prérequis : Rust stable, Node.js 20+, dépendances Tauri v2.

```bash
cargo test --workspace   # tests du cœur protocole
npm run tauri dev        # app en mode développement
```

## Crédits

Protocole et définitions ECU portés depuis **IAW-Scan 2** © 2011 Tomasz Orczyk
(licence BSD 3-clauses). Merci à lui pour des années de rétro-ingénierie.

[IAW-Scan 2]: https://sourceforge.net/projects/iaw-scan2/
