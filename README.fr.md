<p align="center"><a href="README.md">Русский</a> · <a href="README.en.md">English</a> · <a href="README.fr.md">Français</a></p>

<p align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="ui/assets/tray-white.png">
    <img src="ui/assets/tray-black.png" width="96" alt="Logo de BYDLO">
  </picture>
</p>

<h1 align="center">BYDLO</h1>
<p align="center"><b>B</b>ypass <b>Y</b>our <b>D</b>igital <b>L</b>imitations <b>O</b>nline<br>
<i>Une seule application. Tous les protocoles.</i></p>

BYDLO est un client graphique libre et gratuit pour les VPN, les proxys et les outils qui facilitent
l’accès à un Internet ouvert. Une même interface permet de piloter des moteurs éprouvés (sing-box,
Xray-core, AmneziaWG et OpenVPN), ainsi que [Zapret](https://github.com/Flowseal/zapret-discord-youtube)
et [tg-ws-proxy](https://github.com/Flowseal/tg-ws-proxy).

## État du projet

> **BYDLO 0.9 est en cours de développement en Rust sur la branche `main`. Cette version n’est pas encore utilisable.**
> La version à utiliser aujourd’hui est la **0.4.4**. Vous pouvez [la télécharger](https://github.com/endercodezz/BYDLO/releases)
> ou consulter le code source et la documentation en russe sur la branche [`legacy/0.4`](https://github.com/endercodezz/BYDLO/tree/legacy/0.4).

Pour la version 0.9, nous avons réécrit le logiciel en limitant volontairement le nombre de fonctionnalités.

- **Une interface épurée** à trois onglets (VPN, Outils et Paramètres).
- **Respect de la vie privée dès la conception et priorité au traitement local.** Aucune télémétrie, aucune requête
  en arrière-plan par défaut. BYDLO consigne toutes les requêtes externes et chiffre les secrets à l’aide
  d’une clé conservée dans le trousseau du système.
- **Tous les moteurs sont inclus.** Chaque plateforme dispose d’une seule archive. BYDLO vérifie la somme SHA-256 de chaque
  moteur avant sa première exécution et ne télécharge rien depuis GitHub ([ADR-0013](docs/adr/0013-bundled-engines.md)).
- **Windows, Linux, macOS et Android** ([ADR-0012](docs/adr/0012-android.md)).

L’[audit](docs/REIMAGINED-0.9.md) explique quelles fonctionnalités ont été retirées et pourquoi.
Les [décisions d’architecture](docs/adr/README.md) décrivent les choix retenus.
La [feuille de route](docs/ROADMAP.md) et le [ticket de suivi nº 538](https://github.com/endercodezz/BYDLO/issues/538)
recensent les travaux prévus. Ces documents sont en russe.
Une bêta publique `0.9.0-beta` précédera la version stable `0.9.0`, prévue après une semaine de tests sans incident critique.

L’interface est disponible en russe et en anglais. Il n’existe pas encore d’interface en français.
Ces captures de la version 0.9 en développement montrent l’interface anglaise en mode simulation (Mock),
avec des profils fictifs.

<p align="center">
  <img src="docs/images/en/desktop-6.png" width="265" alt="Onglet VPN en thème sombre avec une connexion simulée active et deux profils fictifs">
  <img src="docs/images/en/desktop-7.png" width="265" alt="Onglet Tools en thème clair avec TgWsProxy et la simulation de Zapret">
  <img src="docs/images/en/desktop-8.png" width="265" alt="Onglet Settings en thème clair avec la langue, le thème et la couleur d’accentuation">
</p>

### Si vous utilisez la version 0.4

- Jusqu’à la sortie de la 0.9.0, seules les anomalies critiques de la série 0.4.x seront corrigées.
- Les programmes d’installation, paquets `.deb` et Arch, AppImage et flake NixOS sont disponibles sur la
  [page des versions](https://github.com/endercodezz/BYDLO/releases) ou dans la branche `legacy/0.4`
  (avec Nix, exécutez `nix run "github:endercodezz/BYDLO?ref=legacy/0.4"`).
- Sous NixOS, lancez la version 0.9 avec `nix run github:endercodezz/BYDLO`. Pour l’installer, importez
  `bydlo.nixosModules.default` et définissez `programs.bydlo.enable = true;`.
  Consultez le [guide de configuration du module et du compte propriétaire du service auxiliaire](docs/NIXOS.md).
- `notice.json` et `themes/` restent sur `main` car les installations de la version 0.4 les lisent sur cette branche.

## Installation

Aucune version 0.9 n’a encore été publiée. Chaque plateforme disposera d’une archive à décompresser
manuellement et des options d’installation ci-dessous. Remplacez `<версия>` par le numéro de version.

| Système | Fichier |
|---|---|
| Windows x64 | `bydlo-<версия>-windows-x86_64-setup.exe`, service auxiliaire inclus |
| Debian 13, Ubuntu 24.04 et versions ultérieures | `bydlo-<версия>-linux-x86_64.deb` |
| Fedora, openSUSE | `bydlo-<версия>-linux-x86_64.rpm` |
| Arch Linux | `bydlo-<версия>-linux-x86_64.pkg.tar.zst` |
| Autres distributions Linux | `bydlo-<версия>-linux-x86_64.AppImage`, service auxiliaire à installer depuis les paramètres |
| NixOS | [flake](docs/NIXOS.md) |
| macOS, Apple Silicon | `bydlo-<версия>-macos-aarch64.pkg`, service auxiliaire inclus |

Sous Linux, [une commande suffit pour activer le service auxiliaire](docs/DESKTOP.md#установка-helper-на-linux)
nécessaire pour faire passer le trafic de tout l’appareil par le VPN. Les fichiers ne portent pas de signature de développeur.
Windows et macOS signaleront donc un éditeur inconnu. Le [guide de vérification](docs/VERIFY.md) explique
comment vérifier l’attestation de compilation et les sommes de contrôle (`SHA256SUMS`), puis ouvrir l’application.

## Compilation à partir des sources

```bash
source scripts/env.sh   # PowerShell: . ./scripts/env.ps1
./scripts/check.sh      # fmt, clippy et tests sans démarrer les moteurs
```

Pour en savoir plus, consultez [docs/BUILD.md](docs/BUILD.md).

## Documentation

Sauf indication contraire, ces documents sont en russe.

- [Audit et orientations pour la version 0.9](docs/REIMAGINED-0.9.md)
- [Décisions d’architecture (ADR)](docs/adr/README.md)
- [Feuille de route](docs/ROADMAP.md)
- [Compilation](docs/BUILD.md) · [Tests](docs/TESTING.md) · [Compatibilité](docs/COMPATIBILITY.md)
- [Git et revue de code](docs/GIT-WORKFLOW.md) · [Guide de contribution](CONTRIBUTING.fr.md) (en français)
- [Historique des versions 0.1 à 0.4](docs/RELEASE_NOTES.md)
- [Composants tiers et licences](THIRD_PARTY_NOTICES.md)
- [Consignes pour les agents d’IA](AGENTS.md) (en anglais)

## Contribuer

Commencez par le [guide de contribution](CONTRIBUTING.fr.md). Il présente la compilation, les règles de sécurité
réseau et les étapes à suivre, du ticket à la pull request en passant par la création d’une branche.
Le [ticket de suivi nº 538](https://github.com/endercodezz/BYDLO/issues/538) regroupe les tâches de la version 0.9.

## Soutenir le projet

Pour soutenir le développement de BYDLO, vous pouvez envoyer des **Tether (USDT)** sur le réseau **TRON (TRC-20)**
à l’une des deux adresses suivantes.

- `TJQ3sBdoZFnT1Zvsgb4DwtibqU2uuHZSdh`
- `THJR1m7gu37LWtz5VqrSjU4jd9xFZ9mCgF`

## Remerciements

BYDLO s’appuie sur le travail des projets
[Flowseal/zapret-discord-youtube](https://github.com/Flowseal/zapret-discord-youtube),
[bol-van/zapret](https://github.com/bol-van/zapret),
[Flowseal/tg-ws-proxy](https://github.com/Flowseal/tg-ws-proxy),
[SagerNet/sing-box](https://github.com/SagerNet/sing-box),
[XTLS/Xray-core](https://github.com/XTLS/Xray-core),
[WireGuard](https://www.wireguard.com),
[AmneziaWG](https://github.com/amnezia-vpn),
[OpenVPN](https://github.com/OpenVPN/openvpn)
et des autres projets cités dans [THIRD_PARTY_NOTICES.md](THIRD_PARTY_NOTICES.md). Merci à toutes leurs équipes.

Merci tout particulièrement à [@yawaflua](https://github.com/yawaflua) d’avoir hébergé le dépôt, les tickets et
l’intégration continue sur son instance Gitea et ses machines de compilation lorsque GitHub a temporairement
suspendu le compte du projet.

## Contributrices et contributeurs

Merci à toutes les personnes qui participent au développement de BYDLO ❤️

[![Contributrices et contributeurs](https://contrib.rocks/image?repo=endercodezz/BYDLO&max=100&columns=12)](https://github.com/endercodezz/BYDLO/graphs/contributors)

## Licence

BYDLO — Bypass Your Digital Limitations Online<br>
Copyright (C) 2026 endercodezz et les personnes qui contribuent à BYDLO

BYDLO est distribué sous la [licence publique générale GNU version 3.0 ou ultérieure](LICENSE).
Les composants tiers conservent leurs licences respectives. Consultez [THIRD_PARTY_NOTICES.md](THIRD_PARTY_NOTICES.md).

Respectez la législation de votre pays. Utilisez BYDLO uniquement sur les réseaux et les serveurs auxquels
vous avez le droit d’accéder.
