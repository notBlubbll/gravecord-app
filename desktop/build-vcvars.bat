@echo off
setlocal
rem Build gravecord (Windows desktop) from source in an MSVC environment.
rem Usage: build-vcvars.bat [path-to-gravecord-checkout]
rem   (default: ..\gravecord, i.e. a sibling clone of this repo)
rem Logs to build.log; prints CARGO_EXIT at the end.
call "C:\Program Files (x86)\Microsoft Visual Studio\2022\BuildTools\VC\Auxiliary\Build\vcvars64.bat" 10.0.22621.0
if errorlevel 1 exit /b 1
set LIBCLANG_PATH=C:\Users\User\scoop\apps\llvm\current\lib
set CMAKE_GENERATOR=Visual Studio 17 2022
set VCINSTALLDIR=C:\Program Files (x86)\Microsoft Visual Studio\2022\BuildTools\VC
set WindowsSdkDir=C:\Program Files (x86)\Windows Kits\10\
set WindowsSDKVersion=10.0.22621.0\
if "%~1"=="" (set REPO=%~dp0..\gravecord) else (set REPO=%1)
cd /d "%REPO%"
cargo build --release -p gravecord > build.log 2>&1
echo CARGO_EXIT=%errorlevel%