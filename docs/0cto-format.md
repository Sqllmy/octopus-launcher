# Format `.0cto` (Beta)

Plik `.0cto` (zero zamiast litery „o”) to **archiwum ZIP** ze zmienionym rozszerzeniem. Format jest eksperymentalny
(`beta: true`) i może się zmienić; zgodność kontroluje pole `formatVersion`. Launcher obsługuje **eksport** (Ustawienia instancji → „Eksportuj do .0cto”: panel z wyborem folderów i plików oraz szacowanym rozmiarem;
pliki trafiają do `<dane>/exports/`) i **podgląd** archiwów `.zip` / `.0cto` bez rozpakowywania (lista wpisów, manifest, wykrywanie
Zip Slip, ścieżek bezwzględnych, dowiązań symbolicznych i bomb ZIP). Import nie jest jeszcze dostępny.

## Układ archiwum

```
manifest.json
instances/<key>/mods/…
instances/<key>/config/…
instances/<key>/resourcepacks/…  shaderpacks/…  datapacks/…
instances/<key>/options.txt  servers.dat  …
instances/<key>/saves/…           (tylko gdy includesWorlds = true)
```

Eksportowane są: `mods`, `config`, `defaultconfigs`, `resourcepacks`, `shaderpacks`, `datapacks`, `kubejs`, `scripts`,
`options.txt`, `optionsof.txt`, `optionsshaders.txt`, `servers.dat` oraz opcjonalnie `saves`. Logi, crash-reporty,
zrzuty ekranu, konta, sesje, cache i pliki `.part`/`.log`/`.tmp`/`.lock` **nigdy** nie są eksportowane (twarde wykluczenie także
w zagnieżdżonych katalogach). Dowiązania symboliczne są pomijane.

## `manifest.json` (formatVersion 1)

```json
{
  "format": "0cto",
  "formatVersion": 1,
  "beta": true,
  "createdAt": 1766150000,
  "launcher": { "name": "Octopus Launcher", "version": "0.1.1-rc.2" },
  "includesWorlds": false,
  "instances": [
    {
      "key": "i0",
      "name": "Moja paczka",
      "mcVersion": "1.21.1",
      "loader": "fabric",
      "loaderVersion": "0.16.9",
      "color": "#e12525",
      "icon": "sword",
      "java": { "major": 21 },
      "settings": { "ramGb": 6, "ramMinGb": 2, "jvmArgs": "-XX:+UseG1GC", "windowWidth": 1280, "windowHeight": 720, "fullscreen": false },
      "playtimeSecs": 7200,
      "files": [ { "path": "mods/sodium.jar", "size": 1234567, "sha256": "<64 znaki hex>" } ]
    }
  ]
}
```

| Pole | Opis |
|---|---|
| `format` | zawsze `"0cto"` |
| `formatVersion` | liczba całkowita; import odrzuca wersje wyższe od obsługiwanej |
| `beta` | `true` dopóki format nie jest stabilny |
| `createdAt` | czas utworzenia (sekundy unixowe) |
| `launcher` | nazwa i wersja launchera, który utworzył plik |
| `includesWorlds` | czy w archiwum jest `saves/` |
| `instances[].key` | klucz katalogu w archiwum (`instances/<key>/`); nie jest identyfikatorem instancji |
| `instances[].loader` | `vanilla` \| `fabric` \| `forge` \| `neoforge` |
| `instances[].java.major` | główna wersja ręcznie ustawionej Javy lub `null` (dobór automatyczny); ścieżka nie jest zapisywana |
| `instances[].settings` | nadpisania ustawień instancji (`null` = wartość globalna) |
| `instances[].files[]` | ścieżka względem `instances/<key>/` (separator `/`), rozmiar i SHA-256 |

## Wskazówki dla importu

- Odrzucić wpisy z `..`, ścieżkami bezwzględnymi, dowiązaniami i znakami sterującymi (jak `fsutil::safe_join_create`).
- Zweryfikować `size` i `sha256` każdego pliku oraz zastosować limity liczby plików i rozmiaru (jak przy modpackach).
- Nadać instancji nowy `id` (nie jest częścią formatu) i zapytać o nazwę przy kolizji.
- Brakującą Javę (`java.major`) pobrać przez `runtimes::install`, jeśli wersja jest wspierana (8/17/21/25).
- Nieznane pola ignorować – format jest rozszerzalny.
