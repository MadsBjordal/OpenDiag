import { expect, it } from 'vitest';
import { englishHint, matches } from './renaultSearch';

const FR = 'Config Entretien_Vidange courant. Jours';

it('finds French names from English words, and English names from French words', () => {
  expect(matches('service', FR)).toBe(true);
  expect(matches('oil change', FR)).toBe(true);
  expect(matches('service days', FR)).toBe(true);
  expect(matches('entretien', FR)).toBe(true);
  expect(matches('odometer', 'Config Entretien_Odometre general')).toBe(true);
  expect(matches('odomètre', 'Config Entretien_Odometre general')).toBe(true);
  expect(matches('vitesse', 'Vehicle speed')).toBe(true);
  expect(matches('pression pneu', 'Tyre pressure front left')).toBe(true);
  expect(matches('service', 'Vehicle speed')).toBe(false);
  expect(matches('2006', 'Total vehicle distance', '222006')).toBe(true);
});

it('gives English hints for French names only', () => {
  expect(englishHint(FR)).toBe('service · oil change · days · current · settings');
  expect(englishHint('Causes allumage temoins Service Present')).toBe('warning light · ignition');
  expect(englishHint('Vehicle speed')).toBe('');
});
