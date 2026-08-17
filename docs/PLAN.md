# Plan — Modernisation d'IAW-Scan 2 en app Tauri multiplateforme ("OpenIAW", nom de travail)

## Contexte

IAW-Scan 2 (IES_2 v0.85, C# WinForms .NET 2.0, licence BSD 3-clauses, Tomasz Orczyk) est un outil de diagnostic Windows pour les ECU Magneti-Marelli IAW des Fiat/Lancia/Alfa des années 90 (pré-OBD2). Objectif : le réécrire en application de bureau moderne **Tauri v2** (Rust + UI web), **macOS d'abord**, puis Windows/Linux. Projet à **sources privées** (pas open source — décision du 14/08/2026) : dépôt GitHub privé, distribution binaire publique possible, en conservant **toutes les mentions BSD 3-clauses obligatoires** de l'auteur original (la BSD autorise la redistribution binaire sans publication des sources).

Décisions actées avec l'utilisateur :
- Stack : Tauri v2 (app standalone, webview système, cœur Rust).
- **V1 recentrée (décision du 17/08/2026) : support de la seule famille IAW-6F/16F** — celle de la Fiat Panda 1.1 (1108 FIRE SPI) de 1996 de Sylvain (`Panda 1108 SPI CA ECE F2`, ISO `55D0850B9449`), immobilizer FIAT CODE du 16F inclus (requêtes 0x71/0x72). L'architecture reste multi-ECU (catalogue `EcuDef`, cascade de détection) mais un seul def est porté et testé. Les 5 autres familles (iaw18f, iaw8f_68, iaw18fd, iaw04k, code standalone) passent en **V2** — portage mécanique ultérieur, le gros du travail structurel étant fait en V1.
- V1 = **parité IES_2 sur le 16F** (live data sélectifs, défauts lecture/effacement, tests actionneurs, réglages, log CSV, simulation) **+ replay des logs + dashboard jauges**.
- i18n EN + FR (import des 8 traductions legacy plus tard).
- **Sources privées, pas d'objectif open source.** Obligations BSD conservées : copyright + notice + disclaimer de Tomasz Orczyk reproduits dans la boîte "À propos" et un fichier `THIRD-PARTY-NOTICES` livré avec l'app ; pas d'usage du nom de l'auteur en promotion.
- Matériel : câble KKL VAG-COM USB (FTDI) + adaptateur FIAT 3 broches — écho toujours présent, déjà validé sous Windows avec IES_2.

Sources de référence (lecture seule, à porter) :
- `ecuscan/IES_2_0_85/IES_2/ECU/ecu.cs` — init 1200 bauds (0x0F/0xAA/0xCC + délais 110/110/150 ms) → 7680 bauds, requête 1 octet → écho + réponse, lecture ISO/CODRIC.
- `ecuscan/IES_2_0_85/IES_2/frmMain.cs` — boucle de polling (l.625-713), mode actif ADM tests/réglages (l.755-870), perte de com après 2 échecs.
- `ecuscan/IES_2_0_85/IES_2/DataStructs.cs` — structures déclaratives (dataElement/testElement/adjustElement/errorElement).
- `ecuscan/IES_2_0_85/IES_2/ECU/iaw16f.cs` + 5 frères — formules, adresses, bitmaps d'erreurs, tables ISO→modèle (~45 voitures).
- `ecuscan/IES_2_0_85/IES_2/Res/lang.resx` (+ 7 langues) — clés i18n canoniques.

## Architecture

### Layout du dépôt (workspace cargo) — à créer dans `/Users/sylvain/IA/perso/fiat/openiaw/`

```
openiaw/
├── Cargo.toml                  # workspace = crates/* + src-tauri
├── crates/iaw-core/            # crate protocole PUR, zéro dépendance Tauri, testable
│   └── src/
│       ├── transport.rs        # trait Transport + SerialTransport (serialport v4)
│       ├── sim.rs              # SimTransport : faux ECU animé + fautes injectables
│       ├── replay.rs           # ReplayTransport : relit les logs JSONL, temps virtuel
│       ├── protocol.rs         # init lent, query avec écho, ISO/CODRIC, ADM
│       ├── session.rs          # machine à états + scheduler + thread dédié
│       ├── detect.rs           # cascade d'auto-détection ISO/CODRIC
│       ├── decode.rs           # interpréteur Formula + 3 variantes d'error-decode + table NTC
│       ├── model.rs            # ParamDef, TestDef, AdjustDef, ErrorDef, EcuDef
│       ├── recording.rs        # log brut JSONL + export CSV
│       └── defs/               # 1 module par famille — V1 : iaw16f.rs seul + ECU_CATALOG
│                               #   (V2 : iaw18f.rs, iaw18fd.rs, iaw8f_68.rs, iaw04k.rs, code.rs)
├── src-tauri/                  # app Tauri : commands.rs, bridge.rs (thread↔events), state.rs
├── src/                        # frontend Svelte 5 + TS + Vite
│   ├── lib/ (api.ts, stores/, components/, gauges/, charts/)
│   ├── routes/ (connect, params, errors, tests, adjust, graphs, dashboard, replay)
│   └── messages/ (en.json, fr.json)   # Paraglide i18n
├── .github/workflows/ (ci.yml, release.yml)
├── docs/ (PROTOCOL.md, HARDWARE.md)
└── THIRD-PARTY-NOTICES.md (notice BSD 3-clauses complète de Tomasz Orczyk, embarquée dans l'app) + README.md
```

### Choix structurants

1. **Définitions ECU = tables statiques Rust déclaratives** (pas de fichiers data + parseur) avec un enum `Formula` fermé interprété par `decode.rs` :
   `U8Linear/I8Linear/U16BeLinear/I16BeLinear {scale, offset}`, `RpmPeriod {numerator}` (15e6 ou 30e6, 0 si 0x0000/0xFFFF), `NtcLookup` (table 256 entrées du 04K), `Bit {bit, inverted}`.
   Décodage erreurs : 3 variantes `Style16F | Style18F | StyleCode` (fidèles à `err16F`/`err18F`/`errCODE` du C#, y compris la subtilité stored-vs-active du 16F). Les structures dérivent serde → catalogue exportable en JSON pour l'UI et la doc.
2. **`trait Transport`** : `set_baud`, `write`, `read_byte` (bloquant avec timeout), `set_read_timeout`, `discard_input`, `has_echo()`, `sleep()` (le replay contrôle un temps virtuel). Trois impls : série réelle, simulateur, replay. Toute l'app (UI comprise) fonctionne identiquement sur les trois.
3. **Threading : un thread OS bloquant dédié** possédant le transport et la machine à états (`Disconnected → WaitingIso → Initializing → PassiveDiag ⇄ ActiveDiag → Disconnecting`), commandé par un mpsc `SessionCmd`, émettant des `SessionEvent` vers l'UI. Pas d'async pour le protocole (half-duplex maître-esclave, délais 4-5 ms, timeouts 300 ms — le blocant est plus simple et plus juste).
4. **Scheduler de polling** (copie de frmMain) : chaque cycle interroge l'union dédupliquée des octets des paramètres sélectionnés (délai 4-5 ms entre requêtes), 1 batch `LiveData` par cycle ; erreurs tous les 5 cycles ; 2 échecs consécutifs → `Fault{CommLost}` + proposition de reconnexion auto.
5. **Enregistrement au niveau requête brute** (JSONL : `{t_ms, req, resp, ok}` + entête session) — le replay re-décode tout, les corrections de formules profitent aux vieux logs, et chaque capture réelle devient un test de non-régression. Export CSV décodé séparé (parité IES_2).
6. **Baud 7680 sur macOS : OK par conception** — serialport-rs applique `IOSSIOSPEED` pour les débits non standards ; FTDI génère 7680 exactement (3 MHz/390.625, diviseur valide). Utiliser `/dev/cu.*` (jamais `tty.*`). Gate de validation réelle en M1 avant toute UI.

### Surface IPC Tauri

Commands : `list_ports` (flag FTDI VID 0x0403), `get_ecu_catalog`, `connect(port, ecu)` (`ecu` = Auto | famille | Sim(famille) | Replay(path)), `disconnect`, `select_params`, `run_test`/`cancel_test`, `clear_codes(target)`, `run_adjustment(id, value?)`, `start/stop_recording`, `load_replay`/`replay_ctl`, `read_identity`, `export_csv`.
Events : `connection-state`, `live-data` (batch/cycle, ~5-15 Hz), `error-table`, `test-progress`, `adjustment-result`, `recording-state`, `replay-position`, `session-fault`. Passer `live-data` sur un channel Tauri si le bus d'events montre de la latence.
Plugins : `tauri-plugin-dialog`, `tauri-plugin-store` (préférences : port, params, langue, layout jauges), `tauri-plugin-log`.

### Frontend

- **Svelte 5 (runes) + TypeScript + Vite** — léger, réactivité fine adaptée aux mises à jour 10 Hz, template Tauri officiel.
- **Graphes : uPlot** (canvas, conçu pour le streaming, échelles Y multiples), ring buffer `Float64Array` (~10 min), redraw throttlé par rAF.
- **Dashboard jauges : composants SVG Svelte maison** (arc, barre, tuile numérique, voyant) — pas de lib, layout configurable et persisté.
- **i18n : Paraglide JS**, clés = ids du core (`PERIODE`, `ErrTPS`, `ShortToGND`…) pour réutiliser les .resx legacy.
- **Écrans** : Connect (port + source + auto-détection + modèle détecté), Parameters (sélection + table live), Errors (moteur + immo, actif/mémorisé/cause, effacement avec confirmation), Tests (durée, moteur requis, run/cancel, résultat), Adjustments (avec relecture d'état et confirmations), Graphs (4 canaux), Dashboard, Replay (play/pause/seek/vitesse — tous les écrans marchent en replay).

## Tests — politique stricte

**Principes (non négociables)** :
- **Couverture unitaire maximale** des deux côtés : backend Rust (en particulier toute la couche protocolaire) ET frontend (stores, formatage, composants).
- **Tout bug détecté = correctif + test unitaire de non-régression** ajouté dans le même commit. Aucune correction sans test qui aurait attrapé le bug.
- **Aucune livraison ne part sans que TOUS les tests passent** : la CI est bloquante sur PR et le workflow de release refuse de produire des artefacts si un test échoue (le job release dépend du job test, 3 OS).
- Suivi de couverture : `cargo-llvm-cov` pour Rust et couverture vitest pour le front, rapportées en CI (seuil indicatif à viser sur iaw-core : >90 % ; l'objectif est la couverture réelle des chemins protocole/décodage, pas le chiffre).

**Backend Rust (iaw-core)** :
1. **Unitaires decode** : table de fixtures `(octets bruts) → valeur attendue` pour chaque paramètre de chaque famille portée (V1 : 16F, ~60 assertions ; V2 : les autres familles au fur et à mesure), calculées depuis le C# avec référence `fichier:ligne` en commentaire. Bitmaps d'erreurs synthétiques couvrant les variantes de décodage portées (V1 : Style16F + StyleCode).
2. **Unitaires protocole** : séquence d'init (octets ET ordre des délais), gestion d'écho, lecture ISO/CODRIC (y compris sentinel 16F et variante 04K), timeouts, purge de buffer — chaque fonction de `protocol.rs` testée isolément contre un transport mock.
3. **Intégration contre SimTransport** : cascade de détection (1 profil sim par famille portée + ISO inconnu), scheduler (union dédupliquée des requêtes, erreurs tous les 5 cycles), CommLost après exactement 2 échecs, ADM (succès/timeout/cancel en cours de test), réglages avec readback, fautes injectées (octets corrompus, écho manquant, déconnexion en plein cycle).
4. **Golden replay** : logs JSONL (synthétiques puis captures réelles dans `tests/fixtures/`) rejoués, sortie décodée comparée en snapshot — toute évolution du décodeur est validée contre les captures réelles accumulées.

**Frontend** :
5. **Vitest unitaires** : stores de session (hydratation depuis les events, transitions d'état), formatage des valeurs/unités, logique de sélection des paramètres, ring buffer des graphes, clés i18n complètes (test qui échoue si une clé manque dans en.json ou fr.json).
6. **Tests de composants** (vitest + Testing Library Svelte) : tables paramètres/erreurs, garde-fous des confirmations (effacement, réglages), barre de replay.
7. Le mode **Simulation** reste le banc d'essai manuel de bout en bout, et les scénarios critiques (connexion → live data → défaut → effacement) sont scriptés en test d'intégration WebDriver (`tauri-driver`) si le coût reste raisonnable — sinon checklist manuelle documentée dans docs/RELEASE-CHECKLIST.md, exécutée avant chaque release.

**Validation voiture réelle, incrémentale** : (a) CLI M1 — port à 7680 s'ouvre, broadcast ISO vu à 1200 (GATE go/no-go) ; (b) init + ISO/CODRIC + modèle ; (c) soak 30 min live data avec enregistrement (→ fixture) ; (d) défaut provoqué (débrancher capteur), lecture, effacement ; (e) test actionneur sûr (compte-tours, pompe) ; (f) réglages en dernier, moteur arrêté. Chaque session réelle est enregistrée en brut → nouvelles fixtures de non-régression.

## Logs de debug

Objectif : pouvoir diagnostiquer un problème terrain **uniquement à partir des logs**.
- **Backend : `tracing`** (+ `tracing-subscriber`) dans iaw-core et src-tauri, niveaux ERROR/WARN/INFO/DEBUG/TRACE :
  - TRACE : chaque octet TX/RX horodaté (`req=0x03 echo=0x03 resp=0x80 dt=6.2ms`), changements de baud, purges de buffer ;
  - DEBUG : transitions de la machine à états, cycles du scheduler, détection (ISO/CODRIC bruts + résultat de chaque étape de la cascade), entrée/sortie ADM ;
  - INFO : connexion/déconnexion, ECU détecté, tests lancés/résultats, effacements ;
  - WARN/ERROR : timeouts, échos manquants, CommLost, erreurs de port.
- **Sortie** : `tauri-plugin-log` → fichier rotatif dans le dossier de logs de l'app (`~/Library/Logs/openiaw/` sur macOS, équivalents Windows/Linux) + console en dev. Niveau réglable dans l'UI (Réglages → "Logs de debug") sans redémarrage ; TRACE activable pour une session de capture.
- **Frontend** : les erreurs JS et les events reçus (en mode debug) sont relayés vers le même fichier via le plugin log — une seule timeline à lire.
- **UI d'assistance** : bouton "Ouvrir le dossier de logs" + "Copier le rapport de diagnostic" (versions app/OS, port, ECU détecté, dernières lignes de log) pour faciliter le support et les rapports de bug.
- **Export des logs en ZIP** : bouton "Exporter les logs" qui crée une archive `openiaw-logs-YYYYMMDD-HHmm.zip` **sur le Bureau de l'utilisateur** (crate `zip` côté Rust, chemin Bureau via `dirs`), contenant les fichiers de logs tracing, le rapport de diagnostic (app/OS/port/ECU) et, si présent, l'enregistrement JSONL de la session en cours. Une **notification** confirme l'export à l'utilisateur (`tauri-plugin-notification` + toast dans l'app avec le chemin du fichier), prête à être transmise pour analyse.
- Le log brut JSONL d'enregistrement (niveau requête) reste distinct : c'est la donnée rejouable ; les logs tracing sont le journal lisible. Les deux se recoupent par timestamps.

## CI / Release

- `ci.yml` : matrice ubuntu-22.04/macos-14/windows-latest — fmt, clippy -D warnings, `cargo test --workspace`, `npm run test` (vitest) + `npm run check`, rapports de couverture (cargo-llvm-cov + vitest), build debug (ubuntu : `libwebkit2gtk-4.1-dev`, `libudev-dev`). **Bloquante sur PR.**
- `release.yml` : `tauri-apps/tauri-action` sur tag `v*` → `.dmg` (aarch64+x86_64), `.msi`/NSIS, `.AppImage`+`.deb`, GitHub Release draft. **Le job de build dépend du job de tests complet (3 OS) : aucun artefact n'est produit si un test échoue.**
- macOS : non signé au départ (documenter clic-droit-Ouvrir) ; secrets Apple branchés dans tauri-action quand un certificat existera. Linux : règle udev optionnelle FTDI 0403:6001 + doc dialout.

## Jalons

| Jalon | Contenu | Taille | Critère "voiture réelle" |
|---|---|---|---|
| **M0** | Scaffold workspace + app Tauri qui boote + trait Transport + CI verte 3 OS + THIRD-PARTY-NOTICES (BSD Orczyk) | S | — |
| **M1** | iaw-core : EcuDef **iaw16f** porté (immo 16F inclus), decode + suite de tests complète, SerialTransport, SimTransport, session/scheduler/détection (structure multi-ECU, 1 famille branchée), recording, instrumentation `tracing` (TRACE octets → INFO session), CLI de probe | **M** | GATE : ISO vu à 1200 bauds, init OK, ISO/CODRIC lus, valeurs plausibles au ralenti sur la Panda (macOS) |
| **M2** | Bridge Tauri, écrans Connect + Parameters + Graphs, i18n EN/FR, mode simulation dans l'UI, logs fichier (plugin-log) + réglage du niveau + bouton "Ouvrir les logs" + export ZIP sur le Bureau avec notification, tests vitest des stores | M | Session live complète en GUI, soak 30 min enregistré |
| **M3** | Écrans Errors/Tests/Adjustments, effacement, flux ADM bout en bout, garde-fous | M | Défaut provoqué lu et effacé, 2 tests actionneurs depuis la GUI |
| **M4** | Replay (transport + UI), Dashboard jauges, export CSV, préférences persistées | M | Replay identique au live sur les captures M2/M3 |
| **M5** | Packaging 3 OS, docs (README/HARDWARE/PROTOCOL), import traductions legacy, signature optionnelle | S-M | Install depuis une Release GitHub → connexion à la voiture |
| **V2** | Portage des 5 autres familles (iaw18f, iaw8f_68, iaw18fd, iaw04k, code standalone) : defs + fixtures + profils sim, décodage Style18F, chemin 04K sans init lent | M | Validation communautaire/opportuniste (pas de véhicule de test à disposition) |

## Risques & parades

1. **7680 bauds macOS** : théoriquement résolu (IOSSIOSPEED + diviseur FTDI exact) — gate M1 sur matériel réel avant l'UI ; plan B = transport D2XX derrière le même trait (à éviter : conflit driver VCP).
2. **Timing** : non-critique par conception (délais = minimums ; oversleep = juste moins de débit). Windows : `spin_sleep` si le débit déçoit.
3. **Perf webview** : batch IPC par cycle + uPlot canvas + rAF — largement suffisant pour 4 canaux à 15 Hz.
4. **Fidélité du portage** (risque n°1 réel) : fixtures ligne-à-ligne référencées au C#, golden logs réels, définitions déclaratives lisibles en review.
5. **Variantes matérielles** (04K sans init lent, sentinel ISO 16F, sans immo) : override manuel de famille sur l'écran Connect + log brut toujours dispo + chemin "ECU inconnu" qui affiche ISO/CODRIC bruts et invite à transmettre une capture via l'export ZIP (support).

## Vérification finale

- `cargo test --workspace` vert (decode + protocole + golden).
- App lancée en mode Simulation : tous les écrans fonctionnels sans matériel.
- Replay d'un log de fixture : valeurs identiques au snapshot.
- Sur la voiture (quand disponible) : échelle de validation M1→M3 ci-dessus.
- CI verte sur les 3 OS, artefacts de release générés sur tag.
