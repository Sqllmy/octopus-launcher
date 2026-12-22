# Changelog

Format wzorowany na [Keep a Changelog](https://keepachangelog.com/pl/1.1.0/); wersje zgodne z SemVer.

## [0.1.2-nightly1] - 2026-12-20

Pierwszy nightly z linii 0.1.2 (kanał Nightly; SemVer: wyżej niż `0.1.1`, niżej niż `0.1.2`).

- Głowa gracza: nowy, deterministyczny renderer na canvasie 2D z prawdziwej tekstury skina (twarz 8×8 z (8, 8) + nakładka 8×8 z (40, 8) z zachowaniem przezroczystości, skiny HD i stare 64×32). Klucz cache = UUID + hash skina. Koniec z CSS 3D (artefakty i widok tyłu głowy w AppImage/WebKitGTK); `image-rendering: pixelated`.
- Ekran główny: przeprojektowany – 6 kafelków KPI (czas gry ze średnią, instancje wg loaderów, mody, dysk, zainstalowane Javy, RAM/CPU), karta „Stan” (Java dla ostatniej instancji, miejsce na dysku, RAM), podział czasu gry wg loadera i ranking instancji, jedna karta „Najnowsze” (Aktualności / Dziennik zmian) zamiast dwóch osobnych.
- Skala interfejsu: szybkie kroki co 25% (50–200%) oraz suwak 50–200% z krokiem 1% (podgląd na żywo, zapis jak dotąd).
- Przełączniki: wszystkie pola wyboru (w tym ustawienia gry) mają wygląd przełącznika-pigułki z „Funkcji”; natywne checkboxy, więc pełna obsługa klawiatury.
- Java: akcja „Pełny pakiet” instaluje Java 8, 16, 17, 21 i 25 naraz (statusy per wersja, SHA-256, bezpieczne rozpakowanie). Błąd którejkolwiek wersji wycofuje te dodane w danym przebiegu; pojedyncza instalacja zachowuje poprzednią wersję do czasu sukcesu.
- Argumenty JVM: katalog flag z opisem, kompromisem pamięć/wydajność i zakresem wersji Javy (GC, strojenie, pamięć, inne); surowe pole nadal edytowalne, z ostrzeżeniami o konfliktach (wiele GC, `-Xmx`/`-Xms`, sprzeczne `+/-`, duplikaty).
- Domyślna rozdzielczość okna gry: na ekranach większych niż 2560×1440 pierwsze uruchomienie ustawia 1600×900 (jednorazowo, własne wartości są respektowane).
- Pasek boczny: domyślnie po prawej stronie (dla nowych konfiguracji; zapisane ustawienie użytkownika zostaje).
- Kanały aktualizacji: jedna funkcja `channel_of` klasyfikuje wydania (`stable` / `rc` / `nightly`); numerowane przyrostki (`nightly2` < `nightly10`, `rc2` ≡ `rc.2`) porównywane liczbowo, także w UI (`cmpSemver`). Pełny numer oznaczony jako prerelease i nieznane przyrostki trafiają do Nightly, nie znikają ze wszystkich kanałów. „O programie” pokazuje kanał zainstalowanej wersji oraz kanał używany do aktualizacji. Nowe testy (Rust i Node).
- OctoHub/FTB: wyszukiwanie FTB filtruje teraz po wersji MC i loaderze (na podstawie celów wersji paczki, z cache w pamięci) zamiast być pomijane; zmiana typu na inny niż Modpacki wraca do „Wszystkich źródeł”, wybór FTB/CurseForge czyści kategorie, a chipy statusu podają przyczynę pominięcia.
- Funkcje (domyślnie wyłączone): testowe przyciski Ko-fi i Patreon w pasku bocznym (w jednym rzędzie, płynne rozszerzanie/zwężanie przy najechaniu, respektuje `data-anim`; bez linków i bez zapytań sieciowych) oraz eksperymentalna zakładka „Znajomi” (pusty szkielet wczesnej alfy).
- OctoHub: przycisk „Paczka serwerowa” przy wersji projektu – tylko gdy źródło ją udostępnia (CurseForge `serverPackFileId`, dodatkowy plik `*server*.zip/.mrpack` w wersji Modrinth, instalator serwera FTB dla Windows/Linux). Pobieranie przez kolejkę z paskiem postępu do `<dane>/exports/server-packs/`, plik `.part`, weryfikacja rozmiaru i SHA-1 (gdy API je podaje); adres wyznacza backend.
- Eksport `.0cto`: panel z wyborem instancji i elementów (`mods`, `config`, `resourcepacks`, `shaderpacks`, `datapacks`, `options.txt`, `servers.dat`, opcjonalnie `saves` …) z szacowanym rozmiarem; twarde wykluczenia (logi, konta, sesje, cache, `.part`) także w zagnieżdżonych katalogach. Nowa karta „Otwórz archiwum”: podgląd `.zip` / `.0cto` bez rozpakowywania, manifest, ochrona przed Zip Slip, ścieżkami bezwzględnymi, dowiązaniami i Zip Bomb.
- Wersjonowanie: `docs/versioning.md` (SemVer, polityka `-rc.N` tylko dla MAJOR/MINOR), parser odrzuca zera wiodące i wersje inne niż trzy liczby, lint `policy_issues` / `policyIssues` (`rcNoDot`, `rcOnPatch`, `leadingZero`), testy łańcucha `0.1.1-rc.4 < 0.2.0-rc.1 < 0.2.0 < 0.2.1`. Numer wydania bez zmian.
- Wersja `0.1.2-nightly1` w plikach projektu; test porządku SemVer i kanałów aktualizacji.

## [0.1.1] - 2026-12-23

Pierwsze wydanie Stable z linii 0.1.1 (w interfejsie widoczne jako „0.1.1 Stable”). Zawiera całość zmian z rc.1–rc.7 oraz poprawki z audytu bezpieczeństwa:

- Prywatność: sanityzacja (`sanitize`) maskuje teraz nick gracza (`Setting user:`) i skrócony zapis IPv6 (np. `2001:db8::1`); testy regresji.
- Udostępnianie logów (`mclo.gs`): podgląd i wysyłka stosują dodatkowo maskowanie UUID, adresów IP i e-maili – to, co widać w podglądzie, jest dokładnie tym, co zostaje wysłane (nadal po jawnym potwierdzeniu).
- `options.txt`: zapis globalnych ustawień gry przez `write_atomic` (losowy plik tymczasowy, `create_new`) zamiast stałej nazwy pliku tymczasowego.
- Wersjonowanie: numer wydania `0.1.1` (bez przyrostka), dzięki czemu kanał Stable i aktualizator Tauri porównują wersje poprawnie względem `0.1.1-rc.*`.

## [0.1.1-rc.7] - 2026-12-22

Ostatni kandydat do wydania przed audytem pre-Stable.

- Funkcje: osobna pozycja nawigacji usunięta – sekcja **Funkcje** jest teraz w Ustawieniach (roadmapa, animowane tła, funkcje eksperymentalne i dawny instalator OctoHub, ponowna konfiguracja pierwszego uruchomienia). Bez zdublowanych przełączników.
- Pasek boczny: „Dziennik zmian” ukryty (treść zostaje w Aktualnościach); nowe grupy: Gra (Start, Profile, Przeglądarka/OctoHub), Zrzuty i logi (Zrzuty, Logi, Konsola), Aktualności (Aktualności, Roadmapa), Aplikacja (Ustawienia, O programie).
- Nowe ustawienie położenia paska bocznego (`sidebarSide`): lewa (domyślnie) lub prawa strona, także w trybie zwiniętym.

## [0.1.1-rc.6] - 2026-12-21

- Motywy: `neon` przemianowany na **Edgerunner** (stare ustawienia i pliki motywów są migrowane automatycznie). Naprawiono znikające tła motywów – `#root` i `.app-frame` nie zakrywają już warstw tła, a okno zachowuje nieprzezroczystą podstawę (`html`/`body`).
- Animowane tła tylko dla motywów specjalnych (Edgerunner: przesuwająca się siatka i przebieg skanera, Polandia: połysk i unoszące się godło, plus dotychczasowe Santa/Kaukaz/Alpy/Morza/Alaska); z motywów standardowych tło ma wyłącznie Mont-Blanc (statyczne). Tylko `transform`/`opacity`; animacje są wstrzymywane bez fokusu okna i podczas gry, wyłączane przez `prefers-reduced-motion` oraz opcję „Animowane tła motywów”.
- Nowe okno **Funkcje** (pozycja w nawigacji): roadmapa w menu, animowane tła, funkcje eksperymentalne (dawny instalator, eksport `.0cto`, grupowanie wersji paczek) i ponowne uruchomienie kreatora pierwszej konfiguracji – przeniesione z Ustawień.
- Eksperymentalna analiza komputera (`hardware.rs`): CPU, RAM, GPU i VRAM (best effort; Linux: `lspci`/sysfs/`nvidia-smi`, Windows: CIM, macOS: `system_profiler`) → nienarzucone zalecenie `renderDistance`, `fov`, `maxFps`, głośności i `guiScale`. Przycisk wpisuje wartości do globalnych ustawień gry, ale nie włącza „stosuj przy starcie” i nie zmienia `options.txt`.
- Usunięto eksperymentalną nakładkę w grze (okno, skrót globalny, ustawienia, wtyczka `global-shortcut`, śledzenie okna gry). Panel obciążenia w konsoli został.
- Start: baner aktualizacji na górze widoku, gdy w wybranym kanale (Stable lub RC) jest nowe wydanie.
- Diagnostyka: „Zgłoś na GitHubie” otwiera `issues/new` z tytułem i zanonimizowanym podsumowaniem (bez tokenów); opcjonalnie, po jawnym potwierdzeniu i podglądzie, dołącza link do logu na mclo.gs. Domyślnie analiza pozostaje lokalna.
- Przewijanie i układ: elementy kolumn przewijanych nie kurczą się już (koniec nachodzenia i obcinania kart), `min-height: 0` w kontenerach widoków, `overscroll-behavior`. Aktualności: równe karty w siatce, bez ucinania tekstu.
- Start: pasek aktywnej instancji zawija się i nie ucina przycisków (edycja, folder, Graj) ani znaczników.
- Okno główne: jawne, nieprzezroczyste tło (`transparent: false`, `backgroundColor`) oraz tło `html`/`#root` – brak prześwitów na Wayland/Linux.
- Zrzuty ekranu: po najechaniu obraz jest delikatnie rozmywany, a przyciski akcji pozostają ostre.
- Roadmapa ukryta w menu bocznym domyślnie; przełącznik w Ustawienia → Ogólne (`showRoadmap`).
- OctoHub jest domyślnym instalatorem (bez znacznika Beta i bez wymogu włączenia); dawną przeglądarkę treści przywraca eksperymentalna opcja „Dawny instalator treści” (`experimentalLegacyInstaller`).
- Zrzuty ekranu i Logi to osobne pozycje nawigacji z własnymi widokami.
- Logi: przycisk „Analizuj” uruchamia lokalną diagnostykę (`log_analyzer`) oglądanego logu, pokazuje podsumowanie błędów/ostrzeżeń z winowajcami i skok do odpowiedniej linii.

## [0.1.1-rc.5] - 2026-12-20

- Diagnostyka offline (`log_analyzer.rs`): analiza `latest.log`, najnowszego raportu z `crash-reports/` i `hs_err_pid*.log` z odczytem zainstalowanych modów (`fabric.mod.json`, `mods.toml`, `neoforge.mods.toml`). Kategorie: brakujący/przestarzały mod, Java (m.in. `UnsupportedClassVersionError` → wymagana Java 17/21/25), awaria moda, grafika, pamięć. Panel „Diagnostyka” w przeglądzie profilu, testy jednostkowe dla każdej kategorii.
- Bezpieczna naprawa modów (`mod_repair.rs`): wyszukiwanie tylko dokładnego `mod_id` na Modrinth/CurseForge dla wersji MC i loadera profilu, filtr po wymaganym zakresie wersji, jawne potwierdzenie `stara → nowa`, weryfikacja `mod_id` w pobranym JAR-ze, kopia starego pliku w `mods-backup/`, zmiana jednego pliku. Bez pewnego dopasowania – link do ręcznego wyszukania.
- „Ask AI (Beta)”: kopiuje do schowka krótki, zanonimizowany prompt (wersje, RAM, wykryte problemy, ≤50 linii logu; ścieżki użytkownika, tokeny, UUID, IP i e-maile są usuwane). Nic nie jest wysyłane przez launcher.
- Zalecenie RAM (`ram_advice.rs`) w ustawieniach profilu: 6 GB (min. 4) dla lekkich, 6–8 GB średnich, 8–10 GB dużych/z shaderami, 10–12 GB bardzo dużych paczek; ograniczane pamięcią systemu, z ostrzeżeniem o pauzach GC powyżej 12 GB.
- Globalne ustawienia gry (`game_options.rs`, Ustawienia → Ustawienia gry): `renderDistance`, `fov` (konwersja `(fov − 70) / 40`), głośność główna i muzyki, `maxFps`, pełny ekran, `guiScale`. Modyfikowane są tylko zaznaczone klucze `options.txt` (reszta pliku, opcje modów i skróty bez zmian), zapis atomowy; stosowanie przy starcie (opcjonalnie) lub przyciskiem „Zastosuj ustawienia globalne”.

## [0.1.1-rc.4] - 2026-12-21

- Funkcje eksperymentalne: ujednolicony układ (opis po lewej, przełącznik po prawej) oraz nowa opcja „Grupuj wersje paczek” (`experimentalPackGrouping`, domyślnie włączona).
- Java 16 (Minecraft 1.17 / 1.17.1): pobieranie Temurin 16 (JDK – brak JRE), automatyczny dobór; priorytet ręcznej ścieżki bez zmian.
- Zakładka „O programie” przeniesiona na sam dół nawigacji.
- Naprawa grupowania wersji paczek: wspólny klucz rodziny (`src/grouping.ts`, testy: `npm test`) i scalanie wersji rozproszonych po sekcjach (np. UNGROUPED + grupa).
- Motyw Santa: czapeczki na przyciskach akcji i bałwanek w rogu (CSS/SVG, bez blokowania kliknięć).
- Screenshoty: akcje (kopiuj, podgląd, zmiana nazwy, usuń) w panelu na środku obrazu po najechaniu/fokusie, z rozmyciem tła.
- Motywy: usunięto „Light” (zostaje Warm Light), „Dark” zastąpiono „High Contrast”; nowy motyw „Kaukaz” (góry i mgła w tle). Stare identyfikatory migrują automatycznie (`dark` → `contrast`, `light`/`warm-light`/`warm_light` → `warm`, także w motywach własnych). Domyślny motyw nowych instalacji: Neutral.
- Wybór języka: panel z flagami zamiast listy `<select>` (klawiatura, zamknięcie klikiem poza panelem, ikona globu dla języków własnych).
- Panel obciążenia podczas gry (CPU, RAM, czas sesji; GPU „brak danych”, gdy system nie udostępnia odczytu) w konsoli.
- Nakładka w grze **(Beta)**: małe okno z metrykami przełączane skrótem `Ctrl+Shift+F9` (Ustawienia → Eksperymentalne, domyślnie wyłączona); okno i skrót są sprzątane po wyjściu z gry.
- Nakładka (Beta): prawdziwie półprzezroczysty HUD (przezroczyste okno + rozmycie, bez teł motywów – w Kaukazie bez gór), suwak przezroczystości, kotwiczenie do narożnika okna gry oraz tryb „dopasuj do okna” z rozmiarem `szer.×wys.` (Windows i Linux/X11; gdzie indziej – fallback do monitora i „brak danych”). Poprawiony kontrast etykiet i odznaki BETA na jasnych motywach.
- Nowe motywy: Mont-Blanc (jasny), Polandia, Alps, Seas i Alaska (dekoracje CSS/SVG pod modalami, wyłączone w oknie nakładki). Usunięto etykietę „Archive” przy starych logach.
- Motywy podzielone na „Standardowe” i „Specjalne” (Super-Neon, Santa, Kaukaz, Polandia, Alpy, Morza, Alaska) z mini-podglądami tła w kafelkach oraz unikalnymi, subtelnymi tłami (CSS/SVG, `pointer-events: none`, pod modalami, wyłączone w nakładce).
- Nowe motywy: Super-Neon (Cyberpunk) i Santa (świąteczny, dekoracje wyłącznie w CSS).

## [0.1.1-rc.3] - 2026-12-20

- Ustawienia → Eksperymentalne: przełącznik eksportu `.0cto` (domyślnie włączony); po wyłączeniu przycisk jest ukryty, a komenda w backendzie odrzuca eksport.
- Usunięto opcję „zachowanie launchera po starcie gry”: launcher zawsze działa w tle (stare ustawienia ładują się bez błędu).
- Konsola jest czyszczona przy każdym uruchomieniu gry – zawiera tylko logi bieżącej sesji.
- Kolejka zadań: tryb kolejności w ustawieniach (w kolejności dodania / najnowsze pierwsze) oraz przesuwanie oczekujących zadań strzałkami; zmiana kolejności nie blokuje przycisku „Graj”.
- Głowa gracza: poprawne proporcje dla skinów 64×32/HD, dokładniejsza warstwa „hat”, ostre skalowanie, walidacja tekstury z awatarem-literą jako fallbackiem.
- Skala interfejsu: automatyczna wg rozdzielczości monitora oraz ręczna 50–200% co 25% (zoom webview), poprawki stałych wysokości.
- Lista instancji: wiele wersji tej samej paczki grupuje się w jeden wpis z listą wersji.
- Siatki: screenshoty 1→5 kolumn, aktualności 1→2 kolumny.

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
