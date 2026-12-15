// Search for Renault values in English or French. Many CanZE names are
// French (from Renault's own tools); typing the English word finds them, and
// typing the French word finds English names too. Accents do not matter.

/** English words and the French words with the same meaning (French without accents). */
export const GLOSSARY: { en: string[]; fr: string[] }[] = [
  { en: ['service', 'maintenance', 'revision'], fr: ['entretien'] },
  { en: ['oil change'], fr: ['vidange'] },
  { en: ['warning light'], fr: ['temoin', 'voyant'] },
  { en: ['alert', 'warning'], fr: ['alerte'] },
  { en: ['days', 'day'], fr: ['jours', 'jour'] },
  { en: ['current'], fr: ['courant'] },
  { en: ['odometer', 'mileage', 'totalizer', 'totaliser'], fr: ['odometre', 'kilometrage', 'compteur'] },
  { en: ['distance travelled'], fr: ['parcourue'] },
  { en: ['speed'], fr: ['vitesse'] },
  { en: ['brake'], fr: ['frein'] },
  { en: ['pressure'], fr: ['pression'] },
  { en: ['tyre', 'tire'], fr: ['pneu'] },
  { en: ['sensor'], fr: ['capteur'] },
  { en: ['voltage'], fr: ['tension'] },
  { en: ['level'], fr: ['niveau'] },
  { en: ['front'], fr: ['avant'] },
  { en: ['rear'], fr: ['arriere'] },
  { en: ['left'], fr: ['gauche'] },
  { en: ['right'], fr: ['droite', 'droit'] },
  { en: ['seat'], fr: ['siege'] },
  { en: ['lock'], fr: ['verrouillage', 'condamnation'] },
  { en: ['motor', 'engine'], fr: ['moteur'] },
  { en: ['battery'], fr: ['batterie'] },
  { en: ['time'], fr: ['temps'] },
  { en: ['state', 'status'], fr: ['etat'] },
  { en: ['value'], fr: ['valeur'] },
  { en: ['ignition'], fr: ['allumage'] },
  { en: ['present'], fr: ['presence'] },
  { en: ['stored', 'memorised', 'memorized'], fr: ['memorise'] },
  { en: ['language'], fr: ['langue'] },
  { en: ['range'], fr: ['autonomie'] },
  { en: ['fault', 'failure'], fr: ['defaut', 'panne'] },
  { en: ['key', 'card'], fr: ['cle', 'badge'] },
  { en: ['boot', 'trunk'], fr: ['coffre'] },
  { en: ['display', 'screen'], fr: ['afficheur', 'affichage'] },
  { en: ['air conditioning'], fr: ['climatisation'] },
  { en: ['initial'], fr: ['init'] },
  { en: ['number', 'count'], fr: ['nb', 'nombre'] },
  { en: ['update', 'updates'], fr: ['maj'] },
  { en: ['general'], fr: ['generale'] },
  { en: ['settings', 'configuration'], fr: ['config'] },
  { en: ['after'], fr: ['apres'] },
  { en: ['information'], fr: ['infos', 'info'] },
  { en: ['production date'], fr: ['date de production'] },
];

/** Lower case, accents removed. */
export const fold = (s: string) =>
  s
    .toLowerCase()
    .normalize('NFD')
    .replace(/[\u0300-\u036f]/g, '');

const GROUPS = GLOSSARY.map((g) => [...g.en, ...g.fr].map(fold));

/** Every way of writing a typed word: itself plus the words it translates to. */
export function alternatives(word: string): string[] {
  const w = fold(word);
  const out = new Set([w]);
  for (const g of GROUPS) if (g.some((x) => x === w || (w.length >= 3 && x.startsWith(w)))) g.forEach((x) => out.add(x));
  return [...out];
}

/** Does a value's name (or request) match what was typed? Every typed word must match, in either language. */
export function matches(query: string, ...texts: string[]): boolean {
  const hay = fold(texts.join(' ')).replace(/[_.$#()]/g, ' ');
  let q = ' ' + fold(query).trim().replace(/\s+/g, ' ') + ' ';
  // Two-word terms ("oil change") count as one word.
  for (const g of GROUPS)
    for (const term of g.filter((x) => x.includes(' ')))
      if (q.includes(` ${term} `)) {
        if (!g.some((x) => hay.includes(x))) return false;
        q = q.replace(` ${term} `, ' ');
      }
  return q
    .split(' ')
    .filter(Boolean)
    .every((w) => alternatives(w).some((x) => hay.includes(x)));
}

/** English meanings of the French words in a name, e.g. "service · oil change · days". Empty when there are none. */
export function englishHint(name: string): string {
  const text = ' ' + fold(name).replace(/[^a-z]+/g, ' ') + ' ';
  return GLOSSARY.filter((g) => g.fr.some((f) => text.includes(` ${f} `) || text.includes(` ${f}s `)))
    .map((g) => g.en[0])
    .join(' · ');
}
