// The published list of the apps, from catalog.json and its signature: node list.mjs <catalog.json> <file to write>
import { readFileSync, writeFileSync } from 'node:fs';

const [from, to] = process.argv.slice(2);
const catalog = readFileSync(from, 'utf8'), signature = readFileSync(`${from}.sig`, 'utf8').trim();
writeFileSync(to, JSON.stringify({ catalog, signature }));
