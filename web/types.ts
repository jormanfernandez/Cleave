export type Kind = 'video' | 'audio' | 'text'
export interface Asset {
  id: string
  name: string
  path: string
  kind: 'image' | 'video' | 'audio'
  width: number
  height: number
  codec: string
  bitrate: number
  fps: number
  duration: number
  audio: { codec: string; label: string; bitrate: number }[]
  bytes: number
  hdr: boolean
}
export interface Track {
  id: string
  kind: Kind
  name: string
  autoName?: boolean
  gain: number
  muted: boolean
  locked: boolean
}
export interface Transition {
  kind: 'fade' | 'white' | 'slide' | 'wipe'
  seconds: number
}
export interface Clip {
  id: string
  agentKey?: string
  group: string
  track: string
  asset: string
  stream: number
  start: number
  offset: number
  duration: number
  transitionIn?: Transition
  transitionOut?: Transition
  x: number
  y: number
  zoom: number
  stretchX?: number
  stretchY?: number
  fit: 'contain' | 'cover'
  crop: number[]
  filter: string
  blur: number
  gain: number
  text: string
  size: number
  color: string
  box: boolean
}
export interface Project {
  id: string
  name: string
  notes: string
  ratio: number
  canvasShortSide?: number
  master: number
  assets: Asset[]
  tracks: Track[]
  clips: Clip[]
  markers: number[]
}
export interface Preset {
  resolution: number
  width?: number
  height?: number
  scaler?: string
  targetMB?: number
  encoder: string
  codec: string
  mode: string
}
export interface Job {
  state: string
  progress: number
  message: string
  output: string
}
