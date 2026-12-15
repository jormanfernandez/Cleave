import { execFileSync } from 'node:child_process'
import { readFileSync, writeFileSync } from 'node:fs'
import { fileURLToPath } from 'node:url'

const path = (name) => fileURLToPath(new URL('../' + name, import.meta.url))
const sizes = [16, 20, 24, 28, 32, 40, 48, 56, 64, 96, 128, 256]

function png(size) {
  return execFileSync(
    path('bin/ffmpeg.exe'),
    [
      '-nostdin', '-v', 'error', '-i', path('assets/cleave.png'),
      '-vf', `scale=${size}:${size}:flags=lanczos,format=rgba`,
      '-frames:v', '1', '-f', 'image2pipe', '-c:v', 'png', '-compression_level', '9', 'pipe:1',
    ],
    { windowsHide: true },
  )
}

// Windows 11 and Edge accept PNG frames with alpha in an ICO directory.
const images = sizes.map(png)
const directory = Buffer.alloc(6 + sizes.length * 16)
directory.writeUInt16LE(1, 2)
directory.writeUInt16LE(sizes.length, 4)
let offset = directory.length
for (const [i, size] of sizes.entries()) {
  const at = 6 + 16 * i
  directory[at] = directory[at + 1] = size === 256 ? 0 : size
  directory.writeUInt16LE(1, at + 4)
  directory.writeUInt16LE(32, at + 6)
  directory.writeUInt32LE(images[i].length, at + 8)
  directory.writeUInt32LE(offset, at + 12)
  offset += images[i].length
}
const target = path('web/cleave.ico')
const ico = Buffer.concat([directory, ...images])
if (process.argv.includes('--check')) {
  if (!ico.equals(readFileSync(target))) throw Error('Regenerá el ícono con node scripts/Icon.mjs')
} else {
  writeFileSync(target, ico)
}
