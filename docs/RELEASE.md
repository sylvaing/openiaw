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

## Paquets de test, sans publier

Lancer le workflow « Release » à la main (onglet Actions → Release → *Run
workflow*, ou `gh workflow run release.yml`) construit les paquets des trois
plateformes **sans créer de release** : ils sont déposés en artefacts du run,
téléchargeables depuis sa page pendant 14 jours.

C'est le moyen d'essayer une version Windows ou Linux depuis un Mac : la
compilation croisée n'est pas praticable (les paquets Linux réclament GTK et
WebKit2GTK natifs, le `.msi` réclame WiX sous Windows), alors que la CI
construit chaque plateforme sur sa propre machine.

```bash
gh workflow run release.yml
gh run watch                       # suivre l'avancement
gh run download <id> -D ./paquets  # récupérer les artefacts
```

Pour un essai local rapide sur sa propre machine uniquement :

```bash
npm run tauri build
```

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

Pour signer plus tard, aucun changement de workflow n'est nécessaire : il
suffit de renseigner les secrets du dépôt `APPLE_CERTIFICATE`,
`APPLE_CERTIFICATE_PASSWORD`, `APPLE_SIGNING_IDENTITY`, `APPLE_ID`,
`APPLE_PASSWORD` et `APPLE_TEAM_ID`. `release.yml` ne les exporte que si
`APPLE_CERTIFICATE` est non vide.

> Ce détour n'est pas une coquetterie : exporter ces variables à vide fait
> **échouer** la construction macOS. Le bundler Rust lit
> `std::env::var("APPLE_CERTIFICATE")`, qui répond `Ok("")` pour une variable
> définie mais vide, et tente alors d'importer un certificat inexistant.

## Linux : accès au câble

Le port série FTDI appartient au groupe `dialout` :

```bash
sudo usermod -aG dialout $USER   # puis se déconnecter/reconnecter
```

Une règle udev dédiée évite d'avoir à toucher aux groupes : voir
[HARDWARE.md](HARDWARE.md).
