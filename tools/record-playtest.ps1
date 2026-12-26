# Run from any directory. The playtest executable owns the invisible Bevy window.
[CmdletBinding()]
param(
    [string]$Exe = (Join-Path (Split-Path -Parent $PSScriptRoot) 'Current Version\Solfall.exe'),
    [string]$OutputRoot = (Join-Path (Split-Path -Parent $PSScriptRoot) 'captures'),
    [ValidateRange(1, 86400)][int]$TimeoutSeconds = 600,
    [switch]$KeepFrames,
    [ValidateSet('yard', 'workshop', 'valley')][string]$Scene = 'yard'
)

Set-StrictMode -Version Latest
$ErrorActionPreference = 'Stop'
$game = Get-Item -LiteralPath $Exe
if ($game.PSIsContainer) { throw "Expected a game executable at $Exe" }
$Scene = $Scene.ToLowerInvariant()
$mode = '--playtest'
$videoName = 'Solfall-playtest.mp4'
$secondsExpected = 15
if ($Scene -ne 'yard') {
    $mode = "--record=$Scene"
    $videoName = "Solfall-$Scene.mp4"
    $secondsExpected = if ($Scene -eq 'workshop') { 12 } else { 16 }
    # An older game ignores unfamiliar switches and may start a live session.
    if (!(Select-String -LiteralPath $game.FullName -Pattern $mode -SimpleMatch -CaseSensitive -Quiet -Encoding ASCII)) {
        throw "Rebuild Solfall with support for $mode before recording."
    }
}
$expectedCount = $secondsExpected * 30
$encoder = (Get-Command ffmpeg.exe -CommandType Application -ErrorAction Stop | Select-Object -First 1).Source
$probe = (Get-Command ffprobe.exe -CommandType Application -ErrorAction Stop | Select-Object -First 1).Source

# Create an exclusive output directory. Never reuse a previous run's frames or report.
$root = $ExecutionContext.SessionState.Path.GetUnresolvedProviderPathFromPSPath($OutputRoot)
[void][System.IO.Directory]::CreateDirectory($root)
$stamp = Get-Date -Format 'yyyyMMdd-HHmmss-fff'
$runId = [Guid]::NewGuid().ToString('N').Substring(0, 12)
$run = New-Item -ItemType Directory -Path $root -Name "playtest-$stamp-$runId"
$folder = $run.FullName
$video = Join-Path $folder $videoName
Write-Host "Recording in $folder"

# Use a fresh deadline per stage and stop only the process we started.
# Each argument is a fixed switch, number or relative filename without spaces.
function Invoke-PlaytestStage {
    param([string]$Stage, [string]$Program, [string[]]$Arguments)
    $process = Start-Process -FilePath $Program -ArgumentList $Arguments -WorkingDirectory $folder -WindowStyle Hidden -PassThru -RedirectStandardOutput "$folder\$Stage.out" -RedirectStandardError "$folder\$Stage.log"
    try {
        $null = $process.Handle
        if (-not $process.WaitForExit($TimeoutSeconds * 1000)) {
            if (-not $process.HasExited) {
                $process.Kill()
                [void]$process.WaitForExit(5000)
            }
            throw "$Stage exceeded $TimeoutSeconds seconds. Partial capture retained in $folder"
        }
        $process.WaitForExit()
        if ($process.ExitCode -ne 0) { throw "$Stage failed with exit code $($process.ExitCode). See $folder\$Stage.log" }
    }
    finally {
        $process.Dispose()
    }
}
Invoke-PlaytestStage -Stage game -Program $game.FullName -Arguments @($mode)

$report = Join-Path $folder 'report.txt'
if ($Scene -eq 'yard' -and (-not (Test-Path -LiteralPath $report -PathType Leaf) -or
    (Get-Content -LiteralPath $report -Raw -Encoding UTF8) -cnotmatch '\bPLAYTEST PASS\b')) {
    throw "Missing or failed playtest report in $folder"
}

$frames = @(Get-ChildItem -LiteralPath $folder -File -Force -Filter 'frame-*.png' | Sort-Object Name)
if ($frames.Count -ne $expectedCount) { throw "Expected $expectedCount frames, found $($frames.Count) in $folder" }
for ($i = 0; $i -lt $expectedCount; $i++) {
    $expected = 'frame-{0:D4}.png' -f $i
    $frame = $frames[$i]
    if ($frame.Name -cne $expected -or $frame.DirectoryName -ne $folder -or $frame.Length -eq 0 -or
        ($frame.Attributes -band [System.IO.FileAttributes]::ReparsePoint)) {
        throw "Expected a regular nonempty $expected in $folder"
    }
}

# The game report covers only the movement route. Check the recording independently.
$encodeArgs = @(
    '-nostdin', '-hide_banner', '-loglevel', 'error', '-xerror', '-n',
    '-framerate', '30', '-start_number', '0', '-i', 'frame-%04d.png',
    '-frames:v', "$expectedCount", '-an', '-vf', 'pad=ceil(iw/2)*2:ceil(ih/2)*2,setsar=1',
    '-c:v', 'libx264', '-preset', 'medium', '-crf', '20', '-pix_fmt', 'yuv420p',
    '-movflags', '+faststart', $videoName
)
Invoke-PlaytestStage -Stage encode -Program $encoder -Arguments $encodeArgs
$fields = 'stream=codec_type,codec_name,pix_fmt,width,height,avg_frame_rate,nb_read_frames:format=duration'
$probeArgs = @('-v', 'error', '-count_frames', '-show_entries', $fields, '-of', 'json', $videoName)
Invoke-PlaytestStage -Stage probe -Program $probe -Arguments $probeArgs
$info = Get-Content -LiteralPath "$folder\probe.out" -Raw | ConvertFrom-Json
if (@($info.streams).Count -ne 1) { throw "Expected one silent video stream in $video" }
$stream = $info.streams[0]
$seconds = [double]::Parse($info.format.duration, [System.Globalization.CultureInfo]::InvariantCulture)
if ($stream.codec_type -ne 'video' -or $stream.codec_name -ne 'h264' -or
    $stream.pix_fmt -ne 'yuv420p' -or $stream.avg_frame_rate -ne '30/1' -or
    [int]$stream.nb_read_frames -ne $expectedCount -or [math]::Abs($seconds - $secondsExpected) -gt 0.01 -or
    ($Scene -ne 'yard' -and ($stream.width -ne 1920 -or $stream.height -ne 1080)) -or
    $stream.width % 2 -ne 0 -or $stream.height % 2 -ne 0) {
    throw "Unexpected video format, frame count or duration. Frames retained in $folder"
}

$summary = "$expectedCount frames, 30 fps, $secondsExpected seconds, H.264, $($stream.width)x$($stream.height)"
Add-Content -LiteralPath $report -Encoding UTF8 -Value "VIDEO PASS / $summary / $Scene"

if (-not $KeepFrames) {
    if ((Get-Item -LiteralPath $folder).Attributes -band [System.IO.FileAttributes]::ReparsePoint) {
        throw "Capture folder changed. Skipping frame cleanup."
    }
    foreach ($frame in $frames) {
        Remove-Item -LiteralPath $frame.FullName
    }
}
Write-Host "Verified $summary. Report in $report"
Write-Output $video
