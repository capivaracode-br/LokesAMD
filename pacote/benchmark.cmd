@echo off
rem Lokes: a rota virage-reference do VIrage, como Xbox Series S. Outro exe da pasta bin: benchmark.cmd larp-ontem.exe
set EXE=
if not "%~1"=="" set EXE=-Exe %1
powershell -NoProfile -ExecutionPolicy Bypass -File "%~dp0bin\launch.ps1" -SeriesS -Bench virage-reference %EXE%
pause
