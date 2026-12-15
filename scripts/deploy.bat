@echo off
pushd "%~dp0.."
wsl -- bash scripts/deploy.sh
popd
pause
