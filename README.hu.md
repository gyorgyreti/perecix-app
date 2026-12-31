# Perecix

[In English](README.md)

Egyetlen app, amelyből a Perecix-appok telepíthetők és frissíthetők. Megmutatja, mi tehető fel az adott gépre, és
megmondja, hogy a többi miért nem.

| App | Windows (x64) | Mac | Android | Linux, iPhone |
|---|---|---|---|---|
| Perecix Safe | telepít, frissít, eltávolít | telepít, frissít, eltávolít | böngészőben nyitja az APK-t | megmondja, miért nem |
| Perecix Notes | telepít, frissít, eltávolít | telepít, frissít, eltávolít | böngészőben nyitja az APK-t | megmondja, miért nem |
| Perecix Capture | telepít, frissít, eltávolít | telepít, frissít, eltávolít | megmondja, miért nem | ugyanaz |
| Perecix Scripts | telepít, frissít, eltávolít | telepít, frissít, eltávolít | megmondja, miért nem | ugyanaz |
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
  A rendszergazdaként működő appnál (Scripts) a Windows minden telepítéskor, frissítéskor és eltávolításkor engedélyt kér.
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

Kiadás előtt a GitHub tiszta gépeken kipróbálja a két telepítőt: a valódi Safe-et
futás közben frissíti 0.7.0-ról, eltávolítja, újra felteszi, a Notest, a Capture-t és a Scriptset telepíti, elindítja és eltávolítja, majd magát a Perecixet is telepíti és megnyitja.

### Új app felvétele

1. Az app tárolója `latest.json`-nal és aláírt fájlokkal ad ki (a `tauri-action` frissítőkulccsal ezt megcsinálja).
2. Bejegyzés a `catalog.json`-ban: `about` (angolul és magyarul), `pubkey`, `targets`, `windows` (az Uninstall kulcsa, az
   exe), `macos` (csomagazonosító, csomagnév; csak az kell, amire van változata), `logo` (a jel rajza, ha a `perecix-logo.js` még nem ismeri). Ha csak újabb
   Perecix tudja kezelni: `needs` (a legkisebb verzió).
3. Emeld eggyel a `serial` értékét, és töltsd fel a `main` ágra. Utána indítsd el kézzel a `List` munkafolyamatot a `main`
   ágon, bejelölt *publish* mezővel: aláírja és kiadja a listát, a telepített Perecixek a következő kereséskor átveszik.
   A *publish* nélkül csak főpróba.

Készülő app is felvehető: amíg a `pubkey` értéke `null`, „Hamarosan” felirattal látszik.

### Kiadás

1. A pull requestben emeld a verziót a `Cargo.toml`, az `app/package.json` és az `app/src-tauri/tauri.conf.json` fájlban (és
   a két lock fájlban).
2. Próbáld ki a változást a saját gépeden, majd olvaszd be a `main` ágba. A pull request, a feltöltés és a címke nem indít el
   semmit.
3. A kiadást a [Perecix Deploy](https://github.com/gyorgyreti/perecix-deploy) készíti a `main` ágból. A saját gépeinken elkészítteti és
   kipróbáltatja a telepítőket, a GitHub pedig tiszta gépeken is kipróbálja és aláírja őket. Utána pontosan a kipróbált
   fájlokat adja ki, minden rendszerre egyszerre. Ha egy próba hibázik, semmi nem jelenik meg.

**Melyik szám nő** (X.Y.Z): az X, ha valami megszokott dolog megszűnik; az Y új funkciónál; a Z javításnál és
szövegváltozásnál. Új app a listában nem igényel új verziót.

**Milyen mély a próba:** kiadás előtt minden próba lefut, bármi változott.

### Építés a saját Macünkön

A `.github/build-here.sh` scriptet a saját Macünkön a Deploy indítja: elkészíti a Mac telepítőjét, és lefuttatja a teszteket. Kézzel akkor
hasznos, ha a fájlokat szeretnéd megnézni. Commitolj, majd:

```
.github/build-here.sh --no-hand
```

A gépen nincs aláíró kulcs. A script azt futtatja, ami a commitban van, ezért **másvalaki pull requestjén soha ne indítsd el.**

Kell hozzá a `~/.perecix-build` mappában a `rustup` és a `cargo` a Mac mindkét célrendszerével.

### Építés a saját PC-nken

A `.github/build-here-windows.sh` ugyanez windowsos gépre: elkészíti a windowsos telepítőt, és lefuttatja a teszteket. Kézzel,
PowerShellből:

```
& "$env:ProgramFiles\Git\bin\bash.exe" .github/build-here-windows.sh --no-hand
```

A telepítőt a PC-n nem próbálja ki: a próba valódi appokat telepít, frissít és távolít el, amelyeket ott épp használhatnak.
Amit fent az aláíró kulcsról és a mások pull requestjéről írtunk, itt is érvényes.

Kell hozzá a `rustup` és a `cargo`, valamint a `bin` mappában a `jq`, mind a `~/.perecix-build`
mappában (vagy abban, amelyet a `PERECIX_BUILD` megad). Magán a gépen a Git, a Node 22 és a Visual Studio C++-eszközei
kellenek.

MIT, lásd [LICENSE](LICENSE).
