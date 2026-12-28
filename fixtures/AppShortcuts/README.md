# Translations of the phrases of App Shortcuts

The phrases are the ones of `fixtures/AppIntents/Shortcuts.swift`, and some translations are wrong on
purpose. `scripts/record-app-intents.sh` records what `appshortcutstringsprocessor` of Xcode 27.2
says about each file (`*.json`), and what `xcstringstool` makes from the string catalogue. The tests
compare both with `paron`.
