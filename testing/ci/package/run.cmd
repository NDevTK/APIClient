@echo off
rem Opens the APIClient browser's window on a seed address, from the files beside this script:
rem   run.cmd "https://example.com/"
rem The object store (the compiled engine) and the profile are kept in %APICLIENT_DATA%, by default
rem %LOCALAPPDATA%\APIClient. The network process trusts the followed Chrome's root store
rem (chrome-root-store.pem), or the PEM file %APICLIENT_CA_BUNDLE% names, such as one holding a
rem TLS-intercepting proxy's CA. Other apiclient-host options are given to apiclient-host.exe itself.
setlocal
set "HERE=%~dp0"
if "%~1"=="" (
  echo usage: %~nx0 ^<seed address^> 1>&2
  exit /b 2
)
if not "%~2"=="" (
  echo usage: %~nx0 ^<seed address^>; give other options to apiclient-host.exe itself 1>&2
  exit /b 2
)
set "SEED=%~1"
if not defined APICLIENT_DATA set "APICLIENT_DATA=%LOCALAPPDATA%\APIClient"
if not defined APICLIENT_CA_BUNDLE set "APICLIENT_CA_BUNDLE=%HERE%chrome-root-store.pem"
if not exist "%APICLIENT_DATA%\store" mkdir "%APICLIENT_DATA%\store"
if not exist "%APICLIENT_DATA%\profile" mkdir "%APICLIENT_DATA%\profile"
"%HERE%apiclient-host.exe" --engine "%HERE%qjs.wasm" --store "%APICLIENT_DATA%\store" --user-data-dir "%APICLIENT_DATA%\profile" --net-process "%HERE%apiclient-net-process.exe" --ca-bundle "%APICLIENT_CA_BUNDLE%" --window --seed "%SEED%"
exit /b %ERRORLEVEL%
