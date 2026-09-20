# Publier une version

## Principe

Un tag `vX.Y.Z` poussé sur GitHub déclenche `.github/workflows/release.yml`,
qui **vérifie d'abord** (format, clippy, tests Rust et frontend sur macOS,
Linux et Windows) et ne construit les paquets **que si tout est vert**. Les
artefacts sont attachés à une release **en brouillon** : rien n'est visible
tant que vous ne l'avez pas publiée à la main.

## Procédure

```bash
node scripts/bump-version.mjs 0.2.0   # les trois manifestes d'un coup
cargo check --workspace               # met Cargo.lock à jour
git commit -am "Version 0.2.0"
git tag v0.2.0
git push --follow-tags
```

Puis, une fois le workflow terminé : relire la release en brouillon sur
GitHub, vérifier les paquets, publier.

Pour une répétition générale sans rien publier, lancer le workflow
« Release » à la main (`workflow_dispatch`) : seule la phase de
vérification s'exécute.

## Garde-fous

- **Tests bloquants** : la construction dépend du job de vérification.
- **Cohérence des versions** : `scripts/check-version.mjs` compare le tag à
  `package.json`, `src-tauri/tauri.conf.json` et `[workspace.package]` du
  `Cargo.toml`. Un tag `v0.2.0` sur des manifestes en 0.1.0 échoue avant
  toute construction (sinon le binaire sortirait mal estampillé).
  Vérification locale : `npm run version:check`.

## Paquets produits

| Plateforme | Format | Note |
| --- | --- | --- |
| macOS | `.dmg` universel | Intel et Apple Silicon dans un seul paquet |
| Windows | `.msi`, `.exe` | |
| Linux | `.AppImage`, `.deb` | construit sur Ubuntu 22.04 |

## macOS : application non signée

Faute de compte développeur Apple, la `.dmg` sort non signée et non
notarisée. Au premier lancement : **clic droit sur OpenIAW → Ouvrir**, puis
confirmer. Un double-clic direct affiche un refus de Gatekeeper sans
proposer d'ouvrir quand même.

Pour signer plus tard, aucun changement de workflow n'est nécessaire : les
variables sont déjà câblées dans `release.yml`, il suffit de renseigner les
secrets du dépôt `APPLE_CERTIFICATE`, `APPLE_CERTIFICATE_PASSWORD`,
`APPLE_SIGNING_IDENTITY`, `APPLE_ID`, `APPLE_PASSWORD` et `APPLE_TEAM_ID`.

## Linux : accès au câble

Le port série FTDI appartient au groupe `dialout` :

```bash
sudo usermod -aG dialout $USER   # puis se déconnecter/reconnecter
```

Une règle udev dédiée (à ajouter dans `docs/HARDWARE.md`) évite d'avoir à
toucher aux groupes.
