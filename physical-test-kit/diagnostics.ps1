param(
  [string]$ReceiverIp = "",
  [int]$Port = 45870,
  [string]$NexFuseExe = "..\target\release\nexfuse.exe"
)
Write-Host "=== NexFuse Adapters ==="
& $NexFuseExe adapters
Write-Host "`n=== Windows Get-NetAdapterStatistics ==="
Get-NetAdapterStatistics | Select-Object Name, ReceivedBytes, SentBytes | Format-Table -AutoSize
if ($ReceiverIp -ne "") {
  Write-Host "`n=== Reachability Probe ($ReceiverIp:$Port) ==="
  Test-NetConnection -ComputerName $ReceiverIp -Port $Port
}
