@echo off
chcp 65001 >nul
cd /d "%~dp0"
title Nyxbar
echo.
echo   Збірка Nyxbar. Перший раз це займає 10-20 хвилин.
echo.
where cargo >nul 2>nul
if errorlevel 1 (
  echo   Немає Rust. Встанови його з https://rustup.rs і запусти цей файл ще раз.
  echo   Під час встановлення погодься додати "Visual Studio C++ Build Tools".
  pause & exit /b 1
)
if not exist "%ProgramFiles(x86)%\NSIS\makensis.exe" (
  echo   Немає NSIS, він створює інсталятор. Встанови його з https://nsis.sourceforge.io/Download
  echo   Поки що збираю програму без інсталятора.
  echo.
  cargo build --profile dist -p lucent-app > build-log.txt 2>&1
  if errorlevel 1 (
    echo   Не вийшло зі згладжуванням відео, пробую без нього.
    copy /y build-log.txt build-log-blend.txt >nul
    cargo build --profile dist -p lucent-app --no-default-features --features video > build-log.txt 2>&1
  )
  if errorlevel 1 (
    echo   Не вийшло з підтримкою відео, пробую без неї.
    copy /y build-log.txt build-log-video.txt >nul
    cargo build --profile dist -p lucent-app --no-default-features > build-log.txt 2>&1
  )
  if errorlevel 1 goto failed
  echo.
  echo   Готово: target\dist\nyxbar.exe
  explorer "%~dp0target\dist"
  pause & exit /b 0
)
powershell -NoProfile -ExecutionPolicy Bypass -File scripts\build-release.ps1 > build-log.txt 2>&1
if errorlevel 1 goto failed
echo   Готово. Інсталятор у папці target\dist\bundle\nsis
explorer "%~dp0target\dist\bundle\nsis"
pause & exit /b 0
:failed
echo.
echo   Збірка не вдалася. Надішли мені файл build-log.txt з цієї папки.
pause
exit /b 1
