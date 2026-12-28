// Writes latest.json, which tells installed copies about a release. release.yml runs it after signing the installer.
// node scripts/latest.mjs <version> <notes file> <installer>
import { readFileSync, writeFileSync } from 'node:fs';

const [version, notes, file] = process.argv.slice(2);
const { pubkey } = JSON.parse(readFileSync('src-tauri/tauri.conf.json', 'utf8')).plugins.updater;
const signature = readFileSync(`${file}.sig`, 'utf8').trim();

/** Minisign: the second line holds two letters for the algorithm, then the 8 bytes that name the key. */
const lines = s => Buffer.from(s, 'base64').toString().split('\n');
const key = s => Buffer.from(lines(s)[1] ?? '', 'base64').toString('hex', 2, 10);
// Installed copies would refuse the update, and could never be told about a better one
if (!key(pubkey) || key(pubkey) !== key(signature)) throw new Error('Signed with another key than the app expects');
if (
  !lines(signature)[2]
    ?.split('\t')
    .some(x => x.endsWith(`:${version}`))
)
  throw new Error(`Not signed for version ${version}`);

const url = `https://github.com/devqnhq/devqn-term/releases/download/v${version}/${file}`;
writeFileSync(
  'latest.json',
  JSON.stringify(
    { version, notes: readFileSync(notes, 'utf8').trim(), platforms: { 'windows-x86_64': { signature, url } } },
    null,
    2
  )
);
