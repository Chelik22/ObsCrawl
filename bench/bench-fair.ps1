# Fairness rerun: contested benchmark cases.
# 1) HN: firecrawl runs FIRST so ObsCrawl's requests cannot trigger the
#    per-IP rate limit before Chrome's turn.
# 2) Habr: firecrawl with a 90 s timeout, and with --browser never (no
#    Chromium, static fetch), to see what exactly times out.
# ASCII only.
$ErrorActionPreference = 'Continue'
$root   = 'D:\projects\ObsCrawl\bench'
$outDir = Join-Path $root 'out'
New-Item -ItemType Directory -Force -Path $outDir | Out-Null

$obsc = 'D:\projects\ObsCrawl\target\release\obscrawl.exe'
$fcl  = Join-Path $env:USERPROFILE '.cargo\bin\firecrawl-local.exe'
$famObs = @('obscrawl', 'obscura', 'obscura-worker')
$famFcl = @('firecrawl-local', 'chrome', 'chromium')

function Measure-Run {
    param(
        [string]$Label, [string]$Exe, [string[]]$ArgList,
        [string[]]$Families, [string]$OutFile, [string]$ErrFile
    )
    $before = @(Get-Process | Where-Object { $Families -contains $_.ProcessName } |
        ForEach-Object { $_.Id })
    $peak = [long]0
    $sw = [System.Diagnostics.Stopwatch]::StartNew()
    $p = Start-Process -FilePath $Exe -ArgumentList $ArgList `
        -RedirectStandardOutput $OutFile -RedirectStandardError $ErrFile `
        -PassThru -NoNewWindow
    $null = $p.Handle
    while (-not $p.HasExited) {
        Start-Sleep -Milliseconds 200
        $now = @(Get-Process -ErrorAction SilentlyContinue | Where-Object {
            $Families -contains $_.ProcessName -and $before -notcontains $_.Id })
        $sum = [long]($now | Measure-Object WorkingSet64 -Sum).Sum
        if ($sum -gt $peak) { $peak = $sum }
    }
    $sw.Stop()
    Start-Sleep -Milliseconds 1500
    $left = @(Get-Process -ErrorAction SilentlyContinue | Where-Object {
        $Families -contains $_.ProcessName -and $before -notcontains $_.Id })
    $bytes = 0
    if (Test-Path $OutFile) { $bytes = (Get-Item $OutFile).Length }
    [pscustomobject]@{
        tool    = $Label
        exit    = $p.ExitCode
        seconds = [math]::Round($sw.Elapsed.TotalSeconds, 2)
        peakMB  = [math]::Round($peak / 1MB, 1)
        left    = $left.Count
        bytes   = $bytes
    }
}

function Show($r) { Write-Host ($r | Format-Table -AutoSize | Out-String) }

Write-Host '== HN cooldown 45 s, then firecrawl FIRST =='
Start-Sleep -Seconds 45

$r = Measure-Run -Label 'FAIR/firecrawl-hn/r1' -Exe $fcl `
    -ArgList @('scrape', 'https://news.ycombinator.com/news', '--markdown', '--browser', 'always', '--timeout', '60000') `
    -Families $famFcl -OutFile (Join-Path $outDir 'fair-fcl-hn-r1.md') -ErrFile (Join-Path $outDir 'fair-fcl-hn-r1.err.txt')
Show $r

$r = Measure-Run -Label 'FAIR/obscrawl-hn/r1' -Exe $obsc `
    -ArgList @('fetch', 'https://news.ycombinator.com/news', '--format', 'markdown', '--output', (Join-Path $outDir 'fair-obs-hn-r1.md'), '--timeout', '30') `
    -Families $famObs -OutFile (Join-Path $outDir 'fair-obs-hn-r1.md') -ErrFile (Join-Path $outDir 'fair-obs-hn-r1.err.txt')
Show $r

Write-Host '== HN cooldown 60 s, round 2, firecrawl FIRST again =='
Start-Sleep -Seconds 60

$r = Measure-Run -Label 'FAIR/firecrawl-hn/r2' -Exe $fcl `
    -ArgList @('scrape', 'https://news.ycombinator.com/news', '--markdown', '--browser', 'always', '--timeout', '60000') `
    -Families $famFcl -OutFile (Join-Path $outDir 'fair-fcl-hn-r2.md') -ErrFile (Join-Path $outDir 'fair-fcl-hn-r2.err.txt')
Show $r

$r = Measure-Run -Label 'FAIR/obscrawl-hn/r2' -Exe $obsc `
    -ArgList @('fetch', 'https://news.ycombinator.com/news', '--format', 'markdown', '--output', (Join-Path $outDir 'fair-obs-hn-r2.md'), '--timeout', '30') `
    -Families $famObs -OutFile (Join-Path $outDir 'fair-obs-hn-r2.md') -ErrFile (Join-Path $outDir 'fair-obs-hn-r2.err.txt')
Show $r

Write-Host '== Habr: firecrawl 90 s timeout =='
$r = Measure-Run -Label 'FAIR/firecrawl-habr/90s' -Exe $fcl `
    -ArgList @('scrape', 'https://habr.com/ru/feed/', '--markdown', '--browser', 'always', '--timeout', '90000') `
    -Families $famFcl -OutFile (Join-Path $outDir 'fair-fcl-habr-90s.md') -ErrFile (Join-Path $outDir 'fair-fcl-habr-90s.err.txt')
Show $r

Write-Host '== Habr: firecrawl --browser never (no Chromium, static) =='
$r = Measure-Run -Label 'FAIR/firecrawl-habr/static' -Exe $fcl `
    -ArgList @('scrape', 'https://habr.com/ru/feed/', '--markdown', '--browser', 'never', '--timeout', '60000') `
    -Families $famFcl -OutFile (Join-Path $outDir 'fair-fcl-habr-static.md') -ErrFile (Join-Path $outDir 'fair-fcl-habr-static.err.txt')
Show $r

Write-Host '== Habr: obscrawl for pairing =='
$r = Measure-Run -Label 'FAIR/obscrawl-habr' -Exe $obsc `
    -ArgList @('fetch', 'https://habr.com/ru/feed/', '--format', 'markdown', '--output', (Join-Path $outDir 'fair-obs-habr.md'), '--timeout', '30') `
    -Families $famObs -OutFile (Join-Path $outDir 'fair-obs-habr.md') -ErrFile (Join-Path $outDir 'fair-obs-habr.err.txt')
Show $r

Write-Host 'FAIR DONE'
