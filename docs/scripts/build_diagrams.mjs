// Compile all D2 diagrams into light and dark SVGs for VitePress.
import { execFileSync } from 'node:child_process'
import { existsSync, mkdirSync, readdirSync } from 'node:fs'
import { homedir } from 'node:os'
import { basename, join, resolve } from 'node:path'
import { fileURLToPath } from 'node:url'

const docsRoot = resolve(fileURLToPath(new URL('..', import.meta.url)))
const diagramsDir = join(docsRoot, 'diagrams')
const outDir = join(docsRoot, 'public', 'diagrams')

mkdirSync(outDir, { recursive: true })

const localD2 = join(homedir(), '.local', 'bin', 'd2.exe')
const d2Bin = process.env.D2_BIN || (existsSync(localD2) ? localD2 : 'd2')

const files = readdirSync(diagramsDir)
  .filter((f) => f.endsWith('.d2') && !f.startsWith('_'))
  .sort()

for (const file of files) {
  const src = join(diagramsDir, file)
  const name = basename(file, '.d2')
  const lightOut = join(outDir, `${name}-light.svg`)
  const darkOut = join(outDir, `${name}-dark.svg`)

  execFileSync(d2Bin, ['--layout=elk', '--theme=0', '--pad=24', src, lightOut], { stdio: 'inherit' })
  execFileSync(d2Bin, ['--layout=elk', '--theme=200', '--pad=24', src, darkOut], { stdio: 'inherit' })
  console.log(`Compiled ${name} (light + dark)`)
}
