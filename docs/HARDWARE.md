# Matériel et branchement

## Ce qu'il faut

| Élément | Détail |
| --- | --- |
| Interface | Câble **KKL VAG-COM USB** à puce **FTDI** (FT232) |
| Adaptateur | Cordon **OBD-2 femelle → FIAT 3 broches** |
| Véhicule | Fiat / Lancia / Alfa Romeo des années 90 à ECU IAW (pré-OBD2) |

L'interface peut aussi être un KKL en RS-232, mais la version USB/FTDI est la
seule validée ici.

### Pourquoi la puce FTDI n'est pas un détail

Le mode diagnostic des IAW tourne à **7680 bauds**, une vitesse qui n'existe
dans aucune table standard. Les puces FTDI acceptent un diviseur d'horloge
arbitraire et atteignent cette vitesse exactement ; beaucoup de convertisseurs
USB-série bon marché (Prolific, CH340) ne le peuvent pas et se contentent
d'arrondir à la vitesse standard la plus proche, ce qui ne communique pas.

Un câble annoncé « KKL VAG-COM » n'est pas forcément FTDI. En cas de doute,
`probe --list` marque les ports reconnus comme FTDI :

```bash
cargo run -p iaw-core --example probe -- --list
```

```
/dev/cu.usbserial-A50285BI (USB 0403:6001) [FTDI ✓]
```

L'identifiant USB `0403` est celui de FTDI.

## Branchement

1. Contact **coupé**.
2. Brancher l'adaptateur 3 broches sur la prise de diagnostic du véhicule, et
   le câble KKL dessus.
3. Brancher l'USB sur l'ordinateur.
4. Lancer OpenIAW (ou le probe), **puis** mettre le contact — voir ci-dessous.

La prise de diagnostic 3 broches se trouve selon les modèles dans le
compartiment moteur (souvent près de la batterie ou du boîtier à fusibles) ou
sous la planche de bord côté conducteur.

> **Brochage** : utiliser un cordon adaptateur OBD-2 → FIAT 3 broches du
> commerce, câblé pour ces véhicules. Le brochage exact de la prise n'est pas
> documenté dans les sources d'origine d'IAW-Scan 2 et n'est pas reproduit ici
> : un branchement erroné met en contact l'alimentation et la ligne de
> diagnostic. Seule indication laissée par l'auteur d'origine, pour les
> interfaces ne gérant qu'une seule ligne K : le « mode compatibilité »
> fonctionne avec les **broches 1 et 3 de la prise de diagnostic reliées
> entre elles**.

## La procédure du contact (important)

L'ECU n'émet son identification complète (**ISO**, d'où se déduit le modèle
exact du véhicule) **qu'une seule fois, au moment où l'on met le contact**.

- Contact mis **pendant** que l'application attend (état `waiting_iso`) → ISO
  complet, modèle du véhicule affiché.
- Contact **déjà mis** au lancement → le broadcast a été manqué.
  L'identification se rabat sur le CODRIC : la famille d'ECU est correctement
  reconnue et tout fonctionne, mais le modèle reste inconnu et l'ISO s'affiche
  en `55D085??????`.

Donc, pour une identification complète :

1. Couper le contact et attendre une dizaine de secondes.
2. Lancer OpenIAW (ou le probe) et attendre l'affichage de `waiting_iso`.
3. Mettre le contact.

L'attente dure 10 secondes ; passé ce délai l'application tente quand même
l'identification directe.

## macOS

Le port apparaît en `/dev/cu.usbserial-XXXXXXXX` avec le pilote FTDI intégré
à macOS. Rien à installer.

## Linux

Le port apparaît en `/dev/ttyUSB0`. Il appartient au groupe `dialout`, dont
l'utilisateur doit faire partie :

```bash
sudo usermod -aG dialout $USER   # puis se déconnecter / reconnecter
```

Pour éviter de toucher aux groupes, une règle udev donne l'accès aux seuls
câbles FTDI. Créer `/etc/udev/rules.d/99-openiaw-ftdi.rules` :

```
# Câble KKL à puce FTDI FT232 — accès en lecture/écriture à l'utilisateur local
SUBSYSTEM=="tty", ATTRS{idVendor}=="0403", ATTRS{idProduct}=="6001", TAG+="uaccess"
```

Puis recharger sans redémarrer :

```bash
sudo udevadm control --reload-rules && sudo udevadm trigger
```

Certains câbles utilisent un FT232 plus récent, avec l'identifiant produit
`6015` au lieu de `6001` ; adapter la règle à ce que montre `lsusb`.

## Windows

Le câble apparaît comme un port `COMx` une fois les pilotes FTDI installés
(Windows Update les fournit généralement seul). Le numéro exact se lit dans le
Gestionnaire de périphériques, section « Ports (COM et LPT) ».

## En cas de problème

| Symptôme | Piste |
| --- | --- |
| Aucun port listé | Câble non branché, ou puce non-FTDI sans pilote |
| `pas de broadcast ISO en 10s` | Contact mis trop tôt — voir la procédure ci-dessus |
| `échec de la séquence de réveil` | Adaptateur mal enfiché, ou interface à ligne K unique sans les broches 1 et 3 reliées |
| ECU non identifié | Famille d'ECU non couverte par la V1 (seule IAW-6F/16F l'est) |
| Communication instable | Essayer le mode compatibilité (délai porté à 20 ms) |

Pour un diagnostic fin, le probe affiche chaque octet échangé :

```bash
RUST_LOG=trace cargo run -p iaw-core --example probe -- /dev/cu.usbserial-XXXX
```

Dans l'application, le même détail s'obtient en passant le niveau de log à
`trace`, puis en exportant le ZIP de logs sur le Bureau.

## Voir aussi

- [PROTOCOL.md](PROTOCOL.md) — ce qui circule sur la ligne K
- [RELEASE.md](RELEASE.md) — installer les paquets publiés
- [STATUS.md](STATUS.md) — matériel et véhicules réellement validés
