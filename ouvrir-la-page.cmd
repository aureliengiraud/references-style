@echo off
rem Ouvre la page locale des references de style. Fermer cette fenetre arrete la page.
node "%~dp0outil\reference.mjs" ui
if errorlevel 1 pause
