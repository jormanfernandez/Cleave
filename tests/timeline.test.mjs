import {test} from 'node:test'
import assert from 'node:assert/strict'
import * as T from '../web/timeline.mjs'

function sample(){
  const p=T.project('Demo')
  const a={id:'a',name:'Test',kind:'video',width:2560,height:1440,duration:10,fps:60,
    audio:[{label:'Juego'},{label:'Mic'}]}
  p.assets.push(a)
  const c=T.insert(p,a,0)
  return {a,c,p}
}

test('ReLive creates a linked picture and two independently controllable channels',()=>{
  const {p,c}=sample()
  assert.equal(T.linked(p,c).length,3)
  assert.deepEqual(p.tracks.slice(-2).map(t=>t.name),['Juego','Mic'])
  assert.deepEqual(p.clips.slice(1).map(v=>v.stream),[0,1])
  p.tracks[3].gain=0.5
  assert.equal(p.tracks[2].gain,1)
  T.validate(p)
})
test('split, create a gap, snap, then join without changing source offsets',()=>{
  const {p,c}=sample()
  const right=T.split(p,c,3)
  T.changeTime(p,right,5,'move')
  assert.equal(T.length(p),15)
  assert.equal(right.offset,3)
  assert.equal(T.snap(p,right,3.01,0.1),3)
  assert.throws(()=>T.join(p,c,false))
  T.join(p,c,true)
  assert.equal(T.length(p),10)
  assert.equal(p.clips.length,3)
  T.validate(p)
})
test('individual cut leaves picture and other audio intact',()=>{
  const {p,c}=sample()
  const r=T.split(p,p.clips[1],7,true)
  T.changeTime(p,r,2,'move')
  assert.equal(p.clips.length,4)
  assert.equal(c.duration,10)
  assert.equal(r.start,9)
  assert.equal(T.linked(p,c).length,2)
  T.validate(p)
})
test('a locked linked channel blocks a trim',()=>{
  const {p,c}=sample()
  p.tracks.at(-1).locked=true
  assert.throws(()=>T.changeTime(p,c,1,'in'))
  assert.equal(c.offset,0)
})
test('in point follows source, out point cannot exceed footage',()=>{
  const {p,c}=sample()
  T.changeTime(p,c,1.25,'in')
  assert.equal(c.offset,1.25)
  assert.equal(T.end(c),10)
  T.changeTime(p,c,2,'out')
  assert.throws(()=>T.validate(p))
})
test('overlapping layers use new tracks, same-lane collisions are rejected',()=>{
  const {p,c,a}=sample()
  const other=T.insert(p,a,5)
  assert.notEqual(c.track,other.track)
  T.validate(p)
  other.track=c.track
  assert.throws(()=>T.validate(p))
})
test('portrait, square, manual and original exports use even dimensions',()=>{
  const {p}=sample()
  assert.deepEqual(T.dimensions(p),[2560,1440])
  p.ratio=9/16
  assert.deepEqual(T.dimensions(p,1080),[1080,1920])
  assert.deepEqual(T.dimensions(p,2160),[2160,3840])
  p.ratio=1
  assert.deepEqual(T.dimensions(p,720),[720,720])
  p.ratio=4/5
  assert.deepEqual(T.dimensions(p,1440),[1440,1800])
})
test('images and titles can extend the edit and have independent lengths',()=>{
  const {p}=sample()
  const image={id:'b',kind:'image',audio:[]}
  p.assets.push(image)
  const pic=T.insert(p,image,10)
  T.changeTime(p,pic,2,'out')
  T.insert(p,null,16)
  assert.equal(T.length(p),20)
  T.validate(p)
})
