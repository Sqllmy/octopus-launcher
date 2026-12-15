# Aktualizacje w aplikacji (updater)

Launcher aktualizuje się sam: sprawdza wydanie wybranego kanału na GitHubie, pobiera podpisany instalator
z pliku `latest.json` danego wydania i uruchamia się ponownie. Klucz publiczny jest zapisany w
`src-tauri/tauri.conf.json` (`plugins.updater.pubkey`).

## Klucz podpisu

Podpisy aktualizacji wymagają pary kluczy Tauri. Klucz publiczny jest w repozytorium, a **prywatny nigdy
nie może trafić do repozytorium**. Nową parę wygenerujesz poleceniem:

```bash
npx tauri signer generate -w ~/.tauri/octopus-launcher.key
```

Potem wklej zawartość pliku `.pub` do `plugins.updater.pubkey` i dodaj w GitHubie
(Settings → Secrets and variables → Actions):

| Sekret | Zawartość |
| --- | --- |
| `TAURI_SIGNING_PRIVATE_KEY` | zawartość pliku klucza prywatnego (lub jego ścieżka) |
| `TAURI_SIGNING_PRIVATE_KEY_PASSWORD` | hasło klucza (puste, jeśli klucz go nie ma) |

Zmiana klucza publicznego uniemożliwia aktualizację z już zainstalowanych wersji, które znają stary klucz.

## Wydanie

Workflow `release.yml` po wypchnięciu tagu `v*` buduje instalatory, podpisuje je i dołącza do wydania pliki
`*.sig` oraz `latest.json`. Build kończy się błędem, gdy brakuje `TAURI_SIGNING_PRIVATE_KEY`.
Wydania `-notr*` są oznaczane jako prerelease; launcher wskazuje `latest.json` konkretnego tagu, więc kanał
`notr` działa mimo że GitHub pomija prerelease w `releases/latest`.

Aktualizacja jest możliwa dla instalatora NSIS (Windows) i AppImage (Linux); pakiet `.deb` trzeba zaktualizować
ręcznie (launcher pokaże wtedy przycisk przejścia do strony wydania).
