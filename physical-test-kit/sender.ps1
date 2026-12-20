param(
  [Parameter(Mandatory=$true)][string]$File,
  [Parameter(Mandatory=$true)][string]$To,
  [Parameter(Mandatory=$true)][string]$Fingerprint,
  [string[]]$PathMap = @(),
  [int]$Port = 45870,
  [string]$Label = "run",
  [string]$NexFuseExe = "..\target\release\nexfuse.exe"
)
$before = Get-NetAdapterStatistics | Select-Object Name, SentBytes, ReceivedBytes
$argsList = @("multipath-send","--file",$File,"--to",$To,"--port","$Port","--fingerprint",$Fingerprint)
foreach ($m in $PathMap) { $argsList += @("--path-map", $m) }
$sw = [System.Diagnostics.Stopwatch]::StartNew()
$output = & $NexFuseExe @argsList 2>&1
$exitCode = $LASTEXITCODE
$sw.Stop()
$after = Get-NetAdapterStatistics | Select-Object Name, SentBytes, ReceivedBytes
$deltas = foreach ($a in $after) {
  $b = $before | Where-Object { $_.Name -eq $a.Name }
  if ($b) {
    [PSCustomObject]@{ Adapter = $a.Name; SentDeltaBytes = ($a.SentBytes - $b.SentBytes); RecvDeltaBytes = ($a.ReceivedBytes - $b.ReceivedBytes) }
  }
}
$result = [PSCustomObject]@{
  Label = $Label
  Timestamp = (Get-Date).ToString("o")
  File = $File
  WallSeconds = [math]::Round($sw.Elapsed.TotalSeconds, 3)
  ExitCode = $exitCode
  PathMaps = ($PathMap -join "; ")
  AdapterDeltas = $deltas
}
$result | ConvertTo-Json -Depth 4 | Set-Content "$Label.json"
$deltas | Export-Csv -NoTypeInformation "$Label.csv"
Write-Host $output
Write-Host "`nSaved $Label.json and $Label.csv"
$deltas | Format-Table -AutoSize
exit $exitCode
