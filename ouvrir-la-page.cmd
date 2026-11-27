@echo off
rem Ouvre les references de style dans leur propre fenetre, comme une application.
rem Cette fenetre noire fait tourner l'outil : la fermer l'arrete.
title References de style
node "%~dp0outil\reference.mjs" ui
if errorlevel 1 pause
