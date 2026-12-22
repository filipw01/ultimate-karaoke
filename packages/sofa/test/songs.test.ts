import { assignments } from '../src/library/singers.ts';
import type { Entry } from '../src/library/host.ts';
import type { Translate } from '../src/texts.ts';
import { test } from 'node:test';
import assert from 'node:assert/strict';
import { sortedBy, columns } from '../src/library/host.ts';
import { NO_FILTERS, sourceIdsOf } from '../src/library/filters.ts';
import { moved, rowOfSlot, scrollToShow } from '../src/library/window.ts';
import { swapped, toggled, withVoice } from '../src/library/singers.ts';

test('title and all fifteen settings columns; plays and ratings best first, a second click turns it round', () => {
  assert.equal(columns.length,16);
  const q = { ...NO_FILTERS, sortBy:'Title', searchIn:'All', descending:false } as const;
  assert.equal(sortedBy(q,'Title').descending,true);
  for (const best of ['Plays','Ratings','Liked','Accuracy'] as const) {
    assert.equal(sortedBy(q,best).descending,true);
    assert.equal(sortedBy({ ...q, ...sortedBy(q,best) },best).descending,false);
  }
  assert.equal(sortedBy(q,'Year').descending,false);
});
test('all folders excludes remote sources', () => {
  const local = {id:'usb',label:'USB',path:'/usb',available:true,enabled:true};
  assert.deepEqual(sourceIdsOf('local',[local,{...local,id:'usdb',path:null}]),['usb']);
});
test('the last row stays reachable in a recycled table', () => {
  assert.equal(moved(0,Infinity,420),419);
  assert.equal(rowOfSlot(19,410,20),419);
  assert.equal(scrollToShow(419,0,500,40),420*43-460);
});
test('everyone, swapping duet voices and keeping the last singer', () => {
  assert.deepEqual(toggled([1],[1,2],2),[]);
  const v={voice1:[1],voice2:[]};
  assert.deepEqual(withVoice(v,1,undefined),v);
  assert.deepEqual(swapped(v),{voice1:[],voice2:[1]});
});

test('duet parts keep descriptions and fill in each missing name independently', () => {
  const t: Translate = (_, n) => 'Głos '+n;
  const player = () => 'Anna';
  const entry: Entry = { id:1, song:{id:'x',title:'',artist:'',isDuet:true,voiceNames:['Freddie Mercury',' ']},
    singers:[{playerId:1,voice:-1}] };
  assert.deepEqual(assignments(entry,player,t),['Anna: Freddie Mercury / Głos 2']);
  entry.named = [{who:{name:'Ola'},voice:1}];
  assert.deepEqual(assignments(entry,player,t),['Ola: Głos 2']);
  entry.song.isDuet = false;
  assert.deepEqual(assignments(entry,player,t),['Ola']);
});
