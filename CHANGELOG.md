# Changelog

Format wzorowany na [Keep a Changelog](https://keepachangelog.com/pl/1.1.0/); wersje zgodne z SemVer.

## [0.1.1-rc.2] - 2026-12-19

- Java 25: pobieranie Eclipse Temurin 25 (Ustawienia → Java), wykrywanie i automatyczny dobór dla Minecrafta wymagającego Javy 25.
- Naprawa blokady przycisku „Graj” po zakończeniu kolejki/instalacji (uzgadnianie stanu z backendem, wyścig `game-exit`, odporność kolejki na wyjątki).
- Eksport paczek wraz z ustawieniami do formatu `.0cto` (Beta) – specyfikacja w `docs/0cto-format.md`.

## [0.1.1-rc] - 2026-12-15

- Ekran główny (Start): kontynuacja gry, szybkie dołączanie do serwerów (`servers.dat`) i światów (Quick Play 1.20+), statystyki, przypięte instancje.
- Kanały aktualizacji Stable / RC / Nightly oraz wybór konkretnej wersji z GitHub Releases (z kontrolowanym downgrade).
- Eksperymentalne: przełącznik OctoHub zastępujący przeglądarkę treści (Ustawienia → Eksperymentalne).

## [0.1.0] "Stable" - 2026-12-15

Pierwsze stabilne wydanie Octopus Launchera.

### Dodano
- Logowanie wyłącznie kontem Microsoft (OAuth2 + PKCE w domyślnej przeglądarce, lokalny callback na `127.0.0.1`)
  z weryfikacją licencji Minecraft Java (`entitlements/mcstore`) i obsługą wielu kont.
- Samoaktualizacja w aplikacji (pobieranie podpisanych wydań z GitHuba, postęp, restart), baner aktualizacji
  i przełącznik automatycznego sprawdzania.
- Ekran powitalny (intro) zapisywany w ustawieniach; wymagany od `0.1.0-nightly-11` (w dev: przycisk w Ustawieniach,
  w dowolnej kompilacji: `OCTOPUS_FORCE_INTRO=1`).
- OctoHub: wspólne wyszukiwanie w Modrinth, CurseForge i FTB, siatka 4 kolumn, bogatsze karty i widok projektu.
- Motyw „Ciepły jasny”, cienkie paski przewijania, widoki Konta i Skiny, instancje typu master-detail.
- Pamięciowy cache sesji Minecrafta (do 24 h): gra uruchomi się mimo chwilowej awarii sieci lub autoryzacji.
- Wczesne sprawdzanie wolnego miejsca przed dużymi pobraniami (paczki, instalatory, Java).

### Zmieniono
- Wersja stabilna to `0.1.0` (tag `v0.1.0`); „Stable” jest nazwą wydania i etykietą w interfejsie.
- Błędy odświeżania tokenu Microsoft są rozróżniane: wygasła sesja (`invalid_grant`) vs. błąd sieci, limit zapytań
  lub awaria serwera.
- Wykrywanie Javy ma limit czasu 10 s na proces, więc zawieszona Java nie blokuje listy.
- Potok wydania: szkic publikowany dopiero po zbudowaniu wszystkich platform, krok `cargo test --lib` i build frontendu.

### Naprawiono
- Otwieranie linków (m.in. logowania Microsoft) na Windows uruchamiało Eksplorator plików zamiast przeglądarki.
- Filtry wersji i loadera w OctoHub i przeglądarce treści są teraz twarde, także dla modpacków.
- Przewijanie kółkiem w całej aplikacji oraz kontrast przycisków i układ banera w jasnych motywach.
- Flaga zajętości (`busy`) nie zostaje na stałe po panice zadania startu gry i jest zajmowana przy aktualizacji launchera.

### Bezpieczeństwo
- Konta offline usunięte; tokeny w magazynie systemowym, redakcja sekretów w logach, walidacja ścieżek i archiwów,
  limity i sumy kontrolne pobierań, blokada SSRF, aktualizacje podpisane kluczem Tauri.

### Znane ograniczenia
- Domyślny identyfikator klienta Azure należy do cudzej aplikacji; przed szeroką dystrybucją zarejestruj własną.
- Pakiet `.deb` nie aktualizuje się automatycznie (Windows NSIS i Linux AppImage tak).
