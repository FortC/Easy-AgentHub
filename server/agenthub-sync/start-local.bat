@echo off
chcp 65001 >nul
setlocal enabledelayedexpansion
cd /d "%~dp0"

where python >nul 2>nul
if errorlevel 1 (
  echo [ERROR] 未检测到 Python 3，请先安装 Python 3.8+ 后重试。
  pause
  exit /b 1
)

if not exist "sync-data" mkdir "sync-data"
set "TOKEN_FILE=sync-data\token.txt"

if not exist "%TOKEN_FILE%" (
  for /f "delims=" %%T in ('python -c "import secrets; print(secrets.token_hex(24))"') do set "SYNC_TOKEN=%%T"
  echo !SYNC_TOKEN!>"%TOKEN_FILE%"
  echo [NEW] 已自动生成高强度访问令牌并保存至 %TOKEN_FILE%
) else (
  set /p SYNC_TOKEN=<"%TOKEN_FILE%"
)

for /f "delims=" %%I in ('python -c "import socket; s=socket.socket(socket.AF_INET, socket.SOCK_DGRAM); s.connect(('8.8.8.8',80)); print(s.getsockname()[0]); s.close()" 2^>nul') do set "LAN_IP=%%I"
if "%LAN_IP%"=="" set "LAN_IP=127.0.0.1"

echo ====================================================================
echo  Easy-AgentHub 局域网/自建云端同步服务已启动
echo ====================================================================
echo   在其他电脑的 Easy-AgentHub「云端多机同步」中填写：
echo     服务器地址:  %LAN_IP%
echo     访问令牌:    %SYNC_TOKEN%
echo     同步空间:    default
echo   数据目录:      %cd%\sync-data
echo   按 Ctrl+C 停止服务
echo ====================================================================
echo.

python -m agenthub_sync --host 0.0.0.0 --port 9446 --data "%cd%\sync-data" --token "%SYNC_TOKEN%"
pause
