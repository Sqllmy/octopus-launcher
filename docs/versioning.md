# Wersjonowanie i polityka RC

Octopus Launcher używa [SemVer 2.0](https://semver.org/lang/pl/): `MAJOR.MINOR.PATCH[-prerelease]`.

| Część | Kiedy rośnie | Przykład |
|---|---|---|
| `MAJOR` | zmiany przełomowe / brak zgodności wstecznej | `1.0.0` |
| `MINOR` | nowe funkcje i większe paczki zmian | `0.2.0` |
| `PATCH` | poprawki błędów i drobne łaty do wydanej wersji | `0.2.1`, `0.2.2` |

Numery nie mają zer wiodących (`0.2.01` jest niepoprawne) i zawsze składają się z trzech liczb (`0.2` jest niepoprawne).

## Polityka Release Candidate

- `-rc.N` służy **wyłącznie do stabilizacji `MAJOR` lub `MINOR`**: `0.2.0-rc.1`, `0.2.0-rc.2`, a potem `0.2.0`.
- **`PATCH` wydajemy od razu jako zwykłe wydanie** (`0.2.1`), bez RC.
- Wyjątek: krytyczny hotfix, który trzeba przetestować przed publikacją, może dostać `0.2.1-rc.1` – musi to być wyraźnie
  oznaczone w opisie wydania. Lint (`policy_issues`) zgłasza taki przypadek jako `rcOnPatch`, żeby nie wyszedł przypadkiem.
- Numer RC zawsze po kropce: `rc.2`, nigdy `rc2`.
- Linia rozwojowa nightly używa przyrostka `-nightlyN` (np. `0.1.2-nightly1`); kolejne numery porównywane są liczbowo
  (`nightly2` < `nightly10`).

## Kolejność wersji

```
0.1.1-rc.4  <  0.2.0-rc.1  <  0.2.0-rc.2  <  0.2.0  <  0.2.1  <  0.10.0
0.2.1-rc.1  <  0.2.1            (wyjątek hotfixowy)
0.1.2-nightly1  <  0.1.2-nightly10  <  0.1.2-rc.1  <  0.1.2
```

Zasady porównania: najpierw `MAJOR`, `MINOR`, `PATCH` jako liczby; wersja z przyrostkiem jest **niższa** od tej samej
wersji bez przyrostka; identyfikatory liczbowe porównuje się jako liczby (`rc.2` < `rc.10`), tekstowe leksykograficznie
(`nightly` < `rc`), a identyfikatory liczbowe są niższe od tekstowych.

## Zakazane zapisy

| Zapis | Dlaczego | Poprawnie |
|---|---|---|
| `0.2.0-rc2` | brak kropki – niejednoznaczne dla SemVer (updater tolerancyjnie czyta stare tagi `rcN`, ale nowych nie wolno tworzyć) | `0.2.0-rc.2` |
| `0.2.01`, `0.02.0` | zera wiodące | `0.2.1`, `0.2.0` |
| `0.2`, `1.2.3.4` | nie trzy liczby | `0.2.0` |
| `0.1.1-Stable` | `Stable` to prerelease, który sortuje się poniżej `-rc.*` i wypada ze wszystkich kanałów | `0.1.1` |
| `0.2.1-rc.1` (poza hotfixem) | RC tylko dla `MAJOR`/`MINOR` | `0.2.1` |

## Kanały aktualizacji

| Kanał | Obejmuje |
|---|---|
| `stable` | wydania bez przyrostka |
| `rc` | `stable` + `-rc.N` |
| `nightly` | wszystko, w tym `-nightlyN`, `-notr*`, nieznane przyrostki oraz pełny numer oznaczony na GitHubie jako prerelease |

Kod: `src-tauri/src/launcher_update.rs` (`cmp_versions`, `channel_of`, `policy_issues`), lustro w `src/util.ts`
(`cmpSemver`, `channelOf`, `policyIssues`). Testy: `cargo test --lib launcher_update` i `npm test`.
