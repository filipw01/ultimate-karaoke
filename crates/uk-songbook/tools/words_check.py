#!/usr/bin/env python3
"""The page's words when those of a picked language do not come, in a real browser, for phones of both languages.

    words_check.py <address of a private songbook>

The phone asks for one language and the other one was picked in the page: the question for its words fails, is refused, or
gets an answer that is something else. The words of the phone's own language stay, no text is empty or a key, and the page
names the language it shows. Then the words come, and later fail to come again. Exit code 2: no browser here.
"""
import sys
sys.dont_write_bytecode = True
from sofa_check import Browser, browser

import tempfile

NAMES = {"en": "English", "pl": "Polski"}
FAULTS = {
    "no answer": "Promise.reject(new TypeError('lost'))",
    "refused": "Promise.resolve(new Response('{}', { status:500 }))",
    "refused with words": "Promise.resolve(new Response('{\"lang\":\"xx\",\"texts\":{\"sofa.queue\":\"?\"},\"languages\":[]}', { status:500 }))",
    "another page": "Promise.resolve(new Response('<html>Sign in</html>'))",
    "nothing in it": "Promise.resolve(new Response('{}'))",
}
READY = "typeof library !== 'undefined' && library !== null && document.querySelectorAll('#songs .song').length > 0"
# Elements that should have words and have none, and every text that is a key
WRONG = r"""(() => {
  const wrong = [], key = /\b(sofa|difficulty|library|queue|transport)\.[a-z]\w*/;
  for (const one of document.querySelectorAll('[data-t]')) if (!one.textContent.trim()) wrong.push('empty: ' + one.dataset.t);
  for (const one of document.querySelectorAll('[data-tp]')) if (!one.placeholder) wrong.push('empty: ' + one.dataset.tp);
  for (const one of document.querySelectorAll('[data-ta]')) if (!one.getAttribute('aria-label')) wrong.push('empty: ' + one.dataset.ta);
  for (const one of document.body.querySelectorAll('*:not(script)')) {
    const own = [...one.childNodes].filter(node => node.nodeType === 3).map(node => node.data);
    for (const text of [...own, one.placeholder, one.getAttribute('aria-label')]) if (key.test(text || '')) wrong.push(text);
  }
  return wrong;
})()"""


def shows(page, lang, when):
    found = page.js("[document.documentElement.lang, el('langPick').value, el('langName').textContent, t('sofa.queue')]")
    queue = {"en": "Queue", "pl": "Kolejka"}[lang]
    assert found == [lang, lang, NAMES[lang], queue], f"{when}: {found}"
    wrong = page.js(WRONG)
    assert not wrong, f"{when}: {wrong[:10]}"


def phone(page, base, own, other):
    page.send("Network.enable")
    page.send("Network.setExtraHTTPHeaders", {"headers": {"Accept-Language": own}})
    page.send("Page.navigate", {"url": base + "/"})
    page.until("the page", "typeof state !== 'undefined' && !!state")
    page.js(f"""fetch('/api/singers', {{ method:'POST', headers:{{ 'Content-Type':'application/json' }},
        body:JSON.stringify({{ action:'join', client, name:'Phone {own}' }}) }}).then(answer => answer.ok)""")
    page.js(f"localStorage.setItem('sofa_lang', '{other}')")
    for name, fault in FAULTS.items():
        script = page.send("Page.addScriptToEvaluateOnNewDocument", {"source": f"""
            window.textsAsked = 0;
            {{ const real = window.fetch;
              window.fetch = (url, how) => String(url).includes('/api/texts') && !window.wordsCome
                ? (window.textsAsked++, {fault}) : real(url, how); }}"""})["identifier"]
        page.send("Page.navigate", {"url": base + "/"})
        page.until("the songs", "window.textsAsked === 1 && " + READY)
        shows(page, own, f"{own}, opened, {name}")
        page.send("Page.removeScriptToEvaluateOnNewDocument", {"identifier": script})
    # Picked in the page: it fails, it comes, and then the first one again without a question
    page.js(f"pickLanguage('{other}')")
    shows(page, own, f"{own}, picked, {name}")
    page.js("window.wordsCome = true")
    page.js(f"pickLanguage('{other}')")
    shows(page, other, f"{own}, the words came")
    page.js("window.wordsCome = false")
    page.js(f"pickLanguage('{own}')")
    shows(page, own, f"{own}, back")
    print(f"{own}: its words stay while {other} does not come", flush=True)


def main():
    program = browser()
    if not program:
        print("no headless browser here: set SOFA_BROWSER", file=sys.stderr)
        return 2
    for own, other in (("en", "pl"), ("pl", "en")):
        with tempfile.TemporaryDirectory(ignore_cleanup_errors=True) as profile:
            page = Browser(program, profile)
            try:
                page.open_page()
                phone(page, sys.argv[1].rstrip("/"), own, other)
            finally:
                page.close()
    return 0


if __name__ == "__main__":
    sys.exit(main())
