# Makes the sample files in out\media with ffmpeg, those that don't depend on each other at the same time.
$ErrorActionPreference = 'Stop'
$dir = Join-Path (Split-Path $PSScriptRoot) 'out\media'
New-Item -ItemType Directory -Force $dir | Out-Null
Set-Location $dir
function Invoke-All([string[]]$commands) {
    $all = $commands | ForEach-Object { $p = Start-Process ffmpeg "-v error -y $_" -NoNewWindow -PassThru; $null = $p.Handle; $p }
    foreach ($p in $all) { $p.WaitForExit(); if ($p.ExitCode) { throw 'ffmpeg failed' } }
}
function Copy-Start($from, $to, [int]$bytes) {
    $all = [IO.File]::ReadAllBytes("$dir\$from")
    $part = New-Object byte[] $bytes
    [Array]::Copy($all, $part, $bytes)
    [IO.File]::WriteAllBytes("$dir\$to", $part)
}
$fast = '-c:v libx264 -preset ultrafast -pix_fmt yuv420p -bf 2'
Invoke-All @(
    '-f lavfi -i testsrc2=s=1920x1080:r=60:d=60 -f lavfi -i sine=440:r=48000:d=60 -c:v libx264 -preset veryfast -pix_fmt yuv420p -b:v 12M -g 60 -c:a aac -shortest hd60.mp4'
    "-f lavfi -i testsrc2=s=1280x720:r=30000/1001:d=5 -f lavfi -i sine=440:r=44100:d=5 $fast -c:a aac ntsc.mp4"
    "-f lavfi -i testsrc2=s=1280x720:r=30:d=6 -vf `"select='if(lt(t,3),1,not(mod(n,3)))'`" -fps_mode vfr $fast vfr_silent.mp4"
    "-f lavfi -i testsrc2=s=1280x720:r=30:d=4 $fast r0.mp4"
    "-f lavfi -i color=black:s=1280x720:r=30:d=3 -f lavfi -i sine=1000:r=48000:d=3 -vf drawbox=c=white:t=fill:enable='gte(t,1)' -af volume=0:enable='lt(t,1)' $fast -c:a aac sync.mp4"
    "-f lavfi -i testsrc2=s=1280x720:r=30:d=3 -f lavfi -i `"aevalsrc='0.1*(sin(2*PI*110*t)+0.8*sin(2*PI*220*t+1)+0.6*sin(2*PI*330*t+2)+0.4*sin(2*PI*880*t))':s=48000:d=3`" $fast -c:a aac voice.mp4")
Invoke-All @(
    "-f lavfi -i `"aevalsrc='0.125*sin(2*PI*1000*t)*between(t,3,5)':s=44100:d=20`" -ac 2 music.wav"
    '-i hd60.mp4 -t 10 -c copy -movflags +faststart fs.mp4'
    '-i hd60.mp4 -c:v copy -af volume=0.03 -c:a aac bench60.mp4'   # quiet, as measuring plays it aloud
    '-display_rotation 90 -i r0.mp4 -c copy rot90.mp4')
# The default AAC coder never ends on this file.
Invoke-All @('-i music.wav -c:a libmp3lame -b:a 192k music.mp3', '-i music.wav -c:a libmp3lame -q:a 4 music_vbr.mp3',
    '-f lavfi -i "aevalsrc=''0.3*sin(2*PI*(500+300*mod(floor(t),7))*t)*lt(mod(t,1),0.4)'':s=44100:d=150" -ac 2 -c:a libmp3lame -q:a 4 ticks.mp3', '-i music.wav -c:a aac -aac_coder fast music.m4a')
# As a phone writes it: turned, and with a key frame every 5 s.
Invoke-All @('-f lavfi -i testsrc2=s=1280x720:r=60:d=11 -vf noise=alls=12:allf=t -c:v libx264 -preset veryfast -bf 0 -b:v 14M -g 300 -keyint_min 300 -sc_threshold 0 -pix_fmt yuv420p sparse0.mp4'
    # Uneven frames, B-frames and a single key frame.
    "-f lavfi -i testsrc2=s=1920x1080:r=60:d=7 -vf `"select='not(eq(mod(n*7,11),3))*not(between(n,200,214))'`" -fps_mode vfr -c:v libx264 -preset veryfast -bf 2 -b:v 14M -g 9999 -keyint_min 9999 -sc_threshold 0 -pix_fmt yuv420p uneven.mp4")
Invoke-All @('-display_rotation 90 -i sparse0.mp4 -c copy sparse.mp4')
# Pictures: colors that change evenly, some that are transparent from left to right, and a photo of 12 megapixels.
$even = "geq=r='40+3*X':g='40+5*Y':b='128+X-Y'"
Invoke-All @("-f lavfi -i color=black:s=64x36,format=rgb24,$even -frames:v 1 grad.png", "-f lavfi -i color=black:s=64x36,format=rgba,geq=r='200':g='if(eq(X\,0),255,0)':b='100':a='X*255/63' -frames:v 1 clear.png",
    '-f lavfi -i color=white:s=160x90,format=rgb24 -frames:v 1 white.png', '-f lavfi -i testsrc2=s=4000x3000,noise=alls=10 -frames:v 1 -q:v 3 photo.jpg')
Invoke-All @('-i grad.png -q:v 1 -pix_fmt yuvj444p grad.jpg', '-i grad.png grad.bmp', '-i grad.png grad.gif', '-i grad.png grad.tif')
Copy-Start 'fs.mp4'  'truncated.mp4' ([int]((Get-Item fs.mp4).Length / 2))
Copy-Start 'hd60.mp4' 'cut_nomoov.mp4' 6000000
# For the 10 minute run: ffmpeg -stream_loop 10 -i bench60.mp4 -t 610 -c copy bench600.mp4 (about 920 MB)
