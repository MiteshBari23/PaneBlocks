// Copies each built browser preview (previews/<block>-web/www) to public/previews/<block>.
// Build a preview first with: bash scripts/build-web.sh <block>-web
import { cpSync, existsSync, readdirSync, rmSync } from 'node:fs';

const src = new URL('../../previews/', import.meta.url);
const out = new URL('../public/previews/', import.meta.url);
rmSync(out, { recursive: true, force: true });
for (const dir of readdirSync(src)) {
  const www = new URL(`${dir}/www/`, src);
  const block = dir.replace(/-web$/, '');
  if (!existsSync(new URL('pkg/', www))) {
    console.warn(`No build for ${dir}: run bash scripts/build-web.sh ${dir}`);
    continue;
  }
  cpSync(www, new URL(`${block}/`, out), { recursive: true });
  console.log(`Copied preview: ${block}`);
}
