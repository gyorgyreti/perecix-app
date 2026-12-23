# Perecix

[In English](README.md)

Egyetlen app, amelyből a Perecix-appok telepíthetők és frissíthetők. Megmutatja, mi tehető fel az adott gépre, és
megmondja, hogy a többi miért nem.

| App | Windows (x64) | Mac | Android | Linux, iPhone |
|---|---|---|---|---|
| Perecix Safe | telepít, frissít, eltávolít | telepít, frissít, eltávolít | böngészőben nyitja az APK-t | megmondja, miért nem |
| Perecix Notes | telepít, frissít, eltávolít | telepít, frissít, eltávolít | böngészőben nyitja az APK-t | megmondja, miért nem |
| Perecix Home | csak ismertető | ugyanaz | ugyanaz | ugyanaz |

## Hogyan működik

- **A lista be van építve:** a `crates/hub-core/catalog.json` tartja az appok tárolóját, nyilvános kulcsát és azt, milyen
  néven települnek. Weboldalról nem lehet appot hozzáadni, sem átírni, honnan jöjjön.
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
futás közben frissíti 0.7.0-ról, eltávolítja, újra felteszi, a Notest telepíti, elindítja és eltávolítja, majd magát a Perecixet is telepíti és megnyitja.

### Új app felvétele

1. Az app tárolója `latest.json`-nal és aláírt fájlokkal ad ki (a `tauri-action` frissítőkulccsal ezt megcsinálja).
2. Bejegyzés a `catalog.json`-ban: `pubkey`, `targets`, `windows` (az Uninstall kulcsa, az exe), `macos` (csomagazonosító, csomagnév).
3. A szövegei az `app/src/lib/messages.ts`-ben (angolul és magyarul), a jele a `perecix-logo.js`-ben.

Készülő app is felvehető: amíg a `pubkey` értéke `null`, „Hamarosan” felirattal látszik.

### Kiadás

Emeld a verziót a `Cargo.toml`, az `app/package.json` és az `app/src-tauri/tauri.conf.json` fájlban, majd töltsd fel a
`v<verzió>` címkét. A telepített példányok csak akkor látják, ha a tároló nyilvános.

MIT, lásd [LICENSE](LICENSE).
