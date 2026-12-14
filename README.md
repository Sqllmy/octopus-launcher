# Octopus Launcher

Otwartoźródłowy launcher Minecrafta (Java Edition) zbudowany w Tauri v2, Rust i React (TypeScript, Vite).

- Autor: Dominik Koczwara (`Sqllmy`)
- Licencja: GNU GPL-3.0 (patrz plik `LICENSE`)
- Repozytorium: https://github.com/Sqllmy/octopus-launcher

## Funkcje

- Izolowane instancje (osobny katalog na mody, światy i ustawienia) z obsługą Vanilla, Fabric, Forge i NeoForge.
- Wyszukiwarka modów, modpacków, shaderów i paczek zasobów z Modrinth, CurseForge i FTB.
- Zestawy ulubionych (mody, shadery, paczki zasobów) z filtrowaniem po wersji Minecrafta i loaderze.
- Sprawdzanie i aktualizacja modów, per instancja oraz globalnie, przez kolejkę zadań.
- Konta Microsoft i offline, biblioteka skinów z podglądem 3D.
- Motywy interfejsu (jasny, ciemny, neutralny, własne).
- 8 języków (pl, en, de, es, el, tr, pt, ja) jako pliki CSV `key,value` w `custom/locales/`. Pliki można edytować; brakujące klucze są dopisywane przy starcie bez nadpisywania zmian. Dodatkowe pliki `*.csv` są wykrywane jako kolejne języki.

## Pobieranie

Wydania znajdują się w zakładce GitHub Releases. Dostępne są dwa kanały:

- `Release` – wersje `x.x.x`: stabilne wydania.
- `NotR` (Not Release) – wersje `x.x.x-notr.x`: publiczne buildy testowe z nowymi zmianami, bez gwarancji stabilności.

Kanał sprawdzania aktualizacji wybiera się w Ustawieniach.

## Budowanie ze źródeł

Wymagane: Node.js, Rust (stable) oraz zależności systemowe Tauri v2 (https://v2.tauri.app/start/prerequisites/).

```
npm install
npm run tauri dev
npm run tauri build
```

Opcjonalnie klucz API CurseForge wczytywany przy budowaniu z pliku `.env` lub zmiennej środowiskowej `CURSEFORGE_API_KEY` (wzór: `.env.example`). Plik `.env` nie jest wersjonowany.
