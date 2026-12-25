@echo off
rem Drop a video on this file. It measures the app on this PC and writes ket-qua.txt. Nothing is sent anywhere.
setlocal
set "app=%~dp0rattleedit.exe"
set "result=%~dp0ket-qua.txt"
set "video=%~1"
set "movie=%TEMP%\rattleedit-do-may.mp4"
if "%~1"=="" echo Hay keo mot video khoang 1 phut, tha len file do-may.cmd nay. & pause & exit /b 1
if not exist "%app%" echo Khong thay rattleedit.exe. Hay giai nen ca thu muc truoc. & pause & exit /b 1

echo Dang do, xin cho vai phut. Dung thu nho cua so RattleEdit.
echo RattleEdit, video %~z1 bytes> "%result%"
powershell -NoProfile -Command "$o = Get-CimInstance Win32_OperatingSystem; (Get-CimInstance Win32_Processor).Name; (Get-CimInstance Win32_VideoController).Name; '{0:n1} GB RAM, {1:n1} GB free' -f ($o.TotalVisibleMemorySize/1MB), ($o.FreePhysicalMemory/1MB); $o.Caption + ' ' + $o.Version" >> "%result%"
call :measure "1/4 dung yen" --idle 8
call :measure "2/4 phat" --bench 20
call :measure "3/4 tua" --seek-bench 40
if exist "%movie%" del "%movie%"
call :measure "4/4 xuat" --export "%movie%"
if exist "%movie%" del "%movie%"
echo.
echo Xong. Hay gui lai file ket-qua.txt nam canh file do-may.cmd nay.
pause
exit /b 0

:measure
echo   %~1
echo.>> "%result%"
echo == %~1>> "%result%"
start "" /b /wait "%app%" "%video%" %2 %3 >> "%result%" 2>&1
if errorlevel 1 >> "%result%" echo exit code %errorlevel%
exit /b 0
