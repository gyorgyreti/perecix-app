# Perecix

[In English](README.md)

Egyetlen app, amelyből a Perecix-appok telepíthetők és frissíthetők. Megmutatja, mi tehető fel az adott gépre, és
megmondja, hogy a többi miért nem.

| App | Windows (x64) | Mac | Android | Linux, iPhone |
|---|---|---|---|---|
| Perecix Safe | telepít, frissít, eltávolít | telepít, frissít, eltávolít | böngészőben nyitja az APK-t | megmondja, miért nem |
| Perecix Notes | telepít, frissít, eltávolít | telepít, frissít, eltávolít | böngészőben nyitja az APK-t | megmondja, miért nem |
| Perecix Capture | telepít, frissít, eltávolít | telepít, frissít, eltávolít | megmondja, miért nem | ugyanaz |
| Perecix Home | csak ismertető | ugyanaz | ugyanaz | ugyanaz |

## Hogyan működik

- **A lista magától megújul:** a `crates/hub-core/catalog.json` tartja az appok tárolóját, nyilvános kulcsát, szövegeit és
  azt, milyen néven települnek. Be van építve, az újabbat a `catalog` kiadásról veszi át, így új apphoz nem kell új
  Perecix-verzió. Csak akkor fogadja el, ha a Perecix saját kulcsával van aláírva, és magasabb a sorszáma; weboldalról nem
  lehet appot hozzáadni, sem átírni, honnan jöjjön. Azt, hogy maga a Perecix honnan jön, kívülről soha nem veszi át.
- **A legújabb verziót** az app legutóbbi GitHub-kiadásának `latest.json` fájlja adja (a Tauri frissítőjének formátuma).
- **Jó aláírás nélkül semmi nem fut le:** a fájlt az app saját kulcsával, pontosan ahhoz a verzióhoz kell aláírni, és az
  app saját kiadásai közül kell jönnie.
- **Windows:** az app saját NSIS-telepítője fut le csendben, csak ennek a felhasználónak, rendszergazdai jog nélkül.
- **Mac:** a csomagot egy lépésben cseréli, hiba esetén a régit visszateszi. A nyitott appot bezárja, majd újraindítja.
- **Az eltávolítás** soha nem nyúl ahhoz, amit a felhasználó az appban készített.
- **A háttérben figyelést** (indulás a géppel, tálcaikon, értesítés) egyszer kérdezi meg, addig ki van kapcsolva.

## Fejlesztés

Rust és Node.js 22 kell hozzá; a felület Svelte, Tauri 2-ben.

```bash
cd app && npm ci && npm run tauri dev
cargo test --workspace
cd app && npm run build && python ../tests/ui.py     # a felület kitalált háttérrel (playwright kell hozzá)
cargo run -p hub-core --example hub status           # a mag, ablak nélkül
```

A `Build` (GitHub Actions) minden feltöltésnél elkészíti a két telepítőt, és tiszta gépen ki is próbálja: a valódi Safe-et
futás közben frissíti 0.7.0-ról, eltávolítja, újra felteszi, a Notest és a Capture-t telepíti, elindítja és eltávolítja, majd magát a Perecixet is telepíti és megnyitja.

### Új app felvétele

1. Az app tárolója `latest.json`-nal és aláírt fájlokkal ad ki (a `tauri-action` frissítőkulccsal ezt megcsinálja).
2. Bejegyzés a `catalog.json`-ban: `about` (angolul és magyarul), `pubkey`, `targets`, `windows` (az Uninstall kulcsa, az
   exe), `macos` (csomagazonosító, csomagnév), `logo` (a jel rajza, ha a `perecix-logo.js` még nem ismeri). Ha csak újabb
   Perecix tudja kezelni: `needs` (a legkisebb verzió).
3. Emeld eggyel a `serial` értékét, és töltsd fel a `main` ágra. A sikeres `Build` után a `List` aláírja és kiadja a
   listát, a telepített Perecixek a következő kereséskor átveszik.

Készülő app is felvehető: amíg a `pubkey` értéke `null`, „Hamarosan” felirattal látszik.

### Kiadás

1. A pull requestben emeld a verziót a `Cargo.toml`, az `app/package.json` és az `app/src-tauri/tauri.conf.json` fájlban (és
   a két lock fájlban).
2. A `Build` egyszerre építi meg és próbálja ki a telepítőket. Ha zöld, olvaszd be.
3. Told fel a `v<verzió>` címkét a `main` ágon. A `Release` pontosan a kipróbált fájlokat írja alá, ellenőrzi és adja ki.
   Semmi nem épül újra, kivéve, ha közben más is került a `main` ágra. Ha már csak a Mac hiányzik, mert sokáig vár szabad
   gépre, öt perc múlva a Windows kijön, és a Mac fájljai később kerülnek ugyanabba a kiadásba; addig a Maceken nem jelenik
   meg a frissítés.

**Melyik szám nő** (X.Y.Z): az X, ha valami megszokott dolog megszűnik; az Y új funkciónál; a Z javításnál és
szövegváltozásnál. Új app a listában nem igényel új verziót.

**Milyen mély a próba:** az utolsó kiadás óta változott fájlok döntik el (`.github/scope.py`), mert egy Z verzió lehet egy
kijavított szó, de egy kijavított frissítő is:

- csak szöveg, fordítás vagy megjelenés: elkészülnek és ellenőrzöttek a telepítők, lefutnak a tesztek, és a Perecixnek el
  kell indulnia;
- minden más (telepítés, aláírás, az appok listája, frissítő), új X vagy Y, vagy ha nem dönthető el: valódi appokat is
  telepít, frissít és eltávolít.

### Építés a saját Macünkön

A GitHub ingyenes Mac gépei lassúak, és néha egy sincs szabad. A `.github/build-here.sh` a saját Macünkön készíti el a Mac
telepítőjét, lefuttatja a teszteket, és átadja a Buildnek. Commitolj, indítsd el, és amikor kiírja, hogy „push now”, told fel
az ágat, és nyisd meg a pull requestet: a Build elkészíti a többit, megvárja a Mac fájljait, és a GitHub egy tiszta Macjén
kipróbálja őket. A beolvasztás és a kiadás ugyanaz, mint fent. Ha a gép ki van kapcsolva, nincs teendő: a Build mindent maga
készít el, csak lassabban. Ha a script hibázik, a Buildnél a *Re-run all jobs* ugyanezt teszi.

A gépen nincs aláíró kulcs, és semmi olyan nem fut rajta, amit a GitHub indíthatna. **Másvalaki pull requestjén soha ne
indítsd el.** Kell hozzá a `~/.perecix-build` mappában a `rustup` és a `cargo` a Mac mindkét célrendszerével, és egy
bejelentkezett `gh`.

### Építés a saját PC-nken

A `.github/build-here-windows.sh` ugyanez windowsos gépre: elkészíti a windowsos telepítőt, lefuttatja a teszteket, majd
átadja a fájlokat. A Build közben elkészíti a Mac telepítőjét, és egy tiszta gépen kipróbálja a windowsost; a kiadás most is
megjelenhet, mielőtt a Mac elkészül. Commitolj, indítsd el PowerShellből, és ha kiírja, hogy „push now”, told fel az ágat:

```
& "$env:ProgramFiles\Git\bin\bash.exe" .github/build-here-windows.sh
```

A telepítőt a PC-n nem próbálja ki: a próba valódi appokat telepít, frissít és távolít el, amelyeket ott épp használhatnak.
Amit fent az aláíró kulcsról, a mások pull requestjéről és a hibákról írtunk, itt is érvényes. Ugyanazon a tartalmon a két gép
közül csak az egyik dolgozzon.

Kell hozzá a `rustup` és a `cargo`, valamint a `bin` mappában a `jq` és egy bejelentkezett `gh`, mind a `~/.perecix-build`
mappában (vagy abban, amelyet a `PERECIX_BUILD` megad). Magán a gépen a Git, a Node 22 és a Visual Studio C++-eszközei
kellenek.

MIT, lásd [LICENSE](LICENSE).
