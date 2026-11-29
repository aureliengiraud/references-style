import { defineConfig } from '@playwright/test';

// Les écrans sont testés dans un vrai navigateur, contre le vrai programme : chaque essai lance « reference ui »
// sur une bibliothèque jetable (e2e/banc.ts). « npm run e2e » construit d'abord la page et le programme.
export default defineConfig({
  testDir: 'e2e',
  fullyParallel: true,
  reporter: 'line',
  timeout: 20_000,
  expect: { timeout: 5_000 },
  use: { trace: 'off' },
});
