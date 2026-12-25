@echo off
setlocal
rem Membangun dan memasang CAGCC untuk pengguna Windows ini (tanpa hak admin).
cd /d "%~dp0.."
set "ROOT=%CD%"
set "LOG=%ROOT%\pasang.log"
set "DEST=%LOCALAPPDATA%\Programs\CAGCC"
set "LANGKAH=memeriksa alat"
title Memasang CAGCC
> "%LOG%" echo MULAI %DATE% %TIME%

echo [1/5] Memeriksa Node.js, Rust, dan CAUI
call :alat node || goto gagal
call :alat npm || goto gagal
call :alat cargo || goto gagal
if not exist "%ROOT%\..\caui\dist\index.js" (
  echo CAUI belum dibangun: C:\Product\caui\dist tidak ada>> "%LOG%"
  goto gagal
)

set "LANGKAH=npm ci"
echo [2/5] Memasang paket antarmuka
cd /d "%ROOT%\frontend"
echo == npm ci>> "%LOG%"
call npm ci --no-audit --no-fund >> "%LOG%" 2>&1 || goto gagal

set "LANGKAH=build antarmuka"
echo [3/5] Membangun antarmuka
echo == npm run build>> "%LOG%"
call npm run build >> "%LOG%" 2>&1 || goto gagal

set "LANGKAH=build aplikasi"
echo [4/5] Membangun aplikasi (paling lama, bisa belasan menit atau lebih)
cd /d "%ROOT%"
echo == cargo build>> "%LOG%"
cargo build --release -p caf-app --features tauri/custom-protocol >> "%LOG%" 2>&1 || goto gagal

set "LANGKAH=mencari hasil build"
rem Folder target bisa dipindah lewat CARGO_TARGET_DIR atau konfigurasi cargo, jadi tanyakan ke cargo.
set "TARGETDIR="
node -p "JSON.parse(require('child_process').execSync('cargo metadata --no-deps --format-version 1',{maxBuffer:1e8})).target_directory" > "%TEMP%\cagcc-target.txt" 2>> "%LOG%" || goto gagal
set /p TARGETDIR=<"%TEMP%\cagcc-target.txt"
del "%TEMP%\cagcc-target.txt" >nul 2>&1
set "HASIL=%TARGETDIR%\release\cagcc.exe"
>> "%LOG%" echo == hasil build: %HASIL%
if not exist "%HASIL%" goto gagal

set "LANGKAH=memasang"
echo [5/5] Memasang dan membuat pintasan
if not exist "%DEST%" mkdir "%DEST%"
rem CAGCC yang masih terbuka mengunci exe-nya; minta tutup dulu, baru timpa.
tasklist /fi "imagename eq cagcc.exe" 2>nul | find /i "cagcc.exe" >nul && (
  taskkill /im cagcc.exe >> "%LOG%" 2>&1
  timeout /t 4 /nobreak >nul
)
copy /y "%HASIL%" "%DEST%\cagcc.exe" >> "%LOG%" 2>&1 || goto gagal
powershell -NoProfile -Command "$w = New-Object -ComObject WScript.Shell; foreach ($d in 'Desktop','Programs') { $s = $w.CreateShortcut((Join-Path ([Environment]::GetFolderPath($d)) 'CAGCC.lnk')); $s.TargetPath = $env:DEST + '\cagcc.exe'; $s.WorkingDirectory = $env:DEST; $s.Save() }" >> "%LOG%" 2>&1 || goto gagal

>> "%LOG%" echo SELESAI %DATE% %TIME%
echo.
echo CAGCC terpasang di %DEST%. Pintasan ada di Desktop dan menu Start.
start "" "%DEST%\cagcc.exe"
timeout /t 10 >nul
exit /b 0

:alat
where %1 >> "%LOG%" 2>&1 && exit /b 0
echo %1 tidak ditemukan>> "%LOG%"
exit /b 1

:gagal
>> "%LOG%" echo GAGAL saat %LANGKAH% %DATE% %TIME%
echo.
echo Gagal saat %LANGKAH%. Rinciannya di %LOG%
pause
exit /b 1
