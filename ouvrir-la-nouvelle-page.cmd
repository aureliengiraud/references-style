@echo off
rem Ouvre les references de style dans leur fenetre (Rust et Angular Material). Aucun port, aucune fenetre noire a garder ouverte.
rem Une seule fenetre : si elle est deja ouverte, elle revient devant.
rem L'ancienne page (ouvrir-la-page.cmd) peut tourner a cote : les ecrans pas encore refaits s'y ouvrent, dans le navigateur.
cd /d "%~dp0"
rem La fenetre : celle recue de GitHub, posee ici, sinon celle que ce PC a fabriquee (cargo build --release -p fenetre).
set FENETRE=references-style.exe
if not exist %FENETRE% set FENETRE=target\release\references-style.exe
if not exist %FENETRE% (
  echo Il manque la fenetre references-style.exe. Le mode d'emploi dit comment la fabriquer ou la recevoir : README.md, La fenetre.
  pause
  exit /b 1
)
start "" %FENETRE%
