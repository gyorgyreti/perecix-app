"""The interface in Chrome over a made-up backend: python tests/ui.py [folder for pictures]
Needs a built app/dist and playwright; nothing is installed on this machine."""
import functools, http.server, json, pathlib, sys, threading
from playwright.sync_api import sync_playwright

ROOT = pathlib.Path(__file__).resolve().parent.parent
OUT = pathlib.Path(sys.argv[1]) if len(sys.argv) > 1 else None

BACKEND = """(() => {
  const o = %s, cbs = {}, listeners = {}; let n = 0; window.calls = [];
  const apps = o.apps, view = () => JSON.parse(JSON.stringify(apps)), wait = ms => new Promise(r => setTimeout(r, ms));
  const emit = (event, payload) => (listeners[event] ?? []).forEach(h => cbs[h]({event, payload, id: 0}));
  window.__TAURI_EVENT_PLUGIN_INTERNALS__ = {unregisterListener() {}};
  window.__TAURI_INTERNALS__ = {transformCallback: f => (cbs[++n] = f, n), unregisterCallback() {}, async invoke(cmd, a) {
    if (cmd === 'plugin:event|listen') { (listeners[a.event] ??= []).push(a.handler); return ++n; }
    calls.push([cmd, a]);
    const app = apps.find(x => x.id === a?.id);
    if (cmd === 'get_settings') return {language: 'auto', theme: 'auto', watch: null, version: '0.1.0', ...o.settings, os: o.os};
    if (cmd === 'apps') return view();
    if (cmd === 'check') { await wait(150); return view(); }
    if (cmd === 'install') {
      for (const percent of [30, 62]) { emit('progress', {id: a.id, percent}); await wait(o.slow ?? 60); }
      if (o.fail) throw o.fail;
      emit('progress', {id: a.id, percent: null}); await wait(o.slow ?? 60);
      app.installed = app.latest; app.update = false; return view();
    }
    if (cmd === 'uninstall') { await wait(60); app.installed = null; return view(); }
  }};
})()"""


LIST = {a["id"]: a for a in json.loads((ROOT / "crates/hub-core/catalog.json").read_text("utf-8"))["apps"]}


def app(id, kind="app", unavailable=None, installed=None, latest=None, update=False, error=None, **listed):
    a = {**LIST.get(id, {}), **listed}
    return dict(id=id, kind=kind, about=a.get("about", {}), targets=a.get("targets", []), logo=a.get("logo"),
                unavailable=unavailable, installed=installed, latest=latest, update=update, error=error)


HOME = app("home", "guide", "guide")
NOTES = app("notes", unavailable="no-release")
FRESH = [app("perecix", "self", installed="0.1.0", error="server"), app("safe", latest="0.7.1"), NOTES, HOME]
OLD = [app("perecix", "self", installed="0.1.0", latest="0.2.0", update=True), app("safe", installed="0.7.0", latest="0.7.1", update=True),
       app("notes", installed="2.0.0", latest="2.1.0", update=True), HOME]
ELSEWHERE = [app("perecix", "self", unavailable="system"), app("safe", unavailable="system"), app("notes", unavailable="system"), HOME]
# Two apps this program has never heard of, from a newer list: one brings its mark, the other does not.
MARK = dict(line="M60 60V140", whole="M60 60V140H140", gap=["M60 140H140"], dot=[140, 140], status=[100, 100])
NEW = [app("safe", latest="0.7.1"), app("books", latest="1.0.0", logo=MARK, about=dict(en="Your books.", hu="A könyveid.")),
       app("bare", unavailable="system", about=dict(en="Only English."), targets=["darwin-aarch64", "android"])]
OFFLINE = [app("safe", installed="0.7.1", error="offline"), NOTES, HOME]


def main():
    handler = functools.partial(http.server.SimpleHTTPRequestHandler, directory=ROOT / "app/dist")
    handler.func.log_message = lambda *a: None
    server = http.server.ThreadingHTTPServer(("127.0.0.1", 0), handler)
    threading.Thread(target=server.serve_forever, daemon=True).start()
    with sync_playwright() as p:
        chrome = p.chromium.launch(channel="chrome")
        errors = []

        def show(apps, os="windows", lang="hu-HU", size=(820, 680), dark=False, **more):
            ctx = chrome.new_context(locale=lang, viewport=dict(width=size[0], height=size[1]), color_scheme="dark" if dark else "light")
            page = ctx.new_page()
            page.on("pageerror", lambda e: errors.append(str(e)))
            page.on("console", lambda c: errors.append(c.text) if c.type in ("error", "warning") and "favicon" not in c.text and "404" not in c.text else None)
            page.add_init_script(BACKEND % json.dumps(dict(apps=apps, os=os, **more)))
            page.goto(f"http://127.0.0.1:{server.server_port}/")
            page.wait_for_function("calls.some(c => c[0] === 'check')")
            page.wait_for_timeout(500)
            assert page.evaluate("document.documentElement.scrollWidth <= innerWidth"), f"wider than the window: {os} {lang} {size}"
            return page

        def shot(page, name):
            if OUT:
                page.screenshot(path=OUT / f"{name}.png")

        def called(page, cmd):
            return [c[1] for c in page.evaluate("calls") if c[0] == cmd]

        # A first start: install Safe, answer the question, open it, remove it.
        page = show(FRESH)
        safe = page.locator("[data-app=safe]")
        shot(page, "01-first-hu")
        assert page.locator("[data-app=notes]").get_by_text("Hamarosan").count() == 1
        assert page.locator("[data-app=notes]").get_by_role("button", name="Telepítés", exact=True).count() == 0
        safe.get_by_role("button", name="Telepítés", exact=True).click()
        safe.get_by_text("Naprakész, 0.7.1").wait_for()
        assert called(page, "install") == [{"id": "safe"}]
        shot(page, "02-installed-hu")
        page.get_by_role("button", name="Igen, szóljatok").click()
        assert called(page, "set_settings")[-1]["watch"] is True and called(page, "set_settings")[-1]["hungarian"] is True
        assert page.get_by_text("Szóljunk, ha").count() == 0
        safe.get_by_role("button", name="Megnyitás").click()
        assert called(page, "launch") == [{"id": "safe"}]
        for button, done in (("Mégse", 0), ("Eltávolítás", 1)):
            safe.get_by_role("button", name="További").click()
            page.get_by_role("menuitem", name="Eltávolítás").click()
            shot(page, "03-remove-hu")
            page.get_by_role("dialog").get_by_role("button", name=button).click()
            page.wait_for_timeout(250)
            assert len(called(page, "uninstall")) == done
        safe.get_by_role("button", name="Telepítés", exact=True).wait_for()

        # Updates, one after the other, in English and dark.
        page = show(OLD, lang="en-US", dark=True, slow=250)
        shot(page, "04-updates-en")
        page.get_by_role("button", name="Update all").click()
        page.wait_for_timeout(350)
        shot(page, "05-updating-en")
        assert page.get_by_text("Waiting…").count() == 1
        page.locator("[data-app=notes]").get_by_text("Up to date, 2.1.0").wait_for()
        assert called(page, "install") == [{"id": "safe"}, {"id": "notes"}]
        page.get_by_role("button", name="Update", exact=True).click()
        page.wait_for_timeout(1000)
        assert called(page, "install")[-1] == {"id": "perecix"}

        # Every error has a text, in both languages.
        source = (ROOT / "crates/hub-core/src/lib.rs").read_text()
        names = [l.strip(" ,") for l in source.split("pub enum Error {")[1].split("}")[0].splitlines() if l.strip() and "//" not in l]
        assert len(names) == 13, names
        for lang in ("hu-HU", "en-US"):
            for name in names:
                key = "".join("-" + c.lower() if c.isupper() else c for c in name).strip("-")
                page = show(FRESH, lang=lang, fail=key, slow=5)
                page.locator("[data-app=safe]").get_by_role("button", name="Telepítés" if lang[0] == "h" else "Install", exact=True).click()
                page.get_by_role("alert").wait_for()
                assert len(page.get_by_role("alert").inner_text()) > 20
                if key == "signature":
                    shot(page, f"06-error-{lang[:2]}")
                page.context.close()

        # Other systems, sizes, pages.
        page = show(ELSEWHERE, os="ios", size=(390, 844)); shot(page, "07-iphone-hu")
        assert page.get_by_text("Erre a rendszerre nincs: iPhone").count() == 2 and page.get_by_text("Szóljunk").count() == 0
        page = show(ELSEWHERE, os="linux", lang="en-US"); shot(page, "08-linux-en")
        page = show([FRESH[1], ELSEWHERE[2], HOME], os="android", size=(390, 844), lang="en-US"); shot(page, "09-android-en")
        assert page.get_by_role("button", name="Download").count() == 1
        page = show([app("safe", unavailable="apple-silicon"), NOTES, HOME], os="macos", size=(380, 640)); shot(page, "10-intel-mac-hu")

        # Apps from a newer list.
        page = show(NEW); shot(page, "11-new-apps-hu")
        books, bare = page.locator("[data-app=books]"), page.locator("[data-app=bare]")
        assert "A könyveid." in books.inner_text() and "Perecix Books" in books.inner_text()
        assert books.locator("perecix-logo").evaluate("e => [e.variant, e.shadowRoot.querySelector('path').getAttribute('d')]") == ["books", MARK["line"]]
        assert bare.locator("perecix-logo").evaluate("e => e.variant") == "mark"
        assert "Only English." in bare.inner_text() and "Apple Siliconos Mac, Android" in bare.inner_text(), bare.inner_text()
        page = show(OFFLINE); shot(page, "11-offline-hu")
        assert page.get_by_text("Nincs kapcsolat, a legújabb").count() == 1
        for lang, guide, settings in (("hu-HU", "Így telepíthető", "Beállítások"), ("en-US", "How to install", "Settings")):
            for size in ((820, 680), (390, 844)):
                page = show(FRESH, lang=lang, size=size)
                page.get_by_role("button", name=guide).click()
                page.wait_for_timeout(150)
                assert page.evaluate("document.documentElement.scrollWidth <= innerWidth")
                if OUT:
                    page.screenshot(path=OUT / f"12-home-{lang[:2]}-{size[0]}.png", full_page=True)
        page.get_by_role("button", name="Back").click()
        page.get_by_role("button", name="Settings").click()
        page.get_by_label("Language").select_option("hu")
        page.get_by_label("Megjelenés").select_option("dark")
        assert page.evaluate("document.documentElement.dataset.theme") == "dark"
        assert called(page, "set_settings")[-1] | {"watch": None} == {"language": "hu", "theme": "dark", "watch": None, "hungarian": True}
        shot(page, "13-settings-hu")
        chrome.close()
        assert not errors, errors
    print("ok")


main()
