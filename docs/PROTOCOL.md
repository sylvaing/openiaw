# Protocole de diagnostic Magneti-Marelli IAW (famille 6F/16F)

Savoir rétro-ingéniéré porté d'IAW-Scan 2 (IES_2 v0.85, Tomasz Orczyk, BSD
3-clauses) et implémenté dans `crates/iaw-core`. Les références `fichier:ligne`
pointent vers les sources C# d'origine (`ecuscan/IES_2_0_85/`). **Ne rien
"corriger" ici sans capture réelle prouvant l'écart.**

## Couche physique

- **Ligne K** (ISO 9141 physique) via prise FIAT 3 broches, câble **KKL USB**
  (FTDI recommandé). TX et RX sont reliés sur la ligne K : **chaque octet émis
  revient en écho** sur la réception et doit être jeté avant de lire la réponse.
- **8N1, sans contrôle de flux.** Deux débits :
  - **1200 bauds** : broadcast ISO à la mise du contact + séquence de réveil ;
  - **7680 bauds** (non standard) : mode diagnostic. Exact sur FTDI
    (3 MHz / 390,625). Sur macOS via `IOSSIOSPEED` (géré par serialport-rs) ;
    toujours ouvrir `/dev/cu.*`, jamais `tty.*`.

## Connexion

1. **Broadcast ISO** : contact mis, l'ECU émet spontanément 6 octets à
   1200 bauds : `0x55` (sync) + 5 octets d'identification véhicule.
   Attendre jusqu'à 10 s (réf. `frmMain.cs:549-603`). Après réception,
   pause de 550 ms avant le réveil (`frmMain.cs:601`).
2. **Séquence de réveil** (1200 bauds, réf. `ecu.cs:58-72`) :
   `0x0F` → 110 ms → `0xAA` → 110 ms → `0xCC` → 150 ms → purge du buffer →
   passage à 7680 bauds. Les délais sont des minimums.
3. Si pas de broadcast (ECU pas complètement éteint) : tenter quand même le
   réveil puis l'identification directe (réf. v1 `Form1.cs:1806-1837`).

## Mode passif (lecture)

- **Modèle requête/réponse 1 octet** : écrire l'adresse (0x01..0x73), jeter
  l'écho, lire 1 octet de réponse. Purger le buffer avant chaque requête
  (réf. `ecu.cs:89-104`).
- **Timings** : 4-5 ms entre requêtes (20 ms en mode compatibilité,
  réf. `frmMain.cs:87,1272-1275`), timeout de lecture 300 ms.
- **Perte de connexion** : 2 échecs consécutifs (réf. `frmMain.cs:703`).
- **Erreurs interrogées 1 cycle sur 5** (réf. `frmMain.cs:664`).

### Carte mémoire 16F (adresses de requête)

| Adresses | Contenu |
|---|---|
| 0x01-0x0F | Paramètres live (régime, injection, avance, MAP, temps, papillon, batterie, lambda, stepper, trim) |
| 0x10-0x12 | Bitmaps défauts **actifs** (entrées / sorties / fonctionnels) |
| 0x13 | Bits d'état 1 (moteur tournant b1, capteurs OK b2, papillon min/max b3, boucle fermée b4, clim b5, autocal OK b6) |
| 0x14-0x16 | Bitmaps défauts **mémorisés** |
| 0x17-0x20 | CODRIC (code pièce de rechange, 10 caractères ASCII) |
| 0x22-0x29 | Autocalibration (ALFAU, ALFAUC, consigne ralenti, offsets stepper) |
| 0x2A | Bits d'état 2 (autocal stepper OK b2, power-latch b6 **inversé**) |
| 0x2B-0x2D | Bitmaps de **cause étendue** des défauts actifs |
| 0x2E-0x30 | Bitmaps de cause étendue des défauts mémorisés |
| 0x32-0x39 | Paramètres AC (ADOFFSET/ADOFFPURG/ADOFFPL/ADGAIN, i16 BE) |
| 0x2A-0x2F | (lecture ISO par requêtes — **muet sur beaucoup de 16F** → sentinelle `55D085??????`, réf. `ecu.cs:120-124`) |
| 0x71/0x72 | Défauts immobilizer FIAT CODE actifs/mémorisés (0x71 muet = pas d'immo, variante ECOL, réf. `ecu.cs:195-199`) |
| 0x73 | Compteur d'erreurs CODE |

Formules de décodage : voir `crates/iaw-core/src/defs/iaw16f.rs` (chaque
paramètre référence sa ligne C#) ou le pied de fichier d'un export CSV.
Exemples clés : régime = `15e6 / mot16(0x01,0x02)` (0 si 0x0000/0xFFFF) ;
températures = `raw - 40` ; batterie = `raw × 0.0625`.

### Décodage des défauts (Style16F)

Un défaut = 1 bit dans le bitmap actif + le même bit dans le mémorisé.
La **cause** (court-circuit masse/+12V, etc.) vient du bitmap étendu :
celui du **mémorisé si le défaut est mémorisé, sinon de l'actif**
(subtilité de `iaw16f.cs:206`). Immobilizer : bits 0-7 de 0x71/0x72,
cause fixe "FIAT CODE".

## Mode actif (ADM) — tests, effacement, réglages

- **Entrée** : envoyer `0xAA`, l'ECU répond `0xAA` (réf. `frmMain.cs:755-764`).
- **Test** : envoyer le code (0x80-0x92), l'ECU l'acquitte en le renvoyant,
  puis pousse spontanément le **résultat** (0xFF = réussi) dans le délai du
  test (2-30 s selon le test). Timeout → envoyer `0xFF` pour abandonner.
- **Sortie** : envoyer `0xFF`, l'ECU confirme `0xFF`.
- **Effacement des défauts** : commande `0x84` (16F), 10 s.
- **Réglages** (réf. `frmMain.cs:1337-1424`) : lire l'octet de statut en
  passif (ex. trim 0x0F), entrer en ADM, envoyer les pré-codes (acquittés),
  pour un réglage "onebyte" envoyer la valeur brute, puis les post-codes
  (`0xFF`), sortir.
- **Garde-fou** : ne jamais lancer un test dont le prérequis moteur
  (tournant/arrêté) ne correspond pas à l'état réel — lu sur le bit 1 de
  0x13 (réf. v1 `Form1.cs:1551-1566`). Tous les tests 16F exigent moteur
  **arrêté**.

### Codes de test 16F (réf. `iaw16f.cs:100-119`)

| Code | Test | Durée max |
|---|---|---|
| 0x80 | Pompe à essence | 30 s |
| 0x81 | Injecteur | 5 s |
| 0x82/0x83 | Bobines 1/2 | 5 s |
| 0x84 | **Effacement des défauts** | 10 s |
| 0x85 | Électrovanne canister | 7 s |
| 0x86 | Compte-tours | 2 s |
| 0x87 | Relais clim | 30 s |
| 0x88 | Relais générique | 30 s |
| 0x89/0x91 | Toggle autocal richesse/stepper (×2 = reset) | — |
| 0x8F/0x92 | Consigne trimmer/stepper (+ valeur, puis 0xFF) | — |

## Identification / détection

- ISO 12 caractères hex (ex. `55D0850B9449` = Panda 1108 SPI CA ECE F2).
- Famille 16F : ISO offset 2 = `D085` (ou `4C85`, Panda ECOL, réf. v1) ;
  repli CODRIC préfixe `61602` (réf. `iaw16f.cs:52-64`).
- Table complète ISO → modèle : `defs/iaw16f.rs` (18 véhicules).
- Familles V2 (préfixes connus, non portés) : 18FD `31800D16…`, 8F/18F
  `3180…` (CODRIC `61600`), 04K (`BC83/CE85/3883/CB82/CB85/D002/CD85`,
  **sans réveil 1200 bauds**, ISO en 0x30-0x35, CODRIC 0x36-0x3F, table NTC
  pour les températures, régime sur 30e6).
