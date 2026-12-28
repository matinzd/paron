# Translations of the phrases of App Shortcuts

The phrases are the ones of `fixtures/AppIntents/Shortcuts.swift`, with one more that is wrong and one
that two App Shortcuts have. Some translations are wrong on purpose too. `scripts/record-app-intents.sh`
makes the description with these phrases (`extract.actionsdata`). It records what
`appshortcutstringsprocessor` of Xcode 27.2 says about each file (`*.json`), and what `xcstringstool`
makes from the string catalogue. The tests compare both with `paron`.
