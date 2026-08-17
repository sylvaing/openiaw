# OpenIAW

Outil de diagnostic moderne et multiplateforme (macOS, Windows, Linux) pour les ECU
Magneti-Marelli IAW des Fiat / Lancia / Alfa Romeo des années 90 (pré-OBD2) :
IAW-6F/16F, 8F/18F, 18FD, 04K et immobilizer FIAT CODE.

Réécriture en **Tauri v2** (cœur Rust + interface Svelte) d'[IAW-Scan 2] de Tomasz Orczyk,
via un câble KKL USB (FTDI) et un adaptateur FIAT 3 broches.

> **Projet à sources privées.** Ce dépôt n'est pas public. Les portions portées
> depuis IAW-Scan 2 restent couvertes par la licence BSD 3-clauses de leur auteur —
> voir [THIRD-PARTY-NOTICES.md](THIRD-PARTY-NOTICES.md).

## État

Pré-alpha — voir le plan de développement dans [docs/PLAN.md](docs/PLAN.md).

| Jalon | Contenu | État |
|---|---|---|
| M0 | Scaffold workspace, app qui boote, CI | à faire |
| M1 | Cœur protocole (iaw-core) + simulateur + CLI de probe | à faire |
| M2 | UI : connexion, paramètres live, graphes | à faire |
| M3 | Défauts, tests actionneurs, réglages | à faire |
| M4 | Replay, dashboard jauges, export CSV | à faire |
| M5 | Packaging 3 OS, docs | à faire |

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
