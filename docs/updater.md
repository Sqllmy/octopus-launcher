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
`*.sig` oraz `latest.json`. Wydanie powstaje jako **szkic** i jest publikowane (job `publish`) dopiero po
zbudowaniu wszystkich platform i wygenerowaniu sum kontrolnych. Build kończy się błędem, gdy brakuje `TAURI_SIGNING_PRIVATE_KEY`.
Stabilne wydanie to tag `v0.1.0` (bez przyrostka; „Stable” tylko w nazwie wydania). Każdy tag z przyrostkiem
(`-rc.*`, `-nightly*`, `-notr*`) jest oznaczany jako prerelease; launcher wskazuje `latest.json` konkretnego tagu,
więc kanały z prerelease działają mimo że GitHub pomija je w `releases/latest`.

## Kanały i wybór wersji

| Kanał (`updateChannel`) | Wydania |
|---|---|
| `stable` (domyślny) | tylko pełne wydania (`vX.Y.Z`) |
| `rc` | `-rc.*` oraz Stable |
| `nightly` | `-nightly*`, `-notr*`, `-rc.*` oraz Stable |

Dawne wartości ustawień są migrowane: `release` → `stable`, `notr` (i inne) → `nightly`. Dodatkowe metadane w
wydaniach nie są potrzebne – kanał wynika z tagu.

Ustawienia → Aktualizacje pokazują listę wydań wybranego kanału (do 30, malejąco) ze znacznikami „Najnowsza”,
„Pre-release” i „Zainstalowana”. Instalacja wybranej wersji (komenda `install_launcher_update` z `tag`) wymaga, by tag
należał do listy kanału; starsza wersja oznacza kontrolowany downgrade (ostrzeżenie + potwierdzenie), a updater
akceptuje wtedy każdą wersję różną od bieżącej. Instalacja zajmuje flagę `busy` (jak aktualizacja do najnowszej).
Odpowiedź GitHub Releases jest cache'owana w pamięci przez 5 minut (ręczne odświeżenie najwyżej co 30 s), a przy błędzie
sieci/limicie pokazywana jest ostatnia znana lista.

Aktualizacja jest możliwa dla instalatora NSIS (Windows) i AppImage (Linux); pakiet `.deb` trzeba zaktualizować
ręcznie (launcher pokaże wtedy przycisk przejścia do strony wydania).
