@echo off
rem Ouvre la nouvelle page des references (Rust et Angular Material) dans le navigateur.
rem Cette fenetre noire fait tourner le programme : la fermer l'arrete.
rem L'ancienne page (ouvrir-la-page.cmd) peut tourner a cote : les ecrans pas encore refaits s'y ouvrent.
title References de style, nouvelle page
cd /d "%~dp0"
rem Le programme : celui recu de GitHub, pose ici, sinon celui que ce PC a fabrique (cargo build --release).
set PROGRAMME=reference.exe
if not exist %PROGRAMME% set PROGRAMME=target\release\reference.exe
if not exist %PROGRAMME% (
  echo Il manque le programme reference.exe. Le mode d'emploi dit comment le fabriquer ou le recevoir : README.md, La nouvelle page.
  pause
  exit /b 1
)
rem Le navigateur s'ouvre une seconde apres, le temps que le programme ecoute.
start "" /b cmd /c "timeout /t 1 >nul & start http://127.0.0.1:5200"
%PROGRAMME% ui
if errorlevel 1 pause
