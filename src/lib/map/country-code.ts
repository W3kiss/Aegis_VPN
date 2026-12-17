import { COUNTRY_NAME_RU, COUNTRY_NAME_EN } from './meta.generated';
import { EXTRA_KEYWORDS } from './keywords';

const RI_A = 0x1f1e6;
const RI_Z = 0x1f1ff;

function build(): { re: RegExp; code: string; len: number }[] {
  const map = new Map<string, string>();
  for (const [c, n] of Object.entries(COUNTRY_NAME_EN)) map.set(n.toLowerCase(), c);
  for (const [c, n] of Object.entries(COUNTRY_NAME_RU)) map.set(n.toLowerCase(), c);
  for (const [k, c] of Object.entries(EXTRA_KEYWORDS)) map.set(k, c);
  const esc = (s: string) => s.replace(/[.*+?^${}()|[\]\\]/g, '\\$&');
  const out: { re: RegExp; code: string; len: number }[] = [];
  for (const [kw, code] of map) {
    if (kw.length < 3) continue;
    const cyr = /[Ѐ-ӿ]/.test(kw);
    // Cyrillic: match the stem (handles case endings), Latin: whole word.
    const stem = cyr && kw.length > 4 ? kw.replace(/(ия|[аяыйьеуо])$/, '') : kw;
    const tail = cyr && kw.length > 4 ? '' : '(?![\\p{L}\\p{N}])';
    out.push({ re: new RegExp(`(?<![\\p{L}\\p{N}])${esc(stem)}${tail}`, 'iu'), code, len: stem.length });
  }
  return out.sort((a, b) => b.len - a.len);
}
let table: ReturnType<typeof build> | null = null;

/** Extract an ISO alpha-2 country code from a server display name, or null. */
export function countryCode(name: string): string | null {
  if (!name) return null;
  // 1. flag emoji
  const cps = Array.from(name, (ch) => ch.codePointAt(0)!);
  for (let i = 0; i + 1 < cps.length; i++) {
    if (cps[i] >= RI_A && cps[i] <= RI_Z && cps[i + 1] >= RI_A && cps[i + 1] <= RI_Z) {
      const code = String.fromCharCode(65 + cps[i] - RI_A, 65 + cps[i + 1] - RI_A);
      if (code in COUNTRY_NAME_EN) return code;
    }
  }
  // 2. standalone 2-letter uppercase token
  const re = /(?<![A-Za-z])[A-Z]{2}(?![A-Za-z])/g;
  let m: RegExpExecArray | null;
  while ((m = re.exec(name))) if (m[0] in COUNTRY_NAME_EN) return m[0];
  // 3. keywords
  table ??= build();
  for (const t of table) if (t.re.test(name)) return t.code;
  return null;
}
