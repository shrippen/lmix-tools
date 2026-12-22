# Working rules for this repository

The rules for all shrippen repositories are in `RULES.md` (writing, code, commits, bug
fixes, repository, GUI). It is a synced copy from the rules repository; do not edit it
here. This file holds only what is particular to this repository. A Claude Code session on
the owner's machine has the rules through the global `CLAUDE.md` already and reads
`RULES.md` only for its GUI rule, before work on a user interface.

## GUI (this project)

### lmix tools: Stil der Bedienoberfläche

- Stilwahl in den Einstellungen: **Kante** (Standard: Gruvbox dunkel, bei
  hellem Systemthema das helle Schema „Leinen“), **Kante Light** (abgespeckt:
  nur die Formsprache von Kante, ohne Gruvbox-Farben, auf den Farben des
  Systems), **System** (Rückfall: KDE Plasma / Breeze, folgt dem
  Plasma-Farbschema). Wie das `kind` von `KanteStyle` (`qml/Kante`).
- Fehlt Kante für das gewählte GUI-Toolkit (z. B. egui), wird die Anbindung
  zuerst in Kante gebaut (aus `tokens/palette.json` generiert), nicht in lmix tools.
- Monitore und Bildflächen bleiben in allen Stilen dunkel (Farbbeurteilung).

## Repository (this project)

- CI runs on the GitHub mirror (`.github/workflows/ci.yml`) on every push and reports back
  to Gitea as the commit status `github / test`. The merge waits for that status on the
  PR's latest commit. It runs `scripts/check.sh core` and `scripts/check.sh ui`; run the
  same by hand before a push.
- Until the mirror has Actions and the secret `GITEA_TOKEN`, no status comes; then a clean
  run of both by hand counts, named in the PR.
- The owner also confirms: a PR that changes `packaging/`.
- Everything else: `RULES.md` (Repository) and the skill `pr-review`.
