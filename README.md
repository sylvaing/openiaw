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
- [docs/HARDWARE.md](docs/HARDWARE.md) — câble, branchement, procédure du contact
- [docs/PROTOCOL.md](docs/PROTOCOL.md) — le protocole IAW rétro-ingéniéré
- [docs/ARCHITECTURE.md](docs/ARCHITECTURE.md) — structure du code et décisions
- [docs/RELEASE.md](docs/RELEASE.md) — publier une version
- [docs/PLAN.md](docs/PLAN.md) — le plan de développement d'origine

## État (20/09/2026)

| Jalon | Contenu | État |
|---|---|---|
| M0 | Scaffold workspace, app qui boote, CI 3 OS | ✅ terminé |
| M1 | Cœur protocole (iaw-core) : defs 16F, session, simulateur, série, recording, CLI de probe | ✅ terminé — **validé sur véhicule réel** (Punto 55 1.1 SPI, 06/09) |
| M2 | UI : connexion, paramètres live, graphes, i18n, logs debug (niveau à chaud, export ZIP Bureau + notification) | ✅ terminé |
| M3 | Défauts, tests actionneurs, réglages (UI) + garde-fou état moteur | ✅ terminé |
| M4 | Replay des captures, dashboard jauges, export CSV, enregistrement UI, préférences | ✅ terminé |
| M5 | Pipeline de release 3 OS, docs matériel, traductions legacy | ✅ terminé |
| V2 | Autres familles d'ECU (18F, 8F_68, 18FD, 04K, CODE standalone) | à faire |

Seule la famille **IAW-6F/16F** est couverte en V1 : c'est celle du véhicule
d'essai. L'architecture est multi-ECU, les autres familles sont un portage
mécanique (voir [docs/STATUS.md](docs/STATUS.md)).

### Reste à faire notable

- Capture de référence « complète » sur la voiture (contact mis pendant
  l'attente de l'ISO, moteur démarré) pour enrichir les fixtures.
- Première release publique : taguer `v0.1.0`.
- Divers : interrupteur « moteur tournant » dans le mode Simulation, choix de
  langue dans l'UI, dashboard configurable.

## Développement

Prérequis : Rust stable, Node.js 20+, dépendances Tauri v2.

```bash
cargo test --workspace   # tests du cœur protocole
npm run tauri dev        # app en mode développement
```

## Crédits

Protocole, définitions ECU et catalogues de traduction portés depuis
**IAW-Scan 2** © 2011 Tomasz Orczyk (licence BSD 3-clauses). Merci à lui pour
des années de rétro-ingénierie, et à ses traducteurs — voir
[THIRD-PARTY-NOTICES.md](THIRD-PARTY-NOTICES.md).

[IAW-Scan 2]: https://sourceforge.net/projects/iaw-scan2/
