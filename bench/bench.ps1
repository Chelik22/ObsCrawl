# ObsCrawl (Obscura engine) vs firecrawl-local (local Chrome) benchmark.
# Measures wall time to full Markdown and RAM (peak + idle) of each tool's
# process family. ASCII only, PowerShell 5.1 safe.
# Chrome processes are counted as "new PIDs only" so an already-open browser
# session is not mixed into the numbers.
$ErrorActionPreference = 'Continue'
$root   = 'D:\projects\ObsCrawl\bench'
$outDir = Join-Path $root 'out'
New-Item -ItemType Directory -Force -Path $outDir | Out-Null

$obsc = 'D:\projects\ObsCrawl\target\release\obscrawl.exe'
$fcl  = Join-Path $env:USERPROFILE '.cargo\bin\firecrawl-local.exe'

$sites = @(
    @{ key = 'hn';         url = 'https://news.ycombinator.com/news' }
    @{ key = 'wikipedia';  url = 'https://en.wikipedia.org/wiki/Web_scraping' }
    @{ key = 'habr';       url = 'https://habr.com/ru/feed/' }
    @{ key = 'github';     url = 'https://github.com/trending' }
    @{ key = 'js_control'; url = 'https://quotes.toscrape.com/js/' }
)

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
    $null = $p.Handle  # cache the handle so ExitCode survives process exit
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
    $idle = [long]($left | Measure-Object WorkingSet64 -Sum).Sum
    $bytes = 0
    if (Test-Path $OutFile) { $bytes = (Get-Item $OutFile).Length }
    [pscustomobject]@{
        tool    = $Label
        ok      = ($p.ExitCode -eq 0)
        exit    = $p.ExitCode
        seconds = [math]::Round($sw.Elapsed.TotalSeconds, 2)
        peakMB  = [math]::Round($peak / 1MB, 1)
        idleMB  = [math]::Round($idle / 1MB, 1)
        left    = $left.Count
        bytes   = $bytes
    }
}

Write-Host '== warmup =='
& $obsc fetch https://example.com --format markdown --raw --output (Join-Path $outDir 'warm-obs.md') --timeout 30 2>$null | Out-Null
& $fcl scrape https://example.com --markdown --browser always --timeout 30000 > (Join-Path $outDir 'warm-fcl.md') 2>$null
Write-Host 'warmup done'

$results = @()
foreach ($s in $sites) {
    foreach ($run in 1, 2) {
        $outMd = Join-Path $outDir ("obs-{0}-r{1}.md" -f $s.key, $run)
        $r = Measure-Run -Label ("obscrawl/{0}/r{1}" -f $s.key, $run) -Exe $obsc `
            -ArgList @('fetch', $s.url, '--format', 'markdown', '--output', $outMd, '--timeout', '30') `
            -Families $famObs -OutFile $outMd -ErrFile (Join-Path $outDir ("obs-{0}-r{1}.err.txt" -f $s.key, $run))
        $results += $r
        Write-Host ($r | Format-Table -AutoSize | Out-String)

        $outMd2 = Join-Path $outDir ("fcl-{0}-r{1}.md" -f $s.key, $run)
        $r2 = Measure-Run -Label ("firecrawl/{0}/r{1}" -f $s.key, $run) -Exe $fcl `
            -ArgList @('scrape', $s.url, '--markdown', '--browser', 'always', '--timeout', '30000') `
            -Families $famFcl -OutFile $outMd2 -ErrFile (Join-Path $outDir ("fcl-{0}-r{1}.err.txt" -f $s.key, $run))
        $results += $r2
        Write-Host ($r2 | Format-Table -AutoSize | Out-String)
    }
}

Write-Host '== crawl: quotes.toscrape.com --limit 5 =='
$obsCrawlOut = Join-Path $outDir 'crawl-obs'
$fclCrawlOut = Join-Path $outDir 'crawl-fcl'
New-Item -ItemType Directory -Force -Path $obsCrawlOut, $fclCrawlOut | Out-Null

$rc = Measure-Run -Label 'obscrawl/crawl/r1' -Exe $obsc `
    -ArgList @('crawl', 'https://quotes.toscrape.com', '--limit', '5', '--out', $obsCrawlOut, '--timeout', '30') `
    -Families $famObs -OutFile (Join-Path $outDir 'crawl-obs.stdout.txt') -ErrFile (Join-Path $outDir 'crawl-obs.err.txt')
$results += $rc
Write-Host ($rc | Format-Table -AutoSize | Out-String)

$rc2 = Measure-Run -Label 'firecrawl/crawl/r1' -Exe $fcl `
    -ArgList @('crawl', 'https://quotes.toscrape.com', '--limit', '5', '--out', $fclCrawlOut, '--browser', 'always') `
    -Families $famFcl -OutFile (Join-Path $outDir 'crawl-fcl.stdout.txt') -ErrFile (Join-Path $outDir 'crawl-fcl.err.txt')
$results += $rc2
Write-Host ($rc2 | Format-Table -AutoSize | Out-String)

$obsFiles = (Get-ChildItem $obsCrawlOut -Filter *.md).Count
$fclFiles = (Get-ChildItem $fclCrawlOut -Filter *.md).Count
Write-Host ("crawl files: obscrawl={0} firecrawl={1}" -f $obsFiles, $fclFiles)

$results | Export-Csv -NoTypeInformation -Path (Join-Path $root 'results.csv')
Write-Host '== summary (best seconds and max peakMB per tool+site) =='
$results | Group-Object { ($_.tool -split '/r')[0] } | ForEach-Object {
    $g = $_.Group
    "{0,-28} best={1,6}s peak={2,7}MB ok={3}/{4}" -f $_.Name,
        ($g | Measure-Object seconds -Minimum).Minimum,
        ($g | Measure-Object peakMB -Maximum).Maximum,
        ($g | Where-Object ok).Count, $g.Count
}
Write-Host 'DONE'
