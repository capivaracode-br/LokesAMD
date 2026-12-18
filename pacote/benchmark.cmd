@echo off
rem Lokes: a rota virage-reference do VIrage, como Xbox Series S. Outro exe da pasta bin: benchmark.cmd larp-ontem.exe
set EXE=%1
if "%EXE%"=="" set EXE=larp.exe
powershell -NoProfile -ExecutionPolicy Bypass -File "%~dp0bin\launch.ps1" -SeriesS -Bench virage-reference -Exe %EXE%
pause
