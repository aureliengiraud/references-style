import { defineConfig } from '@playwright/test';

// Les écrans sont testés dans un vrai navigateur, contre le vrai cœur : chaque essai lance le banc d'essai de l'écran
// sur une bibliothèque jetable (e2e/banc.ts), et joue la fenêtre de l'appli. « npm run e2e » construit d'abord l'écran et le banc.
export default defineConfig({
  testDir: 'e2e',
  fullyParallel: true,
  reporter: 'line',
  timeout: 20_000,
  expect: { timeout: 5_000 },
  use: { trace: 'off' },
});
