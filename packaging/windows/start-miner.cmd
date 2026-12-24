@echo off
setlocal
if not defined Z0_ACCOUNT (
  echo Set Z0_ACCOUNT to your registered Z0 Worker ID and optional .rig suffix.
  echo Example: set Z0_ACCOUNT=z0wYourWorkerId.my-rig
  exit /b 2
)
set "PATH=%~dp0;%PATH%"
"%~dp0z0-miner.exe" --engine cuda --network main --account "%Z0_ACCOUNT%" %*
exit /b %ERRORLEVEL%
