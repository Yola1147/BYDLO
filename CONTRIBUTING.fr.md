<p align="center"><a href="CONTRIBUTING.md">Русский</a> · <a href="CONTRIBUTING.en.md">English</a> · <a href="CONTRIBUTING.fr.md">Français</a></p>

# Contribuer à BYDLO

Merci de votre aide ! BYDLO est un projet libre sous licence GPL-3.0. Chaque contribution compte,
qu’il s’agisse de corriger un bug, de traduire un texte, de faire un essai en conditions réelles,
d’améliorer la documentation ou d’ajouter un moteur.

Les tickets et les pull requests (PR) en anglais sont les bienvenus.

Pour débuter, choisissez un ticket portant le libellé
[`good first issue`](https://github.com/endercodezz/BYDLO/issues?q=is%3Aissue+is%3Aopen+label%3A%22good+first+issue%22).
Ces petites tâches ne demandent pas de connaître l’ensemble du projet. Le libellé
[`help wanted`](https://github.com/endercodezz/BYDLO/issues?q=is%3Aissue+is%3Aopen+label%3A%22help+wanted%22)
signale les tâches pour lesquelles nous avons particulièrement besoin d’aide.

## La sécurité du réseau avant tout

BYDLO gère des VPN, des proxys et Zapret. Il peut modifier les routes, les paramètres DNS, le proxy du système
et les règles du pare-feu. En cours de développement, une erreur peut vous priver d’accès à Internet
ou couper votre accès à distance à la machine.

- **Avant toute compilation ou tout test, chargez `scripts/env.sh` ou `scripts/env.ps1` dans le shell courant.**
  Ces scripts définissent `BYDLO_SAFE_DEV=1`. La politique de sécurité (`bydlo_runtime::safety`) bloque alors
  le démarrage des moteurs réels et les opérations privilégiées, même si vous les demandez par erreur.
- **Vérifiez l’interface et les parcours utilisateur en mode simulation (Mock)** avec `--mock` ou `BYDLO_MOCK=1`.
  Ce mode simule tous les moteurs et ne touche pas au réseau.
- **Les tests automatisés locaux ne doivent jamais lancer de moteurs ni ouvrir de connexions réseau.**
  Simulez les processus, les échanges HTTP et les services du système. Les analyseurs et les générateurs
  de `bydlo-core` n’effectuent aucune opération d’entrée-sortie. Seuls les [tests de bout en bout sur les machines
  hébergées par GitHub](docs/adr/0008-ci-e2e.md) peuvent lancer des moteurs automatiquement.
- **Ne testez les connexions réelles que sur une machine où une coupure serait sans conséquence**,
  par exemple une machine virtuelle ou un appareil dédié. Suivez le [guide de test](docs/TESTING.md).

## Compilation et lancement

Il vous faut Git, [rustup](https://rustup.rs) et Bash ou PowerShell. rustup installe automatiquement
la version de Rust indiquée dans `rust-toolchain.toml`.

```bash
git clone https://github.com/endercodezz/BYDLO.git
cd BYDLO
source scripts/env.sh        # caches dans .tmp/, BYDLO_SAFE_DEV=1
./scripts/check.sh           # fmt, clippy -D warnings, tests
cargo run -p bydlo -- --mock
```

PowerShell : `. ./scripts/env.ps1; ./scripts/check.ps1`.

Les scripts `scripts/env.*` placent le cache de Cargo, les fichiers temporaires et les données de l’application
dans le dépôt (`.tmp/`) sans modifier la configuration du système. Pour chaque PR, l’intégration continue (CI)
effectue les vérifications sous Windows et Linux ainsi qu’une vérification croisée pour macOS, compile
l’application Android et exécute `cargo deny`. Les vérifications complètes sur macOS ont lieu chaque nuit
et à la demande. Pour en savoir plus, consultez [docs/BUILD.md](docs/BUILD.md).

## Organisation du projet

```
crates/bydlo-core      Logique pure sans entrées-sorties, modèles, import, génération de configurations et masquage des secrets.
crates/bydlo-runtime   Gestion des moteurs, supervision, simulation, politique de sécurité, stockage et client réseau.
crates/bydlo-platform  Fonctions propres à chaque système, chemins, trousseau, proxy système et démarrage automatique.
crates/bydlo-ipc       Messages versionnés entre l’application et le service auxiliaire.
apps/bydlo             Application de bureau.
apps/bydlo-helper      Service auxiliaire privilégié (helper).
apps/bydlo-android     Application Android (Kotlin, Rust et Slint).
ui/                    Fichiers d’interface, icônes, thèmes et traductions.
docs/                  Audit, ADR, feuille de route, guides de compilation et de test.
```

Les dépendances vont dans un seul sens (`apps → bydlo-runtime → bydlo-platform, bydlo-ipc → bydlo-core`).
L’interface passe toujours par `bydlo-runtime` pour lancer des processus ou interagir avec le système.
Consultez l’[ADR-0001](docs/adr/0001-rust-workspace.md).

## Règles de développement

- Conservez les **secrets** (UUID, mots de passe, clés privées, configurations WireGuard et OpenVPN)
  séparément des profils. Ils ne doivent jamais apparaître dans les journaux, les messages d’erreur
  ou les sorties de débogage ([ADR-0005](docs/adr/0005-privacy-network-secrets.md)).
- Confiez les **opérations privilégiées** (TUN, proxy système, DNS, routes, pilotes) au service auxiliaire
  sur ordinateur ([ADR-0004](docs/adr/0004-privileges.md)) et à `VpnService` sur Android.
  La politique de sécurité doit autoriser chaque opération au préalable.
- **Aucune requête réseau en arrière-plan** sans intervention de l’utilisateur. Toutes les requêtes externes
  passent par le même client réseau.
- **Indiquez précisément ce que chaque plateforme prend en charge.** Signalez les fonctions indisponibles
  dans l’interface et dans [docs/COMPATIBILITY.md](docs/COMPATIBILITY.md).
- Utilisez le système de traduction pour **tous les textes de l’interface** et fournissez dès le départ
  les versions russe et anglaise.
- Utilisez `thiserror` dans les bibliothèques, `anyhow` uniquement dans les exécutables et `unwrap()`
  et `expect()` uniquement dans les tests. Justifiez toute nouvelle dépendance dans la PR.
- Rédigez les **commentaires du code et les messages de commit** en anglais. La **documentation destinée
  aux utilisateurs** (README, `docs/` et ce guide) est rédigée en russe. Mettez à jour les traductions
  existantes dans la même PR que l’original. Conservez les noms des outils et des protocoles,
  les commandes et les identifiants du code.

## Ajouter un protocole ou un moteur

L’[ADR-0006](docs/adr/0006-scope-0.9.md) fixe la liste des protocoles et des moteurs de la version 0.9.
Pour proposer un ajout, ouvrez un ticket et répondez aux cinq questions de cet ADR. BYDLO utilise
les moteurs d’origine sans les réécrire ([ADR-0003](docs/adr/0003-engine-delivery.md)) et cite leurs auteurs
dans [THIRD_PARTY_NOTICES.md](THIRD_PARTY_NOTICES.md).

## Étapes à suivre — ticket → branche → PR

> **Nous réécrivons BYDLO 0.9 en Rust** en limitant volontairement le nombre de fonctionnalités.
> Avant de proposer des changements, consultez la [feuille de route](docs/ROADMAP.md)
> et les [décisions d’architecture](docs/adr/README.md). Jusqu’à la sortie de la 0.9.0, nous n’accepterons
> aucune fonctionnalité en dehors du [périmètre de la version 0.9](docs/adr/0006-scope-0.9.md).
> Vous pouvez toutefois présenter votre idée dans un ticket en répondant aux cinq questions de cet ADR.

`main` est la seule branche de développement. Les envois directs sur `main` sont interdits.
Tous les changements passent par une PR. Chaque version correspond à un tag sur `main`.
Après les bêtas publiques `v0.9.0-beta.N`, la version stable `v0.9.0` sortira au terme d’environ une semaine
de tests sans incident critique. Pour la série 0.4.x, seuls les correctifs critiques sont acceptés,
sur la branche `legacy/0.4`. Consultez l’[ADR-0007](docs/adr/0007-git-and-review.md).

1. **Ticket.** Chaque tâche commence par un ticket. Si aucun ne convient, utilisez le modèle pour décrire
   le problème et la solution proposée. Pour les changements importants, discutez d’abord de l’approche dans le ticket.
2. **Branche.** Partez de la dernière révision de `main`. Le nom de la branche doit décrire la tâche
   et inclure le numéro du ticket, par exemple `fix/51-tgwsproxy-pool-liveness` ou `docs/54-contributing`.
3. **Commits.** Rédigez des messages clairs en anglais, à l’impératif, comme `Add subscription traffic parser`
   ou `Fix port conflict check for TgWsProxy`.
4. **Vérifications.** Avant d’ouvrir une PR, exécutez `./scripts/check.sh` (ou `check.ps1`) et vérifiez
   l’absence de conflits avec `main`. Testez les changements d’interface en mode Mock et joignez
   une capture d’écran si nécessaire.
5. **PR.** Ciblez `main`, suivez le modèle et indiquez `Closes #<numéro du ticket>` dans la description.
   Précisez les modifications, les vérifications effectuées et ce qui reste à tester, par exemple le comportement
   sur un réseau réel. Ne cochez que les points vérifiés. Les autres sont tout aussi utiles à la revue.
6. **Revue et fusion.** Les personnes disposant d’un accès en écriture fusionnent la PR après la revue
   et la réussite des contrôles de la CI. Le responsable du projet suit la même liste de vérifications pour
   ses propres PR. Si possible, une deuxième personne examine toute modification du service privilégié,
   du stockage des secrets ou du client réseau. Vous pouvez activer la fusion automatique sur GitHub pour
   que la PR soit fusionnée dès que les contrôles réussissent. Le responsable vérifie manuellement les scénarios
   réseau réels en suivant [docs/TESTING.md](docs/TESTING.md). La réussite des contrôles de la CI ne suffit
   pas à garantir que l’application fonctionne en conditions réelles.

Les journaux, rapports de bug, données de test et descriptions de PR ne doivent contenir aucune donnée sensible.
Cela inclut les clés, les UUID, les mots de passe et les liens vers des serveurs ou des abonnements réels.

## Signaler un bug

Utilisez le modèle « Ошибка ». Indiquez la version ou le commit de BYDLO, le système d’exploitation,
l’architecture, les étapes de reproduction, le résultat attendu et le résultat obtenu. Pour un problème
de connexion, précisez le moteur, le protocole et le mode (proxy local, TUN ou Mock).

Sur ordinateur, reproduisez le problème, puis ouvrez **Settings → Diagnostic report** dans l’interface anglaise.
Relisez le texte avant de le partager. Vous pouvez [copier le rapport](docs/DESKTOP.md#диагностический-отчёт)
dans le formulaire. Sous Android, laissez ce champ vide. Ne publiez jamais de configurations ni de secrets.

## Assistants d’IA

Le fichier [AGENTS.md](AGENTS.md) présente en anglais les règles applicables aux agents d’IA.
Les mêmes exigences de sécurité réseau, de procédure et de documentation s’appliquent.
Les auteurs des commits et des PR restent des personnes. N’ajoutez pas d’IA comme coauteur
et ne laissez pas de signature d’agent.

## Licence

En proposant des modifications, vous acceptez leur diffusion sous la licence du projet
[GPL-3.0-or-later](LICENSE). Tout code tiers doit être sous licence compatible et ses auteurs
doivent être cités dans [THIRD_PARTY_NOTICES.md](THIRD_PARTY_NOTICES.md).
