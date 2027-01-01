import assert from "node:assert/strict";
import { readFileSync, writeFileSync } from "node:fs";
import { join } from "node:path";
import { test } from "node:test";
import { type OpenPage, findChromium, openHtml } from "../../../../packages/sofa/test/browser/chromium.ts";
import { openApp } from "./app-page.ts";

const chrome = findChromium();
const server = `
  window.calls = [];
  window.peak = 0.4;
  window.reply = body => {
    calls.push(body);
    if (body.action === "begin") return { token:42, id:body.id, db:-2, output:"Living room speakers", calibrated:false, delay_ms:120,
      mics:[{id:1,name:"Blue",device:"USB Audio",side:"left",color:"blue",mark:"plain"},
            {id:2,name:"Red",device:null,side:"mono",color:"red",mark:"striped"}] };
    if (body.action === "sample") return { peak, trials:2 };
    if (body.action === "measure") return new Promise(resolve => window.finish = () => resolve({ delay_ms:84 }));
    return null;
  };
`;
async function shown(p: OpenPage, expression: string) {
  for (let tries = 0; tries < 40; tries++) {
    if (await p.js(`!!(${expression})`)) return;
    await new Promise(done => setTimeout(done, 50));
  }
  assert.fail(expression + " " + await p.js("document.body.innerText") + " " + p.complaints.join());
}
const shot = async (p: OpenPage, name: string) => {
  const folder = process.env["TV_PICTURES"];
  if (folder) writeFileSync(join(folder, name + ".png"), await p.picture());
};
const next = ".mg-actions button.main";
test("TV checks peaks, stops calibration, reviews and saves only on confirmation", {skip:!chrome}, async () => {
  const p = await openApp(chrome!);
  try {
    await p.size(1280, 800);
    await p.js(`${server}
      answers.mic_check = async ({request}) => JSON.stringify(await reply(JSON.parse(request)));
      answers.room_settings = JSON.stringify({players:[{id:1, connected:true, name:"Blue", color:"blue", mark:"plain"}],
        defaults:{difficulty:"Medium", manualStart:false, askNewMic:true, voices:1, music:1, vocals:1, between:1}});
      tell("audio-changed", {revision:6, input:{players:[{id:1, name:"Blue", color:"blue", active:true, difficulty:"Medium",
        mic:{deviceId:"USB Audio",side:"Left"}, micOptions:[], inputGainDb:-2,gateDb:-40,mixGain:1,micDelayMs:120,open:true}],
        status:"",calibration:null,inSong:false,canAddPlayer:true},output:{options:[],game:{key:"tv",name:"TV",gain:1},gameName:"TV",latencyMs:0}});
      0`);
    await p.click('[data-view="settings"]');
    await shown(p, 'document.querySelector(".uks-head .white")');
    await p.click('.uks-head .white');
    await shown(p, 'document.querySelector(".mg-verdict.ok")');
    await shot(p, "mic-level");
    await p.js("peak = 1; 0");
    await shown(p, 'document.querySelector(".mg-verdict.bad")');
    assert.equal(await p.js(`document.querySelector("${next}").disabled`), true);
    await p.js("peak = 0.35; 0");
    await p.click(".mg-slider button");
    await shown(p, 'document.querySelector(".mg-verdict.ok")');
    await p.click(next);
    await shot(p, "mic-timing");
    await p.click(next);
    await shown(p, 'document.querySelector(".mg-signal .heard")');
    await p.click(".mg-actions button");
    await p.js("finish(); 0");
    await shown(p, 'document.querySelector(".mg-actions .main")');
    assert.equal(await p.js("calls.some(c=>c.action==='save')"), false);
    await p.click(next);
    await p.js("finish(); 0");
    await shown(p, 'document.querySelector(".mg-result")');
    assert.match(await p.js<string>('document.querySelector(".mic-guide").innerText'), /84 ms/);
    await shot(p, "mic-review");
    await p.click(next);
    assert.deepEqual(await p.js("calls.find(c=>c.action==='save')"), {action:"save",token:42,db:-2.5,measured:true});
    await shown(p, '!document.querySelector(".mic-guide")');
    assert.deepEqual(p.complaints, []);
  } finally { await p.close(); }
});

test("phone settings use the same check, skip keeps the delay, back discards the draft", {skip:!chrome}, async () => {
  const read = (file:string) => readFileSync(join(import.meta.dirname, "../../../../", file), "utf8");
  const part = (file:string) => read("crates/uk-songbook/pages/sofa/" + file);
  const p = await openHtml(chrome!, `<!doctype html><meta charset="utf-8"><style>${part("look.css")}${part("mic-check.css")}</style>
    ${part("icons.html")}${part("pages.html")}${part("people.html")}${part("evening.html")}${part("over.html")}
    ${part("people-sheets.html")}${part("evening-sheets.html")}
    <script>${part("base.js")}\n${part("mic-check.js")}\n${part("room.js")}\n${server}
    function watchCovers(){} function micOf(){}
    T = ${read("languages/en.json")};
    tab = 'roomView'; el('roomView').hidden = false;
    roomSections = [{page:'microphones', rows:[{id:'1.room_mics_calibrate', label:'sofa.room_mics_calibrate',kind:'button'}]}];
    call = async (path, body) => ({ok:true, json:async () => path === '/api/room' ? roomSections : reply(body)});
    openRoom('microphones');
    window.ready = true;
    </script>`);
  try {
    await p.size(390, 800);
    await p.click('[data-key="check"]');
    await shown(p, 'document.querySelector(".mg-verdict.ok")');
    assert.equal(await p.js("document.body.scrollWidth <= innerWidth"), true);
    await shot(p, "mic-phone");
    await p.click(next);
    await p.click(".mg-actions button:nth-child(2)");
    assert.match(await p.js<string>('document.querySelector(".mic-guide").innerText'), /Estimated/);
    await p.js("roomBack(); 0");
    assert.equal(await p.js("calls.some(c=>c.action==='cancel')"), true);
    assert.equal(await p.js("calls.some(c=>c.action==='save')"), false);
    await p.click('[data-key="check"]');
    await shown(p, 'document.querySelector(".mg-verdict.ok")');
    await p.click(next);
    await p.click(".mg-actions button:nth-child(2)");
    await p.click(".mg-actions button:nth-child(2)");
    await shown(p, 'document.querySelector(".mg-verdict.ok")');
    assert.match(await p.js<string>('document.querySelector(".mic-guide").innerText'), /Phone microphone/);
    assert.deepEqual(await p.js("calls.find(c=>c.action==='save')"), {action:"save",token:42,db:-2,measured:false});
    assert.equal(await p.js("calls.filter(c=>c.action==='begin').at(-1).id"), 2);
    assert.deepEqual(p.complaints, []);
  } finally { await p.close(); }
});
